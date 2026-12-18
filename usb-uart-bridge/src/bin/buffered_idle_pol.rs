#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

use core::sync::atomic::{AtomicBool, AtomicU16, AtomicU32, AtomicU8, AtomicUsize, Ordering};

use embassy_executor::Spawner;
use embassy_futures::select::{select, Either};
use embassy_sync::blocking_mutex::raw::CriticalSectionRawMutex;
use embassy_sync::signal::Signal;
use embassy_time::{with_timeout, Duration, Instant, TimeoutError, Timer};
use embedded_io_async::{Read, Write};
use esp_backtrace as _;
use esp_hal::{
    gpio::interconnect::{InputSignal, OutputSignal},
    gpio::{AnyPin, DriveMode, Input, InputConfig, Level, Output, OutputConfig, Pull},
    ledc::{
        channel::{self, ChannelIFace},
        timer::{self, TimerIFace},
        LSGlobalClkSource, Ledc, LowSpeed,
    },
    time::Rate,
    timer::timg::TimerGroup,
    uart::{Config as UartConfig, Parity, Uart},
    usb::usb_serial_jtag::UsbSerialJtag,
    Async,
};

// ============================================================================
// General settings
// ============================================================================

/// Diagnostics on/off. When false, test elements are compiled out.
/// (Rust has no #define; this const bool is the equivalent.)
const DIAG_ENABLED: bool = false;

const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);
static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

// --- Startup polarity measurement (TX GPIO1 -> RX GPIO0 loopback signal path) ---
/// Number of measurements (alternating rising and falling edges, so half-and-half)
const POLARITY_MEASUREMENTS: u32 = 100;
/// Interval between two measurements
const POLARITY_PERIOD: Duration = Duration::from_millis(10);
/// How long to wait for the edge to appear on the input (µs)
const POLARITY_EDGE_TIMEOUT_US: u64 = 200;
/// Thresholds in tenths of a microsecond: 8 µs and 10 µs
const POLARITY_ON_LIMIT_X10: u32 = 80;
const POLARITY_OFF_LIMIT_X10: u32 = 100;

/// Startup indication: display polarity via blink duty cycle until USB data arrives
static STARTUP_BLINK: AtomicBool = AtomicBool::new(false);
/// Duty cycle of the LED's on phase within the 1 s period (%)
static STARTUP_DUTY_PCT: AtomicU8 = AtomicU8::new(50);
/// Signal: first USB data arrived, LED indicates traffic from here on
static LED_STARTUP_DONE: Signal<CriticalSectionRawMutex, ()> = Signal::new();
const STARTUP_BLINK_PERIOD_MS: u64 = 1000;

/// Initial UART baud rate
const UART_BAUD: u32 = 2400;
/// UART_BUF -> USB TX delay
const DELAY: Duration = Duration::from_micros(50);

const BUFFER_SIZE: usize = 64;
const USB_BUFFER_SIZE: usize = 128;

// ============================================================================
// Echo and probe windows per baud rate
// ============================================================================

/// Probe window is currently PROBE_FACTOR times the echo window; to be refined later.
const PROBE_FACTOR: u32 = 12;

/// (baud, echo window µs, probe window µs)
const BAUD_WINDOWS: [(u32, u32, u32); 7] = [
    (2400, 4700, 4700 * PROBE_FACTOR),     // 56400
    (9600, 1200, 1200 * PROBE_FACTOR),     // 14400
    (19200, 520, 520 * PROBE_FACTOR),      //  6240
    (38400, 310, 310 * PROBE_FACTOR),      //  3720
    (57600, 210, 210 * PROBE_FACTOR),      //  2520
    (76800, 170, 170 * PROBE_FACTOR),      //  2040
    (115_200, 120, 120 * PROBE_FACTOR),    //  1440
];

const fn echo_window_for(baud: u32) -> u32 {
    let mut i = 0;
    while i < BAUD_WINDOWS.len() {
        if BAUD_WINDOWS[i].0 == baud {
            return BAUD_WINDOWS[i].1;
        }
        i += 1;
    }
    // For baud rates not in the table: one byte time + margin
    11_500_000 / baud
}

const fn probe_window_for(baud: u32) -> u32 {
    let mut i = 0;
    while i < BAUD_WINDOWS.len() {
        if BAUD_WINDOWS[i].0 == baud {
            return BAUD_WINDOWS[i].2;
        }
        i += 1;
    }
    (11_500_000 / baud) * PROBE_FACTOR
}

static ECHO_WINDOW_US: AtomicU32 = AtomicU32::new(echo_window_for(UART_BAUD));
static PROBE_WINDOW_US: AtomicU32 = AtomicU32::new(probe_window_for(UART_BAUD));

// ============================================================================
// Idle / probe
// ============================================================================

