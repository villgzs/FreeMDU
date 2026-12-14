#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

// use core::sync::atomic::{AtomicBool, Ordering};
use core::cell::Cell;
use core::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use embassy_sync::{
    blocking_mutex::{raw::CriticalSectionRawMutex, Mutex},
    signal::Signal,
};
// use core::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
// use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_executor::Spawner;
// use embassy_sync::{
//    blocking_mutex::raw::CriticalSectionRawMutex,
//    signal::Signal,
// };
use embassy_time::{Duration, Instant, Timer, TimeoutError};
use embedded_io_async::{Read, Write};
use esp_hal::{
    timer::timg::TimerGroup,
    uart::{Config as UartConfig, Parity, Uart},
    gpio::{AnyPin, Output, DriveMode},
    gpio::interconnect::{InputSignal, OutputSignal,},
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

const BUFFER_SIZE: usize = 64;
const UART_BAUD: u32 = 2400;
/// Ennyi µs-en belül az UART1 RX-en érkező bájtot visszhangnak tekintjük és eldobjuk.
/// Szükség esetén itt állítható.
const ECHO_WINDOW_US: u64 = 4600;

/// Az UART → USB irányban alkalmazott késleltetés (ms).
/// Állítsd a kívánt értékre.
const DELAY_US: u64 = 5;

/// Egy bejegyzés a körkörös bufferben
struct TimedByte {
    data: u8,
    timestamp: Instant,
}

/// Az utolsó UART1 TX bájt kiküldésének időpontja (µs felbontású Instant).
/// A Mutex<Cell<..>> azért kell, mert a 64 bites érték nem tárolható atomikusan minden célon.
static LAST_TX: Mutex<CriticalSectionRawMutex, Cell<Option<Instant>>> =
    Mutex::new(Cell::new(None));

/// Igaz, amíg egy bájt kiküldése folyamatban van.
static TX_ACTIVE: AtomicBool = AtomicBool::new(false);

/// Körkörös buffer (no_std, lock-free, single-producer / single-consumer)
struct CircularBuffer {
    buf: [TimedByte; BUFFER_SIZE],
    head: AtomicUsize, // író pozíció
    tail: AtomicUsize, // olvasó pozíció
}

impl CircularBuffer {
    const fn new() -> Self {
        // Instant::now() nem konstans, ezért dummy értékkel inicializálunk
        const DUMMY: TimedByte = TimedByte {
            data: 0,
            timestamp: Instant::from_ticks(0),
        };
        Self {
            buf: [DUMMY; BUFFER_SIZE],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    /// Új bájt berakása időbélyeggel (UART task hívja)
    fn push(&self, byte: u8, now: Instant) -> bool {
        let head = self.head.load(Ordering::Relaxed);
        let next = (head + 1) % BUFFER_SIZE;

        // Buffer tele van?
        if next == self.tail.load(Ordering::Acquire) {
            return false; // drop
        }

        // Biztonságos, mert SPSC és a head/tail atomikus
        unsafe {
            let ptr = self.buf.as_ptr() as *mut TimedByte;
            (*ptr.add(head)).data = byte;
            (*ptr.add(head)).timestamp = now;
        }

        self.head.store(next, Ordering::Release);
        true
    }

    /// A legöregebb bejegyzés kiolvasása (nem törli még)
    fn peek(&self) -> Option<(u8, Instant)> {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);

        if tail == head {
            return None;
        }

        unsafe {
            let entry = &*self.buf.as_ptr().add(tail);
            Some((entry.data, entry.timestamp))
        }
    }

    /// A legöregebb bejegyzés eldobása (után, hogy elküldtük)
    fn pop(&self) {
        let tail = self.tail.load(Ordering::Relaxed);
        let next = (tail + 1) % BUFFER_SIZE;
        self.tail.store(next, Ordering::Release);
    }
}

// Globális körkörös buffer
static CIRC_BUF: CircularBuffer = CircularBuffer::new();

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
async fn usb_to_uart_task(
    mut reader: esp_hal::usb::usb_serial_jtag::UsbSerialJtagRx<'static, Async>,
    mut writer: esp_hal::uart::UartTx<'static, Async>,
) {
    let mut buf = [0u8; BUFFER_SIZE];

    loop {
        match Read::read(&mut reader, &mut buf).await {
            Ok(n) if n > 0 => {
                for byte in &buf[..n] {
                    TX_ACTIVE.store(true, Ordering::Release);

                    let ok = Write::write_all(&mut writer, core::slice::from_ref(byte))
                        .await
                        .is_ok()
                        && Write::flush(&mut writer).await.is_ok();

                    // Időbélyeg: a bájt kiküldésének vége
                    LAST_TX.lock(|c| c.set(Some(Instant::now())));
                    TX_ACTIVE.store(false, Ordering::Release);

                    if !ok {
                        break;
                    }
                }
            }
            _ => {}
        }
    }
}

#[embassy_executor::task]
async fn uart_rx_task(mut reader: esp_hal::uart::UartRx<'static, Async>) {
    let mut byte = [0u8; 1];

    loop {
        match Read::read(&mut reader, &mut byte).await {
            Ok(1) => {
                let now = Instant::now();

                // Adás közben érkező bájt: biztosan visszhang
                if TX_ACTIVE.load(Ordering::Acquire) {
                    continue;
                }

                // Az utolsó TX időponttól számított ablakon belül érkezett?
                let in_window = LAST_TX
                    .lock(|c| c.get())
                    .map_or(false, |last| match now.checked_duration_since(last) {
                        Some(d) => d.as_micros() <= ECHO_WINDOW_US,
                        None => true, // a TX időbélyeg frissebb, mint a mostani -> ablakon belül
                    });

                if in_window {
                    continue; // visszhang, eldobjuk
                }

                let _ = CIRC_BUF.push(byte[0], now);
            }
            _ => {}
        }
    }
}

/// Körkörös buffer → USB (késleltetéssel)
#[embassy_executor::task]
async fn delayed_usb_tx_task(
    mut writer: esp_hal::usb::usb_serial_jtag::UsbSerialJtagTx<'static, Async>,
) {
    loop {
        if let Some((data, timestamp)) = CIRC_BUF.peek() {
            
            LED_SIGNAL.signal(());
            
            let elapsed = Instant::now().duration_since(timestamp);

            if elapsed >= Duration::from_micros(DELAY_US) {
                // Eltelt a késleltetés → küldjük
                let _ = Write::write_all(&mut writer, core::slice::from_ref(&data)).await;
                CIRC_BUF.pop();
            } else {
                // Még nem telt el → várunk a hátralévő időt
                let remaining = Duration::from_micros(DELAY_US) - elapsed;
                Timer::after(remaining).await;
            }
        } else {
            // Üres a buffer → kis szünet, hogy ne pörögjön feleslegesen
            Timer::after(Duration::from_micros(10)).await;
        }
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

    let usb = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();
    let (usb_rx, usb_tx) = usb.split();

    let uart_config = UartConfig::default()
        .with_baudrate(UART_BAUD)
        .with_parity(Parity::Even);

    let uart = Uart::new(peripherals.UART1, uart_config)
        .unwrap()
        .with_rx(InputSignal::from(peripherals.GPIO0).with_input_inverter(true))
        .with_tx(OutputSignal::from(peripherals.GPIO1).with_output_inverter(true))
        .into_async();

    let (uart_rx, uart_tx) = uart.split();
    
    let led = usb_uart_bridge::new_status_led();
    
    // Három task:
    // 1. USB → UART (eredeti)
    // 2. UART → körkörös buffer (időbélyeggel)
    // 3. körkörös buffer → USB (késleltetéssel)
    spawner.spawn(usb_to_uart_task(usb_rx, uart_tx).unwrap());
    spawner.spawn(uart_rx_task(uart_rx).unwrap());
    spawner.spawn(delayed_usb_tx_task(usb_tx).unwrap());
    spawner.spawn(led_task(led).unwrap());
}
