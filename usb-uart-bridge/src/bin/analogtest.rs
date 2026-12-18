#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

use core::fmt::Write;
use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Timer};
use embedded_io_async::Write as AsyncWrite;
use esp_backtrace as _;
use esp_hal::{
    analog::adc::{Adc, AdcCalCurve, AdcConfig, Attenuation},
    gpio::{AnyPin, Level, Output, OutputConfig},
    peripherals::ADC1,
    timer::timg::TimerGroup,
    usb::usb_serial_jtag::UsbSerialJtag,
    Async,
};

// On most Super Mini / ESP32-C3 boards the built-in LED is on GPIO8 and is active-low.
const LED_ACTIVE_LOW: bool = true;

const TOGGLE_INTERVAL: Duration = Duration::from_millis(2000);
const READ_INTERVAL: Duration = Duration::from_millis(100);

// With 11 dB attenuation the nominal range of the ESP32-C3 ADC is roughly 0..2500 mV
const FULL_SCALE_MV: u32 = 2500;
const ADC_MAX: u32 = 2925; // 12-bit

#[esp_rtos::main]
async fn main(_spawner: Spawner) -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    // USB Serial JTAG (replacement for println!)
    let mut usb = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();

    // GPIO1: output
    let mut out = Output::new(
        AnyPin::from(peripherals.GPIO1),
        Level::Low,
        OutputConfig::default(),
    );

    // GPIO8: built-in LED
    let mut led = Output::new(
        AnyPin::from(peripherals.GPIO8),
        Level::High, // active-low → start dark
        OutputConfig::default(),
    );

    // ADC1 + GPIO0 (ADC1_CH0)
    let mut adc_config = AdcConfig::new();
    let mut adc_channel = adc_config
        .enable_pin_with_cal::<_, AdcCalCurve<ADC1<'static>>>(
            peripherals.GPIO0,
            Attenuation::_11dB,
        );
    let mut adc = Adc::new(peripherals.ADC1, adc_config);

    let mut output_high = false;
    let mut last_toggle = Instant::now();

    // Initial state
    apply_state(&mut out, &mut led, output_high);

    loop {
        // Toggle the output every 2 seconds
        if last_toggle.elapsed() >= TOGGLE_INTERVAL {
            last_toggle = Instant::now();
            output_high = !output_high;
            apply_state(&mut out, &mut led, output_high);
        }

        // ADC reading
        match nb::block!(adc.read_oneshot(&mut adc_channel)) {
            Ok(raw) => {
                let millivolts = (raw as u32) * FULL_SCALE_MV / ADC_MAX;

                // Write to USB
                let _ = write!(
                    usb,
                    "ADC raw = {} | Voltage = {} mV ({:.3} V) | Output = {}\r\n",
                    raw,
                    millivolts,
                    millivolts as f32 / 1000.0,
                    if output_high { "HIGH" } else { "LOW" }
                );
                let _ = AsyncWrite::flush(&mut usb).await;
            }
            Err(_) => {
                let _ = write!(usb, "ADC error\r\n");
                let _ = AsyncWrite::flush(&mut usb).await;
            }
        }

        Timer::after(READ_INTERVAL).await;
    }
}

fn apply_state(out: &mut Output<'static>, led: &mut Output<'static>, high: bool) {
    out.set_level(if high { Level::High } else { Level::Low });

    // LED follows the output level
    let led_on = high;
    let led_level = if LED_ACTIVE_LOW {
        if led_on { Level::Low } else { Level::High }
    } else {
        if led_on { Level::High } else { Level::Low }
    };
    led.set_level(led_level);
}