/// Traffic-free time (µs) after which the bridge enters IDLE state
const IDLE_ENTER_US: u32 = 2_000_000;
/// Slot cadence at which the probe runs in IDLE state
const IDLE_PROBE_PERIOD: Duration = Duration::from_millis(200);

/// Connection probe query
const PROBE_PACKET: &[u8] = &[0x11, 0x00, 0x00, 0x02, 0x13];
/// Expected response length for the query
const PROBE_RESPONSE_LEN: u8 = 4;
/// Response acknowledgment byte
const PROBE_ACK: u8 = 0x00;

/// Number of (response) bytes dropped in the window
static PROBE_RX_COUNT: AtomicU8 = AtomicU8::new(0);
/// End of query transmission (start of response window)
static LAST_PROBE_US: AtomicU32 = AtomicU32::new(0);
/// True from query transmission until the end of the probe
static PROBE_STARTED: AtomicBool = AtomicBool::new(false);
/// True if the first byte of the response was 0x00 (device is alive and understands the baud rate)
static PROBE_OK: AtomicBool = AtomicBool::new(false);

/// True while the bridge is in IDLE state: UART RX data never goes to USB
static IDLE_MODE: AtomicBool = AtomicBool::new(false);

/// Number of consecutive failed probes before switching to the next baud in the list
const PROBE_FAIL_LIMIT: u8 = 15;
/// Consecutive failed probe count (reset by traffic or a successful probe)
static PROBE_FAILS: AtomicU8 = AtomicU8::new(0);
/// Baud switch requested by the probe (0 = none); executed by bridge_task
static AUTO_BAUD: AtomicU32 = AtomicU32::new(0);
/// Current UART baud rate
static CURRENT_BAUD: AtomicU32 = AtomicU32::new(UART_BAUD);

/// Baud rates tried cyclically in this order on probe failures
const BAUD_LIST: &[u32] = &[2400, 9600, 19200];

/// Next element in the list; if current is not in the list, the first element
fn next_baud(current: u32) -> u32 {
    let mut i = 0;
    while i < BAUD_LIST.len() {
        if BAUD_LIST[i] == current {
            return BAUD_LIST[(i + 1) % BAUD_LIST.len()];
        }
        i += 1;
    }
    BAUD_LIST[0]
}

// ============================================================================
// Diagnostics (DIAG_ENABLED)
// ============================================================================

/// Probe result toward USB: uppercase = success, lowercase = failure;
/// letter indicates baud (a = 2400, b = 9600, c = 19200)
static DIAG: AtomicU8 = AtomicU8::new(0);
/// '!' = failed apply_config
static DIAG2: AtomicU8 = AtomicU8::new(0);

fn diag_probe_result(ok: bool) {
    let base = match CURRENT_BAUD.load(Ordering::Relaxed) {
        2400 => b'a',
        9600 => b'b',
        19200 => b'c',
        _ => b'x',
    };
    DIAG.store(
        if ok { base.to_ascii_uppercase() } else { base },
        Ordering::Relaxed,
    );
}

// ============================================================================
// Baud rate switching (protocol-driven, host-requested)
// ============================================================================

const SET_BAUD_FRAME_LEN: usize = 5;
const BAUD_SAFETY: Duration = Duration::from_micros(1_000);
const BAUD_ACK_BYTE: u8 = 0x00;

// Command kinds
const KIND_SIMPLE: u8 = 0; // 0x46 / 0x47: switch after one ACK from the device
const KIND_EXT: u8 = 1; // 0x4B: device ACK + 2 data bytes, then host ACK

// States
const BAUD_NONE: u8 = 0;
const BAUD_WAIT_ACK1: u8 = 1; // command sent, waiting for device 0x00 ACK (from UART)
const BAUD_WAIT_DATA: u8 = 2; // (0x4B only) collecting 2 data bytes from device (from UART)
const BAUD_WAIT_USB_ACK: u8 = 3; // (0x4B only) waiting for host 0x00 ACK (from USB)
const BAUD_APPLY: u8 = 4; // switch is due

static BAUD_STATE: AtomicU8 = AtomicU8::new(BAUD_NONE);
static BAUD_KIND: AtomicU8 = AtomicU8::new(KIND_SIMPLE);
static BAUD_TARGET: AtomicU32 = AtomicU32::new(0);
/// Two data bytes of the 0x4B response (little-endian: first byte is low)
static BAUD_VALUE: AtomicU16 = AtomicU16::new(0);
static BAUD_DATA_COUNT: AtomicU8 = AtomicU8::new(0);
/// Timestamp when APPLY is due (µs, lower 32 bits)
static BAUD_DUE_US: AtomicU32 = AtomicU32::new(0);

// ============================================================================
// Activity / echo
// ============================================================================

