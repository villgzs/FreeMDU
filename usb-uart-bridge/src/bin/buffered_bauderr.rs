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
    gpio::{AnyPin, DriveMode, Output},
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

const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);
static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

const UART_BAUD: u32 = 2400;
const DELAY: Duration = Duration::from_micros(5);

// const ECHO_MARGIN_US: u32 = 120;
/// (baud, echo-ablak µs, probe-ablak µs)
/// A probe-ablak egyelőre az echo-ablak 13-szorosa, később pontosítandó.
const PROBE_FACTOR: u32 = 12;

const BAUD_WINDOWS: [(u32, u32, u32); 7] = [
    (2400,    4700, 4700 * PROBE_FACTOR),   // 61100
    (9600,    1200, 1200 * PROBE_FACTOR),   // 15600
    (19200,    590,  590 * PROBE_FACTOR),   //  7670
    (38400,    310,  310 * PROBE_FACTOR),   //  4030
    (57600,    210,  210 * PROBE_FACTOR),   //  2730
    (76800,    170,  170 * PROBE_FACTOR),   //  2210
    (115_200,  120,  120 * PROBE_FACTOR),   //  1560
];

const fn echo_window_for(baud: u32) -> u32 {
    let mut i = 0;
    while i < BAUD_WINDOWS.len() {
        if BAUD_WINDOWS[i].0 == baud {
            return BAUD_WINDOWS[i].1;
        }
        i += 1;
    }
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
    (11_500_000 / baud ) * PROBE_FACTOR
}

static ECHO_WINDOW_US: AtomicU32 = AtomicU32::new(echo_window_for(UART_BAUD));
static PROBE_WINDOW_US: AtomicU32 = AtomicU32::new(probe_window_for(UART_BAUD));

// Idle / probe
const IDLE_TIMEOUT_US: u32 = 1_000_000;
const PROBE_PACKET: &[u8] = &[0x11, 0x00, 0x00, 0x02, 0x13];
const PROBE_RESPONSE_LEN: u8 = 4;
const PROBE_ACK: u8 = 0x00;

static PROBE_RX_COUNT: AtomicU8 = AtomicU8::new(0);
static LAST_PROBE_US: AtomicU32 = AtomicU32::new(0);
static PROBE_STARTED: AtomicBool = AtomicBool::new(false);

// Baudváltás
// const SET_BAUD_FRAME_LEN: usize = 5;
// const WAIT_MULTIPLIER: u32 = 4;
// const BAUD_SAFETY: Duration = Duration::from_micros(1_000);

// --- Baudváltás ---
const SET_BAUD_FRAME_LEN: usize = 5;
const BAUD_SAFETY: Duration = Duration::from_micros(1_000);
const BAUD_ACK_BYTE: u8 = 0x00;
/// A 0x4B parancs adatbájtjai után ennyi echo-ablakot várunk az ack küldése előtt
//  const BAUD_ACK2_ECHO_MULT: u32 = 1;

// Parancsfajták
const KIND_SIMPLE: u8 = 0; // 0x46 / 0x47: egy nyugtát várunk
const KIND_EXT: u8 = 1;    // 0x4B: nyugta + 2 adatbájt + nyugta küldése

// Állapotok
const BAUD_NONE: u8 = 0;
const BAUD_WAIT_ACK1: u8 = 1;     // parancs kiment, várjuk a készülék 0x00 nyugtáját (UART felől)
const BAUD_WAIT_DATA: u8 = 2;     // (csak 0x4B) a készülék 2 adatbájtját gyűjtjük (UART felől)
const BAUD_WAIT_USB_ACK: u8 = 3;  // (csak 0x4B) várjuk a host 0x00 nyugtáját (USB felől)
const BAUD_APPLY: u8 = 4;         // a váltás esedékes

static BAUD_STATE: AtomicU8 = AtomicU8::new(BAUD_NONE);
static BAUD_KIND: AtomicU8 = AtomicU8::new(KIND_SIMPLE);
static BAUD_TARGET: AtomicU32 = AtomicU32::new(0);
/// A 0x4B válasz két adatbájtja (little-endian: az első bájt az alsó)
static BAUD_VALUE: AtomicU16 = AtomicU16::new(0);
static BAUD_DATA_COUNT: AtomicU8 = AtomicU8::new(0);
/// Az esedékes művelet időpontja (µs, alsó 32 bit)
static BAUD_DUE_US: AtomicU32 = AtomicU32::new(0);

// Aktivitás / echo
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

fn uart_config(baud: u32) -> UartConfig {
    UartConfig::default()
        .with_baudrate(baud)
        .with_parity(Parity::Even)
}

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

