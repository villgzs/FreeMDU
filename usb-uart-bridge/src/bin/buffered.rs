#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

// use core::sync::atomic::{AtomicBool, Ordering};
use core::sync::atomic::{AtomicU8, AtomicUsize, Ordering};
use embassy_executor::Spawner;
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
// use embassy_sync::{
//    blocking_mutex::raw::CriticalSectionRawMutex,
//    signal::Signal,
// };
use embassy_time::{Duration, Instant, TimeoutError, Timer};
use embedded_io_async::{Read, Write};
use esp_backtrace as _;
use esp_hal::{
    Async,
    gpio::interconnect::{InputSignal, OutputSignal},
    gpio::{AnyPin, DriveMode, Output},
    ledc::{
        LSGlobalClkSource, Ledc, LowSpeed,
        channel::{self, ChannelIFace},
        timer::{self, TimerIFace},
    },
    time::Rate,
    timer::timg::TimerGroup,
    uart::{Config as UartConfig, Parity, Uart},
    usb::usb_serial_jtag::UsbSerialJtag,
};

// Minimum LED on-time after each transmission
const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);

static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

const BUFFER_SIZE: usize = 64;
const UART_BAUD: u32 = 2400;

/// Delay applied in the UART -> USB direction (in microseconds, despite the typo in the original comment).
/// Adjust to the desired value.
const DELAY_US: u64 = 5;

/// Single entry in the circular buffer
struct TimedByte {
    data: u8,
    timestamp: Instant,
}

/// Circular buffer (no_std, lock-free, single-producer / single-consumer)
struct CircularBuffer {
    buf: [TimedByte; BUFFER_SIZE],
    head: AtomicUsize, // write index
    tail: AtomicUsize, // read index
}

impl CircularBuffer {
    const fn new() -> Self {
        // Instant::now() is not const, so initialize with a dummy value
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

    /// Push a new byte with a timestamp (called by the UART task)
    fn push(&self, byte: u8, now: Instant) -> bool {
        let head = self.head.load(Ordering::Relaxed);
        let next = (head + 1) % BUFFER_SIZE;

        // Is the buffer full?
        if next == self.tail.load(Ordering::Acquire) {
            return false; // drop
        }

        // Safe because this is SPSC and head/tail are atomic
        unsafe {
            let ptr = self.buf.as_ptr() as *mut TimedByte;
            (*ptr.add(head)).data = byte;
            (*ptr.add(head)).timestamp = now;
        }

        self.head.store(next, Ordering::Release);
        true
    }

    /// Read the oldest entry without removing it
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

    /// Discard the oldest entry (after it has been sent)
    fn pop(&self) {
        let tail = self.tail.load(Ordering::Relaxed);
        let next = (tail + 1) % BUFFER_SIZE;
        self.tail.store(next, Ordering::Release);
    }
}

// Global circular buffer
static CIRC_BUF: CircularBuffer = CircularBuffer::new();

static GOOUT: AtomicU8 = AtomicU8::new(0);
static COMEIN: AtomicU8 = AtomicU8::new(0);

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
                    if Write::write_all(&mut writer, core::slice::from_ref(byte))
                        .await
                        .is_err()
                    {
                        break;
                    }
                    GOOUT.store(
                        GOOUT.load(Ordering::Relaxed).wrapping_add(1),
                        Ordering::Relaxed,
                    );
                }
            }
            _ => {}
        }
    }
}

/// UART -> circular buffer (stores only, does not send immediately)
#[embassy_executor::task]
async fn uart_rx_task(mut reader: esp_hal::uart::UartRx<'static, Async>) {
    let mut byte = [0u8; 1];

    loop {
        match Read::read(&mut reader, &mut byte).await {
            Ok(1) => {
                let now = Instant::now();

                // Echo filtering: skip buffering if still waiting for an echo
                if COMEIN.load(Ordering::Relaxed) != GOOUT.load(Ordering::Relaxed) {
                    COMEIN.store(
                        COMEIN.load(Ordering::Relaxed).wrapping_add(1),
                        Ordering::Relaxed,
                    );
                    continue;
                }

                // Push into the circular buffer with a timestamp
                let _ = CIRC_BUF.push(byte[0], now);
            }
            _ => {}
        }
    }
}

/// Circular buffer -> USB (with delay)
#[embassy_executor::task]
async fn delayed_usb_tx_task(
    mut writer: esp_hal::usb::usb_serial_jtag::UsbSerialJtagTx<'static, Async>,
) {
    loop {
        if let Some((data, timestamp)) = CIRC_BUF.peek() {
            LED_SIGNAL.signal(());

            let elapsed = Instant::now().duration_since(timestamp);

            if elapsed >= Duration::from_micros(DELAY_US) {
                // Delay elapsed -> send
                let _ = Write::write_all(&mut writer, core::slice::from_ref(&data)).await;
                CIRC_BUF.pop();
            } else {
                // Delay not yet elapsed -> wait for the remaining time
                let remaining = Duration::from_micros(DELAY_US) - elapsed;
                Timer::after(remaining).await;
            }
        } else {
            // Buffer is empty -> short pause to avoid busy spinning
            Timer::after(Duration::from_micros(10)).await;
        }
    }
}

#[esp_rtos::main]
async fn main(spawner: Spawner) {
    let peripherals = esp_hal::init(esp_hal::Config::default());

    // =====================================================
    // 100 kHz, 50% duty PWM on GPIO7 (LEDC)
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

        let mut channel0 =
            ledc.channel(channel::Number::Channel0, unsafe { AnyPin::steal(7) });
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

    // Tasks:
    // 1. USB -> UART (original)
    // 2. UART -> circular buffer (with timestamp)
    // 3. Circular buffer -> USB (with delay)
    // 4. Status LED
    spawner.spawn(usb_to_uart_task(usb_rx, uart_tx).unwrap());
    spawner.spawn(uart_rx_task(uart_rx).unwrap());
    spawner.spawn(delayed_usb_tx_task(usb_tx).unwrap());
    spawner.spawn(led_task(led).unwrap());
}