static LAST_TX_US: AtomicU32 = AtomicU32::new(0);
static TX_ACTIVE: AtomicBool = AtomicBool::new(false);
static LAST_ACTIVITY_US: AtomicU32 = AtomicU32::new(0);

#[inline]
fn now_us() -> u32 {
    Instant::now().as_micros() as u32
}

#[inline]
fn mark_activity() {
    LAST_ACTIVITY_US.store(now_us(), Ordering::Relaxed);
}

/// Real USB<>UART traffic: resets both the idle counter and consecutive failed probes
#[inline]
fn mark_traffic() {
    mark_activity();
    PROBE_FAILS.store(0, Ordering::Relaxed);
}

fn uart_config(baud: u32) -> UartConfig {
    UartConfig::default()
        .with_baudrate(baud)
        .with_parity(Parity::Even)
}

// ============================================================================
// Baud switching: detection and state machine
// ============================================================================

fn baud_from_code(code: u8) -> Option<u32> {
    match code {
        0 => Some(2400),
        1 => Some(9600),
        2 => Some(19200),
        3 => Some(38400),
        4 => Some(57600),
        5 => Some(76800),
        6 => Some(115_200),
        _ => None,
    }
}

/// Detect baud-change request: (new baud, command kind)
/// Frame: [cmd, param_lo, param_hi, len, checksum]
fn detect_set_baud(data: &[u8]) -> Option<(u32, u8)> {
    if data.len() < SET_BAUD_FRAME_LEN {
        return None;
    }
    let sum = data[0]
        .wrapping_add(data[1])
        .wrapping_add(data[2])
        .wrapping_add(data[3]);
    if sum != data[4] {
        return None;
    }
    match data[0] {
        // SetBaudRate2400 / 9600: [cmd, 00, 00, 00, cmd]
        0x46 if data[1] == 0 && data[2] == 0 && data[3] == 0 => Some((2400, KIND_SIMPLE)),
        0x47 if data[1] == 0 && data[2] == 0 && data[3] == 0 => Some((9600, KIND_SIMPLE)),
        // SetBaudRate: [4b, code_lo, code_hi, 01, sum]
        0x4b if data[2] == 0 && data[3] == 0x01 => {
            baud_from_code(data[1]).map(|b| (b, KIND_EXT))
        }
        _ => None,
    }
}

/// Record switch request (command went out on UART1 TX)
fn baud_start(new_baud: u32, kind: u8) {
    BAUD_TARGET.store(new_baud, Ordering::Relaxed);
    BAUD_KIND.store(kind, Ordering::Relaxed);
    BAUD_VALUE.store(0, Ordering::Relaxed);
    BAUD_DATA_COUNT.store(0, Ordering::Relaxed);
    BAUD_STATE.store(BAUD_WAIT_ACK1, Ordering::Relaxed);
}

/// Clear request and stored value (on idle, or after switching)
fn baud_cancel() {
    BAUD_STATE.store(BAUD_NONE, Ordering::Relaxed);
    BAUD_TARGET.store(0, Ordering::Relaxed);
    BAUD_VALUE.store(0, Ordering::Relaxed);
    BAUD_DATA_COUNT.store(0, Ordering::Relaxed);
}

/// Process a filtered byte arriving from the device (UART side)
fn baud_on_rx(data: u8) {
    match BAUD_STATE.load(Ordering::Relaxed) {
        BAUD_WAIT_ACK1 => {
            if data == BAUD_ACK_BYTE {
                if BAUD_KIND.load(Ordering::Relaxed) == KIND_SIMPLE {
                    // 0x46 / 0x47: switch immediately after ACK
                    BAUD_DUE_US.store(now_us(), Ordering::Relaxed);
                    BAUD_STATE.store(BAUD_APPLY, Ordering::Relaxed);
                } else {
                    BAUD_STATE.store(BAUD_WAIT_DATA, Ordering::Relaxed);
                }
            }
            // Ignore other bytes and keep waiting for ACK
        }
        BAUD_WAIT_DATA => {
            let n = BAUD_DATA_COUNT.load(Ordering::Relaxed);
            let v = BAUD_VALUE.load(Ordering::Relaxed) | ((data as u16) << (8 * n as u32));
            BAUD_VALUE.store(v, Ordering::Relaxed);
            BAUD_DATA_COUNT.store(n + 1, Ordering::Relaxed);

            if n + 1 >= 2 {
                // Both data bytes arrived: wait for host ACK (from USB)
                BAUD_STATE.store(BAUD_WAIT_USB_ACK, Ordering::Relaxed);
            }
        }
        _ => {}
    }
}