/// Baudváltó kérés felismerése: (új baud, parancsfajta)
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
        // SetBaudRate2400/9600: [cmd, 00, 00, 00, cmd]
        0x46 if data[1] == 0 && data[2] == 0 && data[3] == 0 => Some((2400, KIND_SIMPLE)),
        0x47 if data[1] == 0 && data[2] == 0 && data[3] == 0 => Some((9600, KIND_SIMPLE)),
        // SetBaudRate: [4b, kód_lo, kód_hi, 01, összeg]
        0x4b if data[2] == 0 && data[3] == 0x01 => {
            baud_from_code(data[1]).map(|b| (b, KIND_EXT))
        }
        _ => None,
    }
}

// --- Circular buffer (UART RX -> késleltetett USB TX) ---

struct TimedByte {
    data: u8,
    timestamp: Instant,
}

const BUFFER_SIZE: usize = 64;
const USB_BUFFER_SIZE: usize = 128;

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

/// UART1 RX -> késleltetett USB TX
static UART_BUF: CircularBuffer<BUFFER_SIZE> = CircularBuffer::new();
/// USB RX -> UART1 TX (folyamatos vétel, a kiürítés megállítható)
static USB_BUF: CircularBuffer<USB_BUFFER_SIZE> = CircularBuffer::new();
/// Jelzés a bridge_task-nak: új adat érkezett az USB_BUF-ba
static USB_DATA: Signal<CriticalSectionRawMutex, ()> = Signal::new();

// --- UART TX egy bájt ---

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

/// Bejövő UART bájt kezelése (echo / probe / továbbítás)
fn handle_uart_rx_byte(data: u8) {
    let now = Instant::now();

    if TX_ACTIVE.load(Ordering::Acquire) {
        return;
    }

    let now32 = now.as_micros() as u32;
    let elapsed = now32.wrapping_sub(LAST_TX_US.load(Ordering::Relaxed));
    if elapsed <= ECHO_WINDOW_US.load(Ordering::Relaxed) {
        return;
    }

    if PROBE_STARTED.load(Ordering::Acquire) {
        let since_probe = now32.wrapping_sub(LAST_PROBE_US.load(Ordering::Relaxed));
        if since_probe <= PROBE_WINDOW_US.load(Ordering::Relaxed) {
            let count = PROBE_RX_COUNT.load(Ordering::Relaxed).saturating_add(1);
            PROBE_RX_COUNT.store(count, Ordering::Relaxed);
            return;
        }
    }

    baud_on_rx(data);

    let _ = UART_BUF.push(data, now);
}

/// Váltási kérelem rögzítése (a parancs kiment az UART1 TX-en)
fn baud_start(new_baud: u32, kind: u8) {
    BAUD_TARGET.store(new_baud, Ordering::Relaxed);
    BAUD_KIND.store(kind, Ordering::Relaxed);
    BAUD_VALUE.store(0, Ordering::Relaxed);
    BAUD_DATA_COUNT.store(0, Ordering::Relaxed);
    BAUD_STATE.store(BAUD_WAIT_ACK1, Ordering::Relaxed);
}

/// Kérelem és a tárolt érték törlése (idle esetén, vagy a váltás után)
fn baud_cancel() {
    BAUD_STATE.store(BAUD_NONE, Ordering::Relaxed);
    BAUD_TARGET.store(0, Ordering::Relaxed);
    BAUD_VALUE.store(0, Ordering::Relaxed);
    BAUD_DATA_COUNT.store(0, Ordering::Relaxed);
}

/// A készüléktől érkezett (szűrt) bájt feldolgozása a váltási állapotgépben
fn baud_on_rx(data: u8) {
    match BAUD_STATE.load(Ordering::Relaxed) {
        BAUD_WAIT_ACK1 => {
            if data == BAUD_ACK_BYTE {
                if BAUD_KIND.load(Ordering::Relaxed) == KIND_SIMPLE {
                    // 0x46 / 0x47: a nyugta után azonnal váltunk
                    BAUD_DUE_US.store(now_us(), Ordering::Relaxed);
                    BAUD_STATE.store(BAUD_APPLY, Ordering::Relaxed);
                } else {
                    BAUD_STATE.store(BAUD_WAIT_DATA, Ordering::Relaxed);
                }
            }
        }
        BAUD_WAIT_DATA => {
            let n = BAUD_DATA_COUNT.load(Ordering::Relaxed);
            let v = BAUD_VALUE.load(Ordering::Relaxed) | ((data as u16) << (8 * n as u32));
            BAUD_VALUE.store(v, Ordering::Relaxed);
            BAUD_DATA_COUNT.store(n + 1, Ordering::Relaxed);

            if n + 1 >= 2 {
                // Mindkét adatbájt megjött: most a host nyugtájára várunk (USB felől)
                BAUD_STATE.store(BAUD_WAIT_USB_ACK, Ordering::Relaxed);
            }
        }
        _ => {}
    }
}

