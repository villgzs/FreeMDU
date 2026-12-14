#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

use core::sync::atomic::{AtomicU8, Ordering};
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

// Minimum LED on-time after each transmission
const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);

static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

/// A legutóbbi mért késleltetés mikroszekundumban (0..255, 255 = timeout)
static DELTA_US: AtomicU8 = AtomicU8::new(0);

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) -> ! {
    loop {
        match embassy_time::with_timeout(LED_MIN_ON_DURATION, LED_SIGNAL.wait()).await {
            Ok(()) => led.set_low(),
            Err(TimeoutError) => led.set_high(),
        }
    }
}

/// GPIO1 másodpercenkénti állapotváltása + 0→1 időmérés a GPIO0-n
/// Csak a DELTA_US értéket frissíti, semmi mást nem csinál a soros porttal.
#[embassy_executor::task]
async fn toggle_task_on(mut pin1: Output<'static>, pin0: Input<'static>) -> ! {
    let mut high = false;

    loop {
        if high {
            // 0 → 1 átmenet: feljegyezzük az időpontot
            let onstart = Instant::now();
            pin1.set_high();

            // Várjuk, amíg a GPIO0 is high lesz (max ~200 µs timeout)
            let deadline = onstart + Duration::from_micros(200);
            let mut seen = false;

            while Instant::now() < deadline {
                if pin0.is_high() {
                    let delta = Instant::now()
                        .duration_since(onstart)
                        .as_micros()
                        .min(255) as u8;
                    DELTA_US.store(delta, Ordering::Relaxed);
                    seen = true;
                    break;
                }
            }

            if !seen {
                // Timeout – 255 jelzi a hibát
                DELTA_US.store(255, Ordering::Relaxed);
            }
        } else {
            pin1.set_low();
        }
        high = !high;

        // LED villanás jelzésként
        LED_SIGNAL.signal(());

        Timer::after(Duration::from_secs(1)).await;
    }
}

/// GPIO1 másodpercenkénti állapotváltása + 1→0 időmérés a GPIO0-n
/// Csak a DELTA_US értéket frissíti.
#[embassy_executor::task]
async fn toggle_task(mut pin1: Output<'static>, pin0: Input<'static>) -> ! {
    let mut high = false;

    loop {
        if high {
            // Jelenleg high → most low-ra állítjuk (1 → 0 átmenet)
            let onstart = Instant::now();
            pin1.set_low();

            // Várjuk, amíg a GPIO0 is low lesz (max ~200 µs timeout)
            let deadline = onstart + Duration::from_micros(200);
            let mut seen = false;

            while Instant::now() < deadline {
                if pin0.is_low() {
                    let delta = Instant::now()
                        .duration_since(onstart)
                        .as_micros()
                        .min(255) as u8;
                    DELTA_US.store(delta, Ordering::Relaxed);
                    seen = true;
                    break;
                }
            }

            if !seen {
                // Timeout – 255 jelzi a hibát
                DELTA_US.store(255, Ordering::Relaxed);
            }
        } else {
            // Low → high átmenet (itt nincs mérés)
            pin1.set_high();
        }

        high = !high;

        // LED villanás jelzésként
        LED_SIGNAL.signal(());

        Timer::after(Duration::from_secs(1)).await;
    }
}

/// Másodpercenként elküldi a legutóbbi DELTA_US értéket az USB Serial/JTAG-on
#[embassy_executor::task]
async fn usb_tx_task(mut usb_tx: UsbSerialJtagTx<'static, Async>) -> ! {
    loop {
        let delta = DELTA_US.load(Ordering::Relaxed);

        // "delta: XX\r\n" formátum alloc nélkül
        let mut buf = [0u8; 16];
        let msg = format_delta(&mut buf, delta);

        let _ = usb_tx.write_all(msg).await;
        let _ = usb_tx.flush().await;   // fontos a kis csomagoknál

        Timer::after(Duration::from_secs(1)).await;
    }
}

/// Egyszerű itoa alloc nélkül → "delta: 42\r\n"
fn format_delta(buf: &mut [u8; 16], value: u8) -> &[u8] {
    buf[..7].copy_from_slice(b"delta: ");
    let mut i = 7;

    if value >= 100 {
        buf[i] = b'0' + value / 100;
        i += 1;
    }
    if value >= 10 {
        buf[i] = b'0' + (value / 10) % 10;
        i += 1;
    }
    buf[i] = b'0' + value % 10;
    i += 1;

    buf[i] = b'\r';
    i += 1;
    buf[i] = b'\n';
    i += 1;

    &buf[..i]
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
    spawner.spawn(usb_tx_task(usb_tx).unwrap());   // ← külön task a küldéshez
}