/// Observe byte arriving from USB and forwarded to UART (host ACK)
fn baud_on_usb_byte(data: u8) {
    if BAUD_STATE.load(Ordering::Relaxed) == BAUD_WAIT_USB_ACK && data == BAUD_ACK_BYTE {
        // ACK went out on UART1 TX. Switch at the old baud after its echo expires
        // so the echo filter still drops the echo properly.
        let delay = ECHO_WINDOW_US.load(Ordering::Relaxed);
        BAUD_DUE_US.store(now_us().wrapping_add(delay), Ordering::Relaxed);
        BAUD_STATE.store(BAUD_APPLY, Ordering::Relaxed);
    }
}

/// Microseconds until switch is due (0 = now). None if no switch is pending.
fn baud_due_in_us() -> Option<u32> {
    if BAUD_STATE.load(Ordering::Relaxed) == BAUD_APPLY {
        let diff = BAUD_DUE_US.load(Ordering::Relaxed).wrapping_sub(now_us()) as i32;
        Some(if diff > 0 { diff as u32 } else { 0 })
    } else {
        None
    }
}

/// Reconfigure UART to the new baud rate and update echo/probe windows
async fn set_uart_baud(uart: &mut Uart<'static, Async>, new_baud: u32) -> bool {
    let _ = uart.flush_async().await;
    if uart.apply_config(&uart_config(new_baud)).is_ok() {
        ECHO_WINDOW_US.store(echo_window_for(new_baud), Ordering::Relaxed);
        PROBE_WINDOW_US.store(probe_window_for(new_baud), Ordering::Relaxed);
        CURRENT_BAUD.store(new_baud, Ordering::Relaxed);
        true
    } else {
        if DIAG_ENABLED {
            DIAG2.store(b'!', Ordering::Relaxed);
        }
        false
    }
}

/// Execute protocol-driven (host-requested) baud switch,
/// then reset flags and stored values
async fn apply_baud(uart: &mut Uart<'static, Async>) {
    let new_baud = BAUD_TARGET.load(Ordering::Relaxed);

    if new_baud != 0 {
        let _ = set_uart_baud(uart, new_baud).await;
    }

    baud_cancel();
    Timer::after(BAUD_SAFETY).await; // safety margin
    mark_traffic();
}

// ============================================================================
// Circular buffer
// ============================================================================

struct TimedByte {
    data: u8,
    timestamp: Instant,
}

struct CircularBuffer<const N: usize> {
    buf: [TimedByte; N],
    head: AtomicUsize,
    tail: AtomicUsize,
}