/// Az USB felől érkezett és az UART felé továbbított bájt figyelése (a host nyugtája)
fn baud_on_usb_byte(data: u8) {
    if BAUD_STATE.load(Ordering::Relaxed) == BAUD_WAIT_USB_ACK && data == BAUD_ACK_BYTE {
        // A nyugta kiment az UART1 TX-en. A visszhangja lejárta után, a régi sebességen
        // váltunk, hogy az echo-szűrő a nyugta visszhangját még helyesen dobja el.
        let delay = ECHO_WINDOW_US.load(Ordering::Relaxed);
        BAUD_DUE_US.store(now_us().wrapping_add(delay), Ordering::Relaxed);
        BAUD_STATE.store(BAUD_APPLY, Ordering::Relaxed);
    }
}

/// Hány µs múlva esedékes a következő baudváltási művelet (0 = most). None, ha nincs ilyen.
fn baud_due_in_us() -> Option<u32> {
    if BAUD_STATE.load(Ordering::Relaxed) == BAUD_APPLY {
        let diff = BAUD_DUE_US.load(Ordering::Relaxed).wrapping_sub(now_us()) as i32;
        Some(if diff > 0 { diff as u32 } else { 0 })
    } else {
        None
    }
}

/// A váltás végrehajtása, majd a jelzők és a tárolt érték alaphelyzetbe
async fn apply_baud(uart: &mut Uart<'static, Async>) {
    let new_baud = BAUD_TARGET.load(Ordering::Relaxed);

    let _ = uart.flush_async().await;
    if new_baud != 0 && uart.apply_config(&uart_config(new_baud)).is_ok() {
        ECHO_WINDOW_US.store(echo_window_for(new_baud), Ordering::Relaxed);
        PROBE_WINDOW_US.store(probe_window_for(new_baud), Ordering::Relaxed);
    }

    baud_cancel();
    Timer::after(BAUD_SAFETY).await; // biztonsági idő: ennyi ideig nem megy adat TX-en
    mark_activity();
}

/// UART RX olvasása és kezelése (eldobás a probe-ablakban) a megadott időpontig
async fn drain_until(uart: &mut Uart<'static, Async>, until: Instant) {
    let mut rx_byte = [0u8; 1];

    while Instant::now() < until {
        let left = until.saturating_duration_since(Instant::now());
        match with_timeout(left, Read::read(uart, &mut rx_byte)).await {
            Ok(Ok(1)) => handle_uart_rx_byte(rx_byte[0]),
            _ => break,
        }
    }
}

/// Probe: küldés, válaszablak (RX eldobás), ack a 4. bájt után 1 echo-ablakkal
async fn send_probe(uart: &mut Uart<'static, Async>) {
    PROBE_RX_COUNT.store(0, Ordering::Relaxed);
    let window_us = PROBE_WINDOW_US.load(Ordering::Relaxed);

    for b in PROBE_PACKET {
        if !write_byte(uart, *b).await {
            break;
        }
    }

    LAST_PROBE_US.store(now_us(), Ordering::Relaxed);
    PROBE_STARTED.store(true, Ordering::Release);
    let deadline = Instant::now() + Duration::from_micros(window_us as u64);
    let mut rx_byte = [0u8; 1];

    // 1) Válasz fogadása: kilépés, amint megjött mind a PROBE_RESPONSE_LEN bájt
    while Instant::now() < deadline
        && PROBE_RX_COUNT.load(Ordering::Relaxed) < PROBE_RESPONSE_LEN
    {
        let left = deadline.saturating_duration_since(Instant::now());
        match with_timeout(left, Read::read(uart, &mut rx_byte)).await {
            Ok(Ok(1)) => handle_uart_rx_byte(rx_byte[0]),
            _ => break,
        }
    }

    let got_response = PROBE_RX_COUNT.load(Ordering::Relaxed) >= PROBE_RESPONSE_LEN;

    if got_response {
        // 2) A 4. bájt beérkezése + 1 echo-ablak: eddig tovább olvasunk és eldobunk
        let echo_us = ECHO_WINDOW_US.load(Ordering::Relaxed) as u64;
        let ack_time = Instant::now() + Duration::from_micros(echo_us);
        drain_until(uart, ack_time).await;

        // 3) Nyugta
        let _ = write_byte(uart, PROBE_ACK).await;

        // 4) A nyugta visszhangját is kivárjuk, és legalább az ablak végéig olvasunk
        let echo_end = Instant::now() + Duration::from_micros(echo_us);
        let until = if echo_end > deadline { echo_end } else { deadline };
        drain_until(uart, until).await;
    } else {
        // Nincs teljes válasz: az ablak végéig olvasunk
        drain_until(uart, deadline).await;
    }

    mark_activity();
}
// --- Taskok ---

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) -> ! {
    loop {
        match with_timeout(LED_MIN_ON_DURATION, LED_SIGNAL.wait()).await {
            Ok(()) => led.set_low(),
            Err(TimeoutError) => led.set_high(),
        }
    }
}

