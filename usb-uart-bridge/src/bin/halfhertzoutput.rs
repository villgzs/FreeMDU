#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_executor::Spawner;
use embassy_time::{Duration, Timer, TimeoutError};
use esp_hal::{
    timer::timg::TimerGroup,
    gpio::{AnyPin, Input, InputConfig, Level, Output, OutputConfig, Pull, DriveMode},
    ledc::{
        channel::{self, ChannelIFace},
        timer::{self, TimerIFace},
        LSGlobalClkSource, Ledc, LowSpeed,
    },
    time::Rate,
    usb::usb_serial_jtag::UsbSerialJtag,
    Async,
};
use esp_backtrace as _;

// Minimum LED on-time after each transmission
const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);

static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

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
#[embassy_executor::task]
async fn toggle_task(mut pin1: Output<'static>) -> ! {
    let mut high = false;

    loop {
        if high {
            pin1.set_high();
        } else {
            pin1.set_low();
        }
        high = !high;

        // LED villanás jelzésként
        LED_SIGNAL.signal(());

        Timer::after(Duration::from_secs(1)).await;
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

    // USB Serial JTAG (egyelőre csak inicializáljuk)
    let _usb = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();

    // =====================================================
    // GPIO1 = kimenet, GPIO0 = bemenet
    // =====================================================
    let pin1 = Output::new(
        peripherals.GPIO1,
        Level::Low,
        OutputConfig::default(),
    );

    let _pin0 = Input::new(
        peripherals.GPIO0,
        InputConfig::default().with_pull(Pull::None),
    );

    let led = usb_uart_bridge::new_status_led();

    spawner.spawn(led_task(led).unwrap());
    spawner.spawn(toggle_task(pin1).unwrap());
}
