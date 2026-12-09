#![no_std]
#![no_main]

use esp_backtrace as _;
use esp_hal::{
    analog::adc::{Adc, AdcCalBasic, AdcConfig, Attenuation},
    delay::Delay,
    gpio::{Level, Output, OutputConfig},
    main,
};
use esp_println::println;

esp_bootloader_esp_idf::esp_app_desc!();

// A beépített LED a legtöbb Super Mini-n GPIO8, fordított logikájú (LOW = világít).
// Ha a te kártyádon nem így van, állítsd false-ra.
const LED_ACTIVE_LOW: bool = true;

const READ_INTERVAL_MS: u32 = 300;
// 2000 ms / 100 ms = 20 olvasás két átváltás között
const READS_PER_TOGGLE: u32 = 2000 / READ_INTERVAL_MS;

// 11 dB csillapításnál az ESP32-C3 ADC névleges méréstartománya kb. 0..2500 mV
const FULL_SCALE_MV: u32 = 2500;
const ADC_MAX: u32 = 4095; // 12 bit

fn set_outputs(out: &mut Output, led: &mut Output, high: bool) {
    out.set_level(if high { Level::High } else { Level::Low });

    // A LED kövesse a kimenet szintjét
    let led_high = if LED_ACTIVE_LOW { !high } else { high };
    led.set_level(if led_high { Level::High } else { Level::Low });
}

#[main]
fn main() -> ! {
    let peripherals = esp_hal::init(esp_hal::Config::default());
    let delay = Delay::new();

    // GPIO1: kimenet, GPIO8: beépített LED
    let mut out = Output::new(peripherals.GPIO1, Level::Low, OutputConfig::default());
    let mut led = Output::new(peripherals.GPIO8, Level::Low, OutputConfig::default());

    // GPIO0 = ADC1_CH0, 11 dB csillapítás, gyári offset-kalibrációval
    let mut adc_config = AdcConfig::new();
    let mut adc_pin = adc_config
        .enable_pin_with_cal::<_, AdcCalBasic<_>>(peripherals.GPIO0, Attenuation::_11dB);
    let mut adc = Adc::new(peripherals.ADC1, adc_config);

    let mut output_high = false;
    let mut counter: u32 = 0;

    set_outputs(&mut out, &mut led, output_high);

    loop {
        // Kimenet váltása 2 másodpercenként
        if counter >= READS_PER_TOGGLE {
            counter = 0;
            output_high = !output_high;
            set_outputs(&mut out, &mut led, output_high);
        }

        // ADC olvasás
        let raw: u32 = nb::block!(adc.read_oneshot(&mut adc_pin)).unwrap() as u32;
        let millivolts = raw * FULL_SCALE_MV / ADC_MAX;

        println!(
            "ADC nyers = {} | Feszultseg = {} mV ({}.{:03} V) | Kimenet = {}",
            raw,
            millivolts,
            millivolts / 1000,
            millivolts % 1000,
            if output_high { "MAGAS" } else { "ALACSONY" }
        );

        delay.delay_millis(READ_INTERVAL_MS);
        counter += 1;
    }
}
