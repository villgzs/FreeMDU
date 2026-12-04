#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

use core::sync::atomic::{AtomicU8, AtomicU16, Ordering};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Timer, TimeoutError};
use embedded_io_async::Write;
use esp_hal::{
    timer::timg::TimerGroup,
    gpio::{AnyPin, Input, InputConfig, Level, Output, OutputConfig, Pull, DriveMode},
    ledc::{
        channel::{self, ChannelIFace},
        timer::{self, TimerIFace},
        LSGlobalClkSource, Ledc, LowSpeed,
    },
    time::Rate,
    usb::usb_serial_jtag::{UsbSerialJtag, UsbSerialJtagTx},
    Async,
};
use esp_backtrace as _;
use core::fmt::Write as FmtWrite;
use heapless::String;

// Minimum LED on-time after each transmission
const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);

static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// 0 → 1 átmenet késleltetése (µs)
static DELTA_ON: AtomicU16 = AtomicU16::new(0);
/// 1 → 0 átmenet késleltetése (µs)
static DELTA_OFF: AtomicU16 = AtomicU16::new(0);

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) -> ! {
    loop {
        match embassy_time::with_timeout(LED_MIN_ON_DURATION, LED_SIGNAL.wait()).await {
            Ok(()) => led.set_low(),
            Err(TimeoutError) => led.set_high(),
        }
    }
}

/// GPIO1 másodpercenkénti állapotváltása
/// - 0→1 átmenetnél méri a DELTA_ON értéket
/// - 1→0 átmenetnél méri a DELTA_OFF értéket
#[embassy_executor::task]
async fn toggle_task(mut pin1: Output<'static>, pin0: Input<'static>) -> ! {
    let mut high = false;

    loop {
        if high {
            // ========== 0 → 1 átmenet (rising edge) ==========
            let start = Instant::now();
            pin1.set_high();

            let deadline = start + Duration::from_micros(4000);
            let mut seen = false;

            while Instant::now() < deadline {
                pin1.set_high();
                if pin0.is_high() {
                    let delta = Instant::now()
                        .duration_since(start)
                        .as_micros()
                        .min(u16::MAX as u64) as u16;   // vagy u32::MAX ha u32-re váltasz
                    DELTA_ON.store(delta, Ordering::Relaxed);
                    seen = true;
                    break;
                }
            }
            if !seen {
                DELTA_ON.store(u16::MAX / 2, Ordering::Relaxed);  // 65535 = timeout
            }
            
        } else {
            // ========== 1 → 0 átmenet (falling edge) ==========
            let start = Instant::now();
            pin1.set_low();

            let deadline = start + Duration::from_micros(4000);
            let mut seen = false;

            while Instant::now() < deadline {
                pin1.set_low();
                if pin0.is_low() {
                    let delta = Instant::now()
                        .duration_since(start)
                        .as_micros()
                        .min(u16::MAX as u64) as u16;   // vagy u32::MAX ha u32-re váltasz
                    DELTA_OFF.store(delta, Ordering::Relaxed);
                    seen = true;
                    break;
                }
            }
            if !seen {
                DELTA_OFF.store(u16::MAX / 2, Ordering::Relaxed);  // 65535 = timeout
            }
            
        }

        high = !high;

        // LED villanás
        LED_SIGNAL.signal(());

        Timer::after(Duration::from_millis(500)).await;
    }
}

/// Másodpercenként elküldi mindkét delta értéket az USB Serial/JTAG-on
#[embassy_executor::task]
async fn usb_tx_task(mut usb_tx: UsbSerialJtagTx<'static, Async>) -> ! {
    loop {
        let on  = DELTA_ON.load(Ordering::Relaxed);
        let off = DELTA_OFF.load(Ordering::Relaxed);

        let mut s: String<40> = String::new();
        let _ = write!(s, " on(us):{} off(us):{}\r\n", on, off);

        let _ = usb_tx.write_all(s.as_bytes()).await;
        let _ = usb_tx.flush().await;

        Timer::after(Duration::from_millis(500)).await;
    }
}



#[esp_rtos::main]
async fn main(spawner: Spawner) {
    let peripherals = esp_hal::init(esp_hal::Config::default());

    // =====================================================
    // 100 kHz, 50% duty PWM a GPIO7-en (LEDC)
    // =====================================================
    {
        let mut ledc = Ledc::new(peripherals.LEDC);
        ledc.set_global_slow_clock(LSGlobalClkSource::APBClk);

        let mut lstimer0 = ledc.timer::<LowSpeed>(timer::Number::Timer0);
        lstimer0
            .configure(timer::config::Config {
                duty: timer::config::Duty::Duty5Bit,
                clock_source: timer::LSClockSource::APBClk,
                frequency: Rate::from_hz(100_000),
            })
            .unwrap();

        let mut channel0 = ledc.channel(
            channel::Number::Channel0,
            unsafe { AnyPin::steal(7) },
        );
        channel0
            .configure(channel::config::Config {
                timer: &lstimer0,
                duty_pct: 50,
                drive_mode: DriveMode::PushPull,
            })
            .unwrap();
    }

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    // USB Serial JTAG
    let usb = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();
    let (_usb_rx, usb_tx) = usb.split();

    // =====================================================
    // GPIO1 = kimenet, GPIO0 = bemenet
    // =====================================================
    let pin1 = Output::new(
        peripherals.GPIO1,
        Level::Low,
        OutputConfig::default(),
    );

    let pin0 = Input::new(
        peripherals.GPIO0,
        InputConfig::default().with_pull(Pull::None),
    );

    let led = usb_uart_bridge::new_status_led();

    spawner.spawn(led_task(led).unwrap());
    spawner.spawn(toggle_task(pin1, pin0).unwrap());
    spawner.spawn(usb_tx_task(usb_tx).unwrap());
}
