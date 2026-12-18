#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

use core::sync::atomic::{AtomicU16, Ordering};
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, Timer, TimeoutError};
use embedded_io_async::Write;
use esp_hal::{
    analog::adc::{Adc, AdcCalCurve, AdcConfig, AdcPin, Attenuation},
    gpio::Output,
    peripherals::{ADC1, GPIO0},
    timer::timg::TimerGroup,
    usb::usb_serial_jtag::{UsbSerialJtag, UsbSerialJtagTx},
    Async,
};
use esp_backtrace as _;

const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);

static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();
static LAST_ADC_RAW: AtomicU16 = AtomicU16::new(0);
static LAST_ADC_MV: AtomicU16 = AtomicU16::new(0);

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) -> ! {
    loop {
        match embassy_time::with_timeout(LED_MIN_ON_DURATION, LED_SIGNAL.wait()).await {
            Ok(()) => led.set_low(),
            Err(TimeoutError) => led.set_high(),
        }
    }
}

#[embassy_executor::task]
async fn adc_report_task(
    mut adc: Adc<'static, ADC1<'static>, Async>,
    mut pin0_adc: AdcPin<GPIO0<'static>, ADC1<'static>, AdcCalCurve<ADC1<'static>>>,
    mut usb_tx: UsbSerialJtagTx<'static, Async>,
) -> ! {
    loop {
        let mut sum: u32 = 0;

        for _ in 0..16 {
            let raw = adc.read_oneshot(&mut pin0_adc).await;
            sum += raw as u32;
        }

        let raw = (sum / 16) as u16;
        let mv: u16 = ((raw as u32 * 3300) / 4095) as u16;

        LAST_ADC_RAW.store(raw, Ordering::Relaxed);
        LAST_ADC_MV.store(mv, Ordering::Relaxed);

        let mut buf = [0u8; 48];
        let msg = format_voltage(&mut buf, raw, mv);

        let _ = usb_tx.write_all(msg).await;
        let _ = usb_tx.flush().await;

        LED_SIGNAL.signal(());

        Timer::after(Duration::from_secs(1)).await;
    }
}

fn format_voltage(buf: &mut [u8; 48], raw: u16, mv: u16) -> &[u8] {
    let mut i = 0;

    buf[i..i + 4].copy_from_slice(b"adc:");
    i += 4;
    i = write_u16(buf, i, raw);

    buf[i..i + 9].copy_from_slice(b" voltage:");
    i += 9;
    i = write_u16(buf, i, mv);

    buf[i..i + 4].copy_from_slice(b"mV\r\n");
    i += 4;

    &buf[..i]
}

fn write_u16(buf: &mut [u8], mut i: usize, mut value: u16) -> usize {
    if value == 0 {
        buf[i] = b'0';
        return i + 1;
    }

    let mut digits = [0u8; 5];
    let mut len = 0;
    while value > 0 {
        digits[len] = b'0' + (value % 10) as u8;
        value /= 10;
        len += 1;
    }

    while len > 0 {
        len -= 1;
        buf[i] = digits[len];
        i += 1;
    }

    i
}

#[esp_rtos::main]
async fn main(spawner: Spawner) {
    let peripherals = esp_hal::init(esp_hal::Config::default());

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    let usb = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();
    let (_usb_rx, usb_tx) = usb.split();

    let mut adc1_config = AdcConfig::new();
    let pin0_adc = adc1_config
        .enable_pin_with_cal::<_, AdcCalCurve<ADC1<'static>>>(
            peripherals.GPIO0,
            Attenuation::_11dB,
        );

    let adc1 = Adc::new(peripherals.ADC1, adc1_config).into_async();

    let led = usb_uart_bridge::new_status_led();

    spawner.spawn(led_task(led).unwrap());
    spawner.spawn(adc_report_task(adc1, pin0_adc, usb_tx).unwrap());
}