impl<const N: usize> CircularBuffer<N> {
    const fn new() -> Self {
        const DUMMY: TimedByte = TimedByte {
            data: 0,
            timestamp: Instant::from_ticks(0),
        };
        Self {
            buf: [DUMMY; N],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    fn push(&self, byte: u8, now: Instant) -> bool {
        let head = self.head.load(Ordering::Relaxed);
        let next = (head + 1) % N;
        if next == self.tail.load(Ordering::Acquire) {
            return false;
        }
        unsafe {
            let ptr = self.buf.as_ptr() as *mut TimedByte;
            (*ptr.add(head)).data = byte;
            (*ptr.add(head)).timestamp = now;
        }
        self.head.store(next, Ordering::Release);
        true
    }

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

    fn pop(&self) {
        let tail = self.tail.load(Ordering::Relaxed);
        self.tail.store((tail + 1) % N, Ordering::Release);
    }
}

/// UART1 RX -> delayed USB TX
static UART_BUF: CircularBuffer<BUFFER_SIZE> = CircularBuffer::new();
/// USB RX -> UART1 TX. Contains only host data; reception continues during IDLE.
static USB_BUF: CircularBuffer<USB_BUFFER_SIZE> = CircularBuffer::new();
/// Signal to bridge_task: new data arrived in USB_BUF
static USB_DATA: Signal<CriticalSectionRawMutex, ()> = Signal::new();

// ============================================================================
// UART write / read
// ============================================================================

/// Single byte to UART1 TX. The only place writing to UART is bridge_task's drain loop.
async fn write_byte(uart: &mut Uart<'static, Async>, byte: u8) -> bool {
    TX_ACTIVE.store(true, Ordering::Release);
    let ok = Write::write_all(uart, core::slice::from_ref(&byte))
        .await
        .is_ok()
        && Write::flush(uart).await.is_ok();
    LAST_TX_US.store(now_us(), Ordering::Relaxed);
    TX_ACTIVE.store(false, Ordering::Release);
    ok
}

/// Handle incoming UART byte (echo / probe window / idle drop / baud switch / forward)
fn handle_uart_rx_byte(data: u8) {
    let now = Instant::now();

    // Byte arriving during transmit: certainly an echo
    if TX_ACTIVE.load(Ordering::Acquire) {
        return;
    }

    // Byte within echo window after last TX: echo, drop it
    let now32 = now.as_micros() as u32;
    let elapsed = now32.wrapping_sub(LAST_TX_US.load(Ordering::Relaxed));
    if elapsed <= ECHO_WINDOW_US.load(Ordering::Relaxed) {
        return;
    }

    // Response to probe query: count and drop
    if PROBE_STARTED.load(Ordering::Acquire) {
        let since_probe = now32.wrapping_sub(LAST_PROBE_US.load(Ordering::Relaxed));
        if since_probe <= PROBE_WINDOW_US.load(Ordering::Relaxed) {
            let count = PROBE_RX_COUNT.load(Ordering::Relaxed);
            // First byte of response determines whether the probe succeeded
            if count == 0 && data == PROBE_ACK {
                PROBE_OK.store(true, Ordering::Release);
            }
            PROBE_RX_COUNT.store(count.saturating_add(1), Ordering::Relaxed);
            return;
        }
    }

    // During IDLE, UART RX data must never go to USB
    if IDLE_MODE.load(Ordering::Acquire) {
        return;
    }

    // Monitor baud switch; byte still proceeds toward USB
    baud_on_rx(data);
    mark_traffic();
    let _ = UART_BUF.push(data, now);
}

// ============================================================================
// Probe state machine
// ============================================================================

#[derive(Clone, Copy)]
enum Probe {
    Off,
    /// Query bytes are in probe_out, waiting to be sent
    SendingQuery,
    /// Query sent; waiting for response until deadline
    WaitResponse { deadline: Instant },
    /// Response arrived; ACK is due at ack_time
    WaitAckTime { ack_time: Instant, deadline: Instant },
    /// ACK is in probe_out, waiting to be sent
    SendingAck { deadline: Instant },
    /// ACK sent; waiting out echo and end of window
    Tail { until: Instant },
}

/// End of a probe. When evaluate == true, also evaluate the result:
///  - 0x00 first response byte: resets error counter
///  - no response or different first byte: increments counter, and on reaching
///    PROBE_FAIL_LIMIT requests switching to next baud in list (AUTO_BAUD)
/// Does not clear IDLE state.
fn probe_end(evaluate: bool) {
    PROBE_STARTED.store(false, Ordering::Release);

    if evaluate {
        let ok = PROBE_OK.load(Ordering::Acquire);
        if DIAG_ENABLED {
            diag_probe_result(ok);
        }

        if ok {
            PROBE_FAILS.store(0, Ordering::Relaxed);
        } else {
            let fails = PROBE_FAILS.load(Ordering::Relaxed).saturating_add(1);
            if fails >= PROBE_FAIL_LIMIT {
                PROBE_FAILS.store(0, Ordering::Relaxed);
                AUTO_BAUD.store(
                    next_baud(CURRENT_BAUD.load(Ordering::Relaxed)),
                    Ordering::Relaxed,
                );
            } else {
                PROBE_FAILS.store(fails, Ordering::Relaxed);
            }
        }
    }
}

// ============================================================================
// Tasks
// ============================================================================

/// Decide polarity from measured averages (tenths of µs). true = invert.
///  - on < 8 µs and off > 10 µs: inverted
///  - on > 8 µs and off < 10 µs: non-inverted
///  - otherwise: whether first value is less than second; on equality, previous (inverted) behavior
fn decide_inverted(on_x10: u32, off_x10: u32) -> bool {
    if on_x10 < POLARITY_ON_LIMIT_X10 && off_x10 > POLARITY_OFF_LIMIT_X10 {
        true
    } else if on_x10 > POLARITY_ON_LIMIT_X10 && off_x10 < POLARITY_OFF_LIMIT_X10 {
        false
    } else {
        on_x10 <= off_x10
    }
}

/// Startup measurement: toggle GPIO1 (TX) and measure how long GPIO0 (RX) takes
/// to follow rising (on) and falling (off) edges. Returns true if serial signals must be inverted.
///
/// Both pins are borrowed only for the measurement (unsafe steal, as with LEDC) and
/// dropped at the end so UART can take the GPIO0/GPIO1 singletons afterward.
async fn measure_polarity() -> bool {
    let mut pin1 = Output::new(unsafe { AnyPin::steal(1) }, Level::Low, OutputConfig::default());
    let pin0 = Input::new(
        unsafe { AnyPin::steal(0) },
        InputConfig::default().with_pull(Pull::None),
    );

    Timer::after(POLARITY_PERIOD).await; // let the line settle

    let mut sum_on: u32 = 0;
    let mut n_on: u32 = 0;
    let mut sum_off: u32 = 0;
    let mut n_off: u32 = 0;
    let mut high = false;

    for _ in 0..POLARITY_MEASUREMENTS {
        let target_high = !high;
        let start = Instant::now();
        let deadline = start + Duration::from_micros(POLARITY_EDGE_TIMEOUT_US);

        if target_high {
            pin1.set_high();
        } else {
            pin1.set_low();
        }

        // Wait for the edge to appear (short blocking measurement, as in the diagnostic program)
        while Instant::now() < deadline {
            if pin0.is_high() == target_high {
                let delta = Instant::now().duration_since(start).as_micros() as u32;
                if target_high {
                    sum_on += delta;
                    n_on += 1;
                } else {
                    sum_off += delta;
                    n_off += 1;
                }
                break;
            }
        }

        high = target_high;
        Timer::after(POLARITY_PERIOD).await;
    }

    pin1.set_low();

    // If either edge was never seen, keep the previous (inverted) behavior
    if n_on == 0 || n_off == 0 {
        return true;
    }
    decide_inverted(sum_on * 10 / n_on, sum_off * 10 / n_off)
}

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) -> ! {
    // Startup indication: display polarity with a 1 s period blink
    // until data arrives from USB (LED is active-low: set_low = on)
    if STARTUP_BLINK.load(Ordering::Relaxed) {
        let duty = STARTUP_DUTY_PCT.load(Ordering::Relaxed) as u64;
        let on_ms = STARTUP_BLINK_PERIOD_MS * duty / 100;
        let off_ms = STARTUP_BLINK_PERIOD_MS - on_ms;

        loop {
            led.set_low();
            if with_timeout(Duration::from_millis(on_ms), LED_STARTUP_DONE.wait())
                .await
                .is_ok()
            {
                break;
            }
            led.set_high();
            if with_timeout(Duration::from_millis(off_ms), LED_STARTUP_DONE.wait())
                .await
                .is_ok()
            {
                break;
            }
        }
        led.set_high();
        LED_SIGNAL.reset(); // clear signals accumulated during startup
    }

    // Normal operation: LED indicates traffic
    loop {
        match with_timeout(LED_MIN_ON_DURATION, LED_SIGNAL.wait()).await {
            Ok(()) => led.set_low(),
            Err(TimeoutError) => led.set_high(),
        }
    }
}

/// Continuously read USB RX with timestamps into USB_BUF (even during IDLE). If the buffer
/// is full, wait: backpressure forms on USB and no data is lost.
#[embassy_executor::task]
async fn usb_rx_task(mut usb_rx: esp_hal::usb::usb_serial_jtag::UsbSerialJtagRx<'static, Async>) {
    let mut buf = [0u8; BUFFER_SIZE];

    loop {
        match Read::read(&mut usb_rx, &mut buf).await {
            Ok(n) if n > 0 => {
                LED_STARTUP_DONE.signal(()); // end startup blink
                for &b in &buf[..n] {
                    while !USB_BUF.push(b, Instant::now()) {
                        USB_DATA.signal(());
                        Timer::after(Duration::from_micros(200)).await;
                    }
                }
                USB_DATA.signal(());
            }
            _ => {}
        }
    }
}

/// The single UART writer task: USB_BUF -> UART1 TX, UART1 RX -> UART_BUF,
/// IDLE state and probe, baud switching.
///
/// The only place writing to UART is the drain loop's `write_byte` call. Probe bytes
/// (query, ACK) go out from the small `probe_out` buffer and take priority over host data,
/// so host data accumulating in USB_BUF during IDLE does not interleave with probe traffic.
#[embassy_executor::task]
async fn bridge_task(mut uart: Uart<'static, Async>) {
    let mut uart_byte = [0u8; 1];
    let mut frame_acc = [0u8; SET_BAUD_FRAME_LEN];
    let mut frame_len: usize = 0;

    let mut probe = Probe::Off;
    let mut probe_out = [0u8; 8];
    let mut probe_out_len: usize = 0;
    let mut probe_out_pos: usize = 0;

    // IDLE state
    let mut idle = false;
    let mut exit_pending = false; // USB data arrived: exit at end of slot
    let mut slot_end = Instant::now(); // end of current 200 ms slot

    loop {
        // 0) Baud switch requested due to probe failures: before draining USB_BUF,
        //    so waiting host data goes out at the new baud rate
        let auto = AUTO_BAUD.load(Ordering::Relaxed);
        if auto != 0 {
            AUTO_BAUD.store(0, Ordering::Relaxed);
            let _ = set_uart_baud(&mut uart, auto).await;
            Timer::after(BAUD_SAFETY).await;
            mark_activity();
            continue;
        }

        // 1) UART1 TX: probe bytes first, then (only in normal state) USB_BUF
        loop {
            let from_probe = probe_out_pos < probe_out_len;
            let byte = if from_probe {
                probe_out[probe_out_pos]
            } else if !idle {
                match USB_BUF.peek() {
                    Some((b, _)) => b,
                    None => break,
                }
            } else {
                break; // during IDLE, host data waits in USB_BUF
            };

            let ok = write_byte(&mut uart, byte).await;

            // --- probe's own byte ---
            if from_probe {
                if !ok {
                    // Write error: abort probe, does not count as a failed query
                    probe_out_len = 0;
                    probe_out_pos = 0;
                    probe = Probe::Off;
                    probe_end(false);
                    break;
                }

                probe_out_pos += 1;
                if probe_out_pos >= probe_out_len {
                    probe_out_len = 0;
                    probe_out_pos = 0;

                    let p = probe;
                    match p {
                        Probe::SendingQuery => {
                            // Query sent: response window starts here
                            let window_us = PROBE_WINDOW_US.load(Ordering::Relaxed);
                            LAST_PROBE_US.store(now_us(), Ordering::Relaxed);
                            PROBE_STARTED.store(true, Ordering::Release);
                            probe = Probe::WaitResponse {
                                deadline: Instant::now()
                                    + Duration::from_micros(window_us as u64),
                            };
                        }
                        Probe::SendingAck { deadline } => {
                            // ACK sent: wait at least 1 echo window, up to end of window
                            let echo_us = ECHO_WINDOW_US.load(Ordering::Relaxed) as u64;
                            let echo_end = Instant::now() + Duration::from_micros(echo_us);
                            probe = Probe::Tail {
                                until: if echo_end > deadline { echo_end } else { deadline },
                            };
                        }
                        _ => {}
                    }
                }
                continue; // probe byte is not activity and not part of baud logic
            }

            // --- host byte ---
            USB_BUF.pop();
            mark_traffic();
            if !ok {
                break;
            }

            // Baud switch: watch for host ACK (0x4B)
            baud_on_usb_byte(byte);

            // Sliding window for baud frame
            if frame_len < SET_BAUD_FRAME_LEN {
                frame_acc[frame_len] = byte;
                frame_len += 1;
            } else {
                frame_acc.copy_within(1..SET_BAUD_FRAME_LEN, 0);
                frame_acc[SET_BAUD_FRAME_LEN - 1] = byte;
            }

            if frame_len >= SET_BAUD_FRAME_LEN {
                if let Some((new_baud, kind)) = detect_set_baud(&frame_acc) {
                    frame_len = 0;
                    baud_start(new_baud, kind); // traffic continues at current baud
                }
            }
        }

        // 2) Due host-requested baud switch
        if baud_due_in_us() == Some(0) {
            apply_baud(&mut uart).await;
            continue;
        }

        // 3) Timed probe steps
        let now = Instant::now();
        let p = probe;
        match p {
            Probe::WaitResponse { deadline } if now >= deadline => {
                // No usable response (or first byte wasn't 0x00): no ACK
                probe = Probe::Off;
                probe_end(true);
                continue; // let any automatic baud switch run immediately
            }
            Probe::WaitAckTime { ack_time, deadline } if now >= ack_time => {
                probe_out[0] = PROBE_ACK;
                probe_out_len = 1;
                probe_out_pos = 0;
                probe = Probe::SendingAck { deadline };
                continue; // drain loop sends it immediately
            }
            Probe::Tail { until } if now >= until => {
                probe = Probe::Off;
                probe_end(true);
                continue;
            }
            _ => {}
        }

        // 3b) IDLE state: slots, exit
        if idle {
            // USB data arrived: exit after running probe finishes
            if USB_BUF.peek().is_some() {
                exit_pending = true;
            }

            if matches!(probe, Probe::Off) && probe_out_len == 0 {
                if exit_pending {
                    // Probe finished: return to normal state, USB_BUF data can go out
                    idle = false;
                    exit_pending = false;
                    IDLE_MODE.store(false, Ordering::Release);
                    PROBE_STARTED.store(false, Ordering::Release);
                    mark_activity();
                    continue;
                }

                if now >= slot_end {
                    // Next slot: new probe (200 ms cadence unchanged)
                    slot_end = slot_end + IDLE_PROBE_PERIOD;
                    if slot_end <= now {
                        slot_end = now + IDLE_PROBE_PERIOD;
                    }

                    PROBE_RX_COUNT.store(0, Ordering::Relaxed);
                    PROBE_OK.store(false, Ordering::Release);
                    probe_out[..PROBE_PACKET.len()].copy_from_slice(PROBE_PACKET);
                    probe_out_len = PROBE_PACKET.len();
                    probe_out_pos = 0;
                    probe = Probe::SendingQuery;
                    continue; // drain loop sends it immediately
                }
            }
        }

        // 4) Wait: enter IDLE / baud action / probe event / end of slot
        let elapsed = now_us().wrapping_sub(LAST_ACTIVITY_US.load(Ordering::Relaxed));
        let mut wait = if idle {
            Duration::from_secs(1)
        } else {
            Duration::from_micros(IDLE_ENTER_US.saturating_sub(elapsed) as u64)
        };
        if let Some(due) = baud_due_in_us() {
            wait = wait.min(Duration::from_micros(due as u64));
        }
        let probe_event = match probe {
            Probe::WaitResponse { deadline } => Some(deadline),
            Probe::WaitAckTime { ack_time, .. } => Some(ack_time),
            Probe::Tail { until } => Some(until),
            _ => None,
        };
        if let Some(t) = probe_event {
            wait = wait.min(t.saturating_duration_since(Instant::now()));
        }
        if idle && matches!(probe, Probe::Off) && probe_out_len == 0 {
            wait = wait.min(slot_end.saturating_duration_since(Instant::now()));
        }

        match select(
            with_timeout(wait, USB_DATA.wait()),
            Read::read(&mut uart, &mut uart_byte),
        )
        .await
        {
            Either::First(Ok(())) => {}
            Either::First(Err(TimeoutError)) => {
                // 2 s traffic-free, both buffers empty: enter IDLE state
                let elapsed = now_us().wrapping_sub(LAST_ACTIVITY_US.load(Ordering::Relaxed));
                if !idle
                    && elapsed >= IDLE_ENTER_US
                    && USB_BUF.peek().is_none()
                    && UART_BUF.peek().is_none()
                {
                    // Clear pending switch request, stored value, and frame window
                    baud_cancel();
                    frame_len = 0;

                    idle = true;
                    exit_pending = false;
                    IDLE_MODE.store(true, Ordering::Release);
                    slot_end = Instant::now(); // first probe starts immediately
                }
            }
            Either::Second(Ok(1)) => {
                handle_uart_rx_byte(uart_byte[0]);

                // Did the full response starting with 0x00 arrive? ACK is due after
                // 4th byte + 1 echo window
                if let Probe::WaitResponse { deadline } = probe {
                    if PROBE_OK.load(Ordering::Acquire)
                        && PROBE_RX_COUNT.load(Ordering::Relaxed) >= PROBE_RESPONSE_LEN
                    {
                        let echo_us = ECHO_WINDOW_US.load(Ordering::Relaxed) as u64;
                        probe = Probe::WaitAckTime {
                            ack_time: Instant::now() + Duration::from_micros(echo_us),
                            deadline,
                        };
                    }
                }
            }
            Either::Second(_) => {}
        }
    }
}

#[embassy_executor::task]
async fn delayed_usb_tx_task(
    mut writer: esp_hal::usb::usb_serial_jtag::UsbSerialJtagTx<'static, Async>,
) {
    loop {
        if let Some((data, timestamp)) = UART_BUF.peek() {
            LED_SIGNAL.signal(());
            let elapsed = Instant::now().duration_since(timestamp);
            if elapsed >= DELAY {
                let _ = Write::write_all(&mut writer, core::slice::from_ref(&data)).await;
                UART_BUF.pop();
                mark_traffic();
            } else {
                Timer::after(DELAY - elapsed).await;
            }
        } else {
            if DIAG_ENABLED {
                for d in [&DIAG, &DIAG2] {
                    let b = d.load(Ordering::Relaxed);
                    if b != 0 {
                        d.store(0, Ordering::Relaxed);
                        let _ = Write::write_all(&mut writer, core::slice::from_ref(&b)).await;
                    }
                }
            }
            Timer::after(Duration::from_micros(5)).await;
        }
    }
}

#[esp_rtos::main]
async fn main(spawner: Spawner) {
    let peripherals = esp_hal::init(esp_hal::Config::default());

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

        let mut channel0 = ledc.channel(channel::Number::Channel0, unsafe { AnyPin::steal(7) });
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

    // Startup polarity measurement (100 measurements, every 10 ms): is serial path inverted
    let inverted = measure_polarity().await;
    STARTUP_DUTY_PCT.store(if inverted { 10 } else { 90 }, Ordering::Relaxed);
    STARTUP_BLINK.store(true, Ordering::Relaxed);

    let usb = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();
    let (usb_rx, usb_tx) = usb.split();

    let uart = Uart::new(peripherals.UART1, uart_config(UART_BAUD))
        .unwrap()
        .with_rx(InputSignal::from(peripherals.GPIO0).with_input_inverter(inverted))
        .with_tx(OutputSignal::from(peripherals.GPIO1).with_output_inverter(inverted))
        .into_async();

    // No split: full Uart belongs to bridge_task (apply_config for baud switching)

    let led = usb_uart_bridge::new_status_led();
    mark_activity();

    spawner.spawn(usb_rx_task(usb_rx).unwrap());
    spawner.spawn(bridge_task(uart).unwrap());
    spawner.spawn(delayed_usb_tx_task(usb_tx).unwrap());
    spawner.spawn(led_task(led).unwrap());
}