/// Egy task: teljes Uart (baud apply_config!), USB→UART, UART→UART_BUF, probe, baudváltás
#[embassy_executor::task]
async fn bridge_task(mut uart: Uart<'static, Async>) {
    let mut uart_byte = [0u8; 1];
    let mut frame_acc = [0u8; SET_BAUD_FRAME_LEN];
    let mut frame_len: usize = 0;

    loop {
        // USB_BUF -> UART1 TX (a probe és a váltás ideje alatt nem fut)
        while let Some((byte, _timestamp)) = USB_BUF.peek() {
            let ok = write_byte(&mut uart, byte).await;
            USB_BUF.pop();
            mark_activity();
            if !ok {
                break;
            }

            // Baudváltás: a host nyugtájának figyelése (0x4B)
            baud_on_usb_byte(byte);

            // Baud-keret csúszó ablak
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
                    baud_start(new_baud, kind);
                }
            }
        }

        // Esedékes váltás
        if baud_due_in_us() == Some(0) {
            apply_baud(&mut uart).await;
            continue;
        }

        // Várakozás: idle timeout, vagy az esedékes baudművelet ideje (amelyik előbb van)
        let elapsed = now_us().wrapping_sub(LAST_ACTIVITY_US.load(Ordering::Relaxed));
        let mut wait_us = IDLE_TIMEOUT_US.saturating_sub(elapsed);
        if let Some(due) = baud_due_in_us() {
            wait_us = wait_us.min(due);
        }

        match select(
            with_timeout(Duration::from_micros(wait_us as u64), USB_DATA.wait()),
            Read::read(&mut uart, &mut uart_byte),
        )
        .await
        {
            Either::First(Ok(())) => {}
            Either::First(Err(TimeoutError)) => {
                let elapsed = now_us().wrapping_sub(LAST_ACTIVITY_US.load(Ordering::Relaxed));
                if elapsed >= IDLE_TIMEOUT_US {
                    // Idle: a függő váltási kérelem és a tárolt érték törlése, majd probe
                    baud_cancel();
                    frame_len = 0;
                    send_probe(&mut uart).await;
                }
            }
            Either::Second(Ok(1)) => handle_uart_rx_byte(uart_byte[0]),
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
                mark_activity();
            } else {
                Timer::after(DELAY - elapsed).await;
            }
        } else {
            Timer::after(Duration::from_micros(10)).await;
        }
    }
}

/// USB RX folyamatosan, időbélyeggel az USB_BUF-ba. Ha a buffer tele van, vár
/// (az USB-n visszanyomás keletkezik, adat nem vész el).
#[embassy_executor::task]
async fn usb_rx_task(mut usb_rx: esp_hal::usb::usb_serial_jtag::UsbSerialJtagRx<'static, Async>) {
    let mut buf = [0u8; BUFFER_SIZE];

    loop {
        match Read::read(&mut usb_rx, &mut buf).await {
            Ok(n) if n > 0 => {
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

    let usb = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();
    let (usb_rx, usb_tx) = usb.split();

    let uart = Uart::new(peripherals.UART1, uart_config(UART_BAUD))
        .unwrap()
        .with_rx(InputSignal::from(peripherals.GPIO0).with_input_inverter(true))
        .with_tx(OutputSignal::from(peripherals.GPIO1).with_output_inverter(true))
        .into_async();

    // Nincs split – a teljes Uart a bridge_task-é (baud apply_config!)

    let led = usb_uart_bridge::new_status_led();
    mark_activity();

spawner.spawn(usb_rx_task(usb_rx).unwrap());
spawner.spawn(bridge_task(uart).unwrap());
spawner.spawn(delayed_usb_tx_task(usb_tx).unwrap());
spawner.spawn(led_task(led).unwrap());
}
