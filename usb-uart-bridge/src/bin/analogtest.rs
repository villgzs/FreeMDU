use esp_idf_hal::adc::attenuation::DB_11;
use esp_idf_hal::adc::oneshot::config::AdcChannelConfig;
use esp_idf_hal::adc::oneshot::{AdcChannelDriver, AdcDriver};
use esp_idf_hal::delay::FreeRtos;
use esp_idf_hal::gpio::PinDriver;
use esp_idf_hal::peripherals::Peripherals;
use std::time::{Duration, Instant};

// A beépített LED a legtöbb Super Mini-n GPIO8, fordított logikájú (LOW = világít).
// Ha a te kártyádon nem így van, állítsd false-ra.
const LED_ACTIVE_LOW: bool = true;

const TOGGLE_INTERVAL: Duration = Duration::from_millis(2000);
const READ_INTERVAL_MS: u32 = 100;

// 11 dB csillapításnál az ESP32-C3 ADC névleges méréstartománya kb. 0..2500 mV
const FULL_SCALE_MV: u32 = 2500;
const ADC_MAX: u32 = 4095; // 12 bit

fn main() -> anyhow::Result<()> {
    esp_idf_svc::sys::link_patches();

    let peripherals = Peripherals::take()?;
    let pins = peripherals.pins;

    // GPIO1: kimenet, GPIO8: beépített LED
    let mut out = PinDriver::output(pins.gpio1)?;
    let mut led = PinDriver::output(pins.gpio8)?;

    // GPIO0 = ADC1_CH0, 12 bit, 11 dB csillapítás
    let adc = AdcDriver::new(peripherals.adc1)?;
    let adc_config = AdcChannelConfig {
        attenuation: DB_11,
        ..Default::default()
    };
    let mut adc_pin = AdcChannelDriver::new(&adc, pins.gpio0, &adc_config)?;

    let mut output_high = false;
    let mut last_toggle = Instant::now();

    // Kezdeti állapot
    apply_state(&mut out, &mut led, output_high)?;

    loop {
        // Kimenet váltása 2 másodpercenként
        if last_toggle.elapsed() >= TOGGLE_INTERVAL {
            last_toggle = Instant::now();
            output_high = !output_high;
            apply_state(&mut out, &mut led, output_high)?;
        }

        // ADC olvasás
        let raw = adc.read_raw(&mut adc_pin)? as u32;
        let millivolts = raw * FULL_SCALE_MV / ADC_MAX;

        println!(
            "ADC nyers = {} | Feszultseg = {} mV ({:.3} V) | Kimenet = {}",
            raw,
            millivolts,
            millivolts as f32 / 1000.0,
            if output_high { "MAGAS" } else { "ALACSONY" }
        );

        FreeRtos::delay_ms(READ_INTERVAL_MS);
    }
}

fn apply_state<O, L>(
    out: &mut PinDriver<'_, O, esp_idf_hal::gpio::Output>,
    led: &mut PinDriver<'_, L, esp_idf_hal::gpio::Output>,
    high: bool,
) -> anyhow::Result<()>
where
    O: esp_idf_hal::gpio::Pin,
    L: esp_idf_hal::gpio::Pin,
{
    out.set_level(high.into())?;
    // A LED kövesse a kimenet szintjét
    let led_on = high;
    let led_level = if LED_ACTIVE_LOW { !led_on } else { led_on };
    led.set_level(led_level.into())?;
    Ok(())
}
