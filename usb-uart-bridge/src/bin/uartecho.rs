#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

use core::fmt::Write as FmtWrite;
use core::sync::atomic::{AtomicU32, AtomicU8, Ordering};
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{with_timeout, Duration, Instant, TimeoutError, Timer};
use embedded_io_async::Write;
use esp_backtrace as _;
use esp_hal::{
    gpio::Output,
    timer::timg::TimerGroup,
    uart::{Config as UartConfig, Uart, Parity, UartRx, UartTx},
    usb::usb_serial_jtag::{UsbSerialJtag, UsbSerialJtagTx},
    Async,
};
use heapless::String;

const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);
const BAUD: u32 = 38_400;
const ECHO_TIMEOUT: Duration = Duration::from_millis(100);

static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

// Állapot: 0 = még nincs adat, 1 = OK, 2 = timeout, 3 = eltérő adat érkezett
static STATUS: AtomicU8 = AtomicU8::new(0);
static TX_BYTE: AtomicU8 = AtomicU8::new(0);
static RX_BYTE: AtomicU8 = AtomicU8::new(0);
/// Küldéstől a vételig eltelt idő (µs)
static ECHO_US: AtomicU32 = AtomicU32::new(0);

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) -> ! {
    loop {
        match with_timeout(LED_MIN_ON_DURATION, LED_SIGNAL.wait()).await {
            Ok(()) => led.set_low(),
            Err(TimeoutError) => led.set_high(),
        }
    }
}

/// Másodpercenként kiküld egy bájtot az UART1-en, és méri a visszhang megérkezéséig eltelt időt.
#[embassy_executor::task]
async fn echo_task(mut rx: UartRx<'static, Async>, mut tx: UartTx<'static, Async>) -> ! {
    let mut counter: u8 = 0x30; // '0'-tól indul

    loop {
        // Az esetleges régi bájtok kiürítése a vételi FIFO-ból
        let mut dummy = [0u8; 1];
        while rx.read_ready() {
            let _ = rx.read(&mut dummy);
        }

        TX_BYTE.store(counter, Ordering::Relaxed);

        let mut buf = [0u8; 1];
        let start = Instant::now();

        let _ = tx.write_async(&[counter]).await;

        match with_timeout(ECHO_TIMEOUT, rx.read_async(&mut buf)).await {
            Ok(Ok(n)) if n > 0 => {
                let dt = start.elapsed().as_micros().min(u32::MAX as u64) as u32;
                ECHO_US.store(dt, Ordering::Relaxed);
                RX_BYTE.store(buf[0], Ordering::Relaxed);
                STATUS.store(if buf[0] == counter { 1 } else { 3 }, Ordering::Relaxed);
            }
            _ => {
                STATUS.store(2, Ordering::Relaxed);
            }
        }

        LED_SIGNAL.signal(());

        // Következő bájt (nyomtatható ASCII tartományban marad)
        counter = if counter >= 0x7E { 0x30 } else { counter + 1 };

        Timer::after(Duration::from_secs(1)).await;
    }
}

/// Az eredmény kiírása az USB Serial/JTAG-on
#[embassy_executor::task]
async fn usb_tx_task(mut usb_tx: UsbSerialJtagTx<'static, Async>) -> ! {
    loop {
        // Kicsit az echo_task után fut, hogy friss érték legyen
        Timer::after(Duration::from_millis(1000)).await;

        let status = STATUS.load(Ordering::Relaxed);
        let txb = TX_BYTE.load(Ordering::Relaxed);
        let rxb = RX_BYTE.load(Ordering::Relaxed);
        let us = ECHO_US.load(Ordering::Relaxed);

        let mut s: String<80> = String::new();
        match status {
            1 => {
                let _ = write!(
                    s,
                    "tx:'{}' rx:'{}' OK  echo(us):{}\r\n",
                    txb as char, rxb as char, us
                );
            }
            3 => {
                let _ = write!(
                    s,
                    "tx:'{}' rx:'{}' ELTERO  echo(us):{}\r\n",
                    txb as char, rxb as char, us
                );
            }
            2 => {
                let _ = write!(s, "tx:'{}' TIMEOUT (nincs visszhang)\r\n", txb as char);
            }
            _ => {
                let _ = write!(s, "varakozas...\r\n");
            }
        }

        let _ = usb_tx.write_all(s.as_bytes()).await;
        let _ = usb_tx.flush().await;
    }
}

#[esp_rtos::main]
async fn main(spawner: Spawner) {
    let peripherals = esp_hal::init(esp_hal::Config::default());

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    // USB Serial JTAG
    let usb = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();
    let (_usb_rx, usb_tx) = usb.split();

    // =====================================================
    // UART1: TX = GPIO1, RX = GPIO0, mindkét irány invertálva
    // (alapállapotban a vonal alacsony, a start bit emeli magasra)
    // =====================================================
    let (_, tx_sig) = unsafe { peripherals.GPIO1.split() };
    let tx_pin = tx_sig.with_output_inverter(true);

    let (rx_sig, _) = unsafe { peripherals.GPIO0.split() };
    let rx_pin = rx_sig.with_input_inverter(true);

    let uart = Uart::new(
        peripherals.UART1,
        UartConfig::default().with_baudrate(BAUD).with_parity(Parity::Even),
    )
    .unwrap()
    .with_tx(tx_pin)
    .with_rx(rx_pin)
    .into_async();
    let (uart_rx, uart_tx) = uart.split();

    let led = usb_uart_bridge::new_status_led();

    spawner.spawn(led_task(led).unwrap());
    spawner.spawn(echo_task(uart_rx, uart_tx).unwrap());
    spawner.spawn(usb_tx_task(usb_tx).unwrap());
}
