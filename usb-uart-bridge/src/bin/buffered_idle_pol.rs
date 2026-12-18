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
// Általános beállítások
// ============================================================================

/// Diagnosztika be/ki. false esetén a teszt elemek a fordításkor kiesnek a kódból.
/// (Rust-ban nincs #define; ez a const bool a megfelelője.)
const DIAG_ENABLED: bool = false;

const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);
static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

// --- Indulási polaritásmérés (TX GPIO1 -> RX GPIO0 visszahurkolt jelút) ---
/// Mérések száma (felfutó és lefutó él felváltva, tehát fele-fele)
const POLARITY_MEASUREMENTS: u32 = 100;
/// Két mérés között eltelt idő
const POLARITY_PERIOD: Duration = Duration::from_millis(10);
/// Ennyi ideig várjuk az él megjelenését a bemeneten (µs)
const POLARITY_EDGE_TIMEOUT_US: u64 = 200;
/// Határértékek tizedmikroszekundumban: 8 µs és 10 µs
const POLARITY_ON_LIMIT_X10: u32 = 80;
const POLARITY_OFF_LIMIT_X10: u32 = 100;

/// Indulási jelzés: a polaritás kijelzése villogási aránnyal, amíg nem jön USB adat
static STARTUP_BLINK: AtomicBool = AtomicBool::new(false);
/// A LED világító szakaszának aránya az 1 s-os periódusból (%)
static STARTUP_DUTY_PCT: AtomicU8 = AtomicU8::new(50);
/// Jelzés: megérkezett az első USB adat, a LED innentől a forgalmat jelzi
static LED_STARTUP_DONE: Signal<CriticalSectionRawMutex, ()> = Signal::new();
const STARTUP_BLINK_PERIOD_MS: u64 = 1000;

/// Kezdő UART sebesség
const UART_BAUD: u32 = 2400;
/// UART_BUF -> USB TX késleltetés
const DELAY: Duration = Duration::from_micros(50);

const BUFFER_SIZE: usize = 64;
const USB_BUFFER_SIZE: usize = 128;

// ============================================================================
// Echo- és probe-ablakok baudonként
// ============================================================================

/// A probe-ablak egyelőre az echo-ablak PROBE_FACTOR-szorosa, később pontosítandó.
const PROBE_FACTOR: u32 = 12;

/// (baud, echo-ablak µs, probe-ablak µs)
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
    // Táblázatban nem szereplő sebességnél: egy bájt ideje + ráhagyás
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

/// Ennyi forgalommentes idő (µs) után lép a bridge IDLE állapotba
const IDLE_ENTER_US: u32 = 2_000_000;
/// IDLE állapotban ilyen ütemben (slot) fut a probe
const IDLE_PROBE_PERIOD: Duration = Duration::from_millis(200);

/// Kapcsolat-lekérdezés
const PROBE_PACKET: &[u8] = &[0x11, 0x00, 0x00, 0x02, 0x13];
/// A lekérdezésre várt válasz hossza
const PROBE_RESPONSE_LEN: u8 = 4;
/// A válasz nyugtája
const PROBE_ACK: u8 = 0x00;

/// Az ablakban eldobott (válasz) bájtok száma
static PROBE_RX_COUNT: AtomicU8 = AtomicU8::new(0);
/// A lekérdezés kiküldésének vége (a válaszablak kezdete)
static LAST_PROBE_US: AtomicU32 = AtomicU32::new(0);
/// Igaz a lekérdezés kiküldésétől a probe végéig
static PROBE_STARTED: AtomicBool = AtomicBool::new(false);
/// Igaz, ha a válasz első bájtja 0x00 volt (a készülék él és érti a sebességet)
static PROBE_OK: AtomicBool = AtomicBool::new(false);

/// Igaz, amíg a bridge IDLE állapotban van: az UART RX adatai ilyenkor sosem mennek az USB felé
static IDLE_MODE: AtomicBool = AtomicBool::new(false);

/// Ennyi egymást követő sikertelen probe után váltunk a lista következő baudjára
const PROBE_FAIL_LIMIT: u8 = 15;
/// Egymást követő sikertelen probe-ok száma (forgalom vagy sikeres probe nullázza)
static PROBE_FAILS: AtomicU8 = AtomicU8::new(0);
/// A probe által kért baudváltás (0 = nincs); a bridge_task hajtja végre
static AUTO_BAUD: AtomicU32 = AtomicU32::new(0);
/// Az UART jelenlegi sebessége
static CURRENT_BAUD: AtomicU32 = AtomicU32::new(UART_BAUD);

/// A probe hibái esetén ebben a sorrendben, körkörösen próbált sebességek
const BAUD_LIST: &[u32] = &[2400, 9600, 19200];

/// A lista következő eleme; ha a jelenlegi nincs a listában, a lista első eleme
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
// Diagnosztika (DIAG_ENABLED)
// ============================================================================

/// A probe eredménye az USB felé: nagybetű = sikeres, kisbetű = sikertelen;
/// a betű a baudot jelzi (a = 2400, b = 9600, c = 19200)
static DIAG: AtomicU8 = AtomicU8::new(0);
/// '!' = sikertelen apply_config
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
// Baudváltás (protokoll szerinti, host által kért)
// ============================================================================

const SET_BAUD_FRAME_LEN: usize = 5;
const BAUD_SAFETY: Duration = Duration::from_micros(1_000);
const BAUD_ACK_BYTE: u8 = 0x00;

// Parancsfajták
const KIND_SIMPLE: u8 = 0; // 0x46 / 0x47: a készülék egy nyugtája után váltunk
const KIND_EXT: u8 = 1; // 0x4B: készülék nyugta + 2 adatbájt, majd a host nyugtája

// Állapotok
const BAUD_NONE: u8 = 0;
const BAUD_WAIT_ACK1: u8 = 1; // parancs kiment, várjuk a készülék 0x00 nyugtáját (UART felől)
const BAUD_WAIT_DATA: u8 = 2; // (csak 0x4B) a készülék 2 adatbájtját gyűjtjük (UART felől)
const BAUD_WAIT_USB_ACK: u8 = 3; // (csak 0x4B) várjuk a host 0x00 nyugtáját (USB felől)
const BAUD_APPLY: u8 = 4; // a váltás esedékes

static BAUD_STATE: AtomicU8 = AtomicU8::new(BAUD_NONE);
static BAUD_KIND: AtomicU8 = AtomicU8::new(KIND_SIMPLE);
static BAUD_TARGET: AtomicU32 = AtomicU32::new(0);
/// A 0x4B válasz két adatbájtja (little-endian: az első bájt az alsó)
static BAUD_VALUE: AtomicU16 = AtomicU16::new(0);
static BAUD_DATA_COUNT: AtomicU8 = AtomicU8::new(0);
/// Az APPLY esedékességének időpontja (µs, alsó 32 bit)
static BAUD_DUE_US: AtomicU32 = AtomicU32::new(0);

// ============================================================================
// Aktivitás / echo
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

/// Valódi usb<>uart forgalom: az idle számláló és a sikertelen probe-ok száma is nullázódik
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
// Baudváltás: felismerés és állapotgép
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

/// Baudváltó kérés felismerése: (új baud, parancsfajta)
/// Keret: [cmd, param_lo, param_hi, len, checksum]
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
        // SetBaudRate: [4b, kód_lo, kód_hi, 01, összeg]
        0x4b if data[2] == 0 && data[3] == 0x01 => {
            baud_from_code(data[1]).map(|b| (b, KIND_EXT))
        }
        _ => None,
    }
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

/// A készüléktől (UART felől) érkezett, szűrt bájt feldolgozása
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
            // Más bájtot figyelmen kívül hagyunk, tovább várjuk a nyugtát
        }
        BAUD_WAIT_DATA => {
            let n = BAUD_DATA_COUNT.load(Ordering::Relaxed);
            let v = BAUD_VALUE.load(Ordering::Relaxed) | ((data as u16) << (8 * n as u32));
            BAUD_VALUE.store(v, Ordering::Relaxed);
            BAUD_DATA_COUNT.store(n + 1, Ordering::Relaxed);

            if n + 1 >= 2 {
                // Mindkét adatbájt megjött: a host nyugtájára várunk (USB felől)
                BAUD_STATE.store(BAUD_WAIT_USB_ACK, Ordering::Relaxed);
            }
        }
        _ => {}
    }
}

/// Az USB felől érkezett és az UART felé továbbított bájt figyelése (a host nyugtája)
fn baud_on_usb_byte(data: u8) {
    if BAUD_STATE.load(Ordering::Relaxed) == BAUD_WAIT_USB_ACK && data == BAUD_ACK_BYTE {
        // A nyugta kiment az UART1 TX-en. A visszhangja lejárta után, a régi
        // sebességen váltunk, hogy az echo-szűrő a visszhangot még helyesen dobja el.
        let delay = ECHO_WINDOW_US.load(Ordering::Relaxed);
        BAUD_DUE_US.store(now_us().wrapping_add(delay), Ordering::Relaxed);
        BAUD_STATE.store(BAUD_APPLY, Ordering::Relaxed);
    }
}

/// Hány µs múlva esedékes a váltás (0 = most). None, ha nincs függő váltás.
fn baud_due_in_us() -> Option<u32> {
    if BAUD_STATE.load(Ordering::Relaxed) == BAUD_APPLY {
        let diff = BAUD_DUE_US.load(Ordering::Relaxed).wrapping_sub(now_us()) as i32;
        Some(if diff > 0 { diff as u32 } else { 0 })
    } else {
        None
    }
}

/// Az UART átállítása az új sebességre, az echo- és probe-ablak igazítása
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

/// A protokoll szerinti (host által kért) váltás végrehajtása,
/// majd a jelzők és a tárolt érték alaphelyzetbe
async fn apply_baud(uart: &mut Uart<'static, Async>) {
    let new_baud = BAUD_TARGET.load(Ordering::Relaxed);

    if new_baud != 0 {
        let _ = set_uart_baud(uart, new_baud).await;
    }

    baud_cancel();
    Timer::after(BAUD_SAFETY).await; // biztonsági idő
    mark_traffic();
}

// ============================================================================
// Körbuffer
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

/// UART1 RX -> késleltetett USB TX
static UART_BUF: CircularBuffer<BUFFER_SIZE> = CircularBuffer::new();
/// USB RX -> UART1 TX. Csak hosti adatot tartalmaz, a vétel IDLE alatt is folyamatos.
static USB_BUF: CircularBuffer<USB_BUFFER_SIZE> = CircularBuffer::new();
/// Jelzés a bridge_task-nak: új adat érkezett az USB_BUF-ba
static USB_DATA: Signal<CriticalSectionRawMutex, ()> = Signal::new();

// ============================================================================
// UART írás / olvasás
// ============================================================================

/// UART1 TX egy bájt. Az UART-ra írás egyetlen helye: a bridge_task kiürítő ciklusa.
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

/// Bejövő UART bájt kezelése (echo / probe-ablak / idle eldobás / baudváltás / továbbítás)
fn handle_uart_rx_byte(data: u8) {
    let now = Instant::now();

    // Adás közben érkező bájt: biztosan visszhang
    if TX_ACTIVE.load(Ordering::Acquire) {
        return;
    }

    // Az utolsó TX utáni echo-ablakon belüli bájt: visszhang, eldobjuk
    let now32 = now.as_micros() as u32;
    let elapsed = now32.wrapping_sub(LAST_TX_US.load(Ordering::Relaxed));
    if elapsed <= ECHO_WINDOW_US.load(Ordering::Relaxed) {
        return;
    }

    // A lekérdezésre adott válasz: számoljuk, és eldobjuk
    if PROBE_STARTED.load(Ordering::Acquire) {
        let since_probe = now32.wrapping_sub(LAST_PROBE_US.load(Ordering::Relaxed));
        if since_probe <= PROBE_WINDOW_US.load(Ordering::Relaxed) {
            let count = PROBE_RX_COUNT.load(Ordering::Relaxed);
            // A válasz első bájtja dönti el, hogy a probe sikeres-e
            if count == 0 && data == PROBE_ACK {
                PROBE_OK.store(true, Ordering::Release);
            }
            PROBE_RX_COUNT.store(count.saturating_add(1), Ordering::Relaxed);
            return;
        }
    }

    // IDLE alatt az UART RX adata semmiképp sem megy az USB felé
    if IDLE_MODE.load(Ordering::Acquire) {
        return;
    }

    // Baudváltás figyelése; a bájt ettől még továbbmegy az USB felé
    baud_on_rx(data);
    mark_traffic();
    let _ = UART_BUF.push(data, now);
}

// ============================================================================
// Probe állapotgép
// ============================================================================

#[derive(Clone, Copy)]
enum Probe {
    Off,
    /// A lekérdezés bájtjai a probe_out-ban, kiküldésre várnak
    SendingQuery,
    /// A lekérdezés kiment; a válaszra várunk a deadline-ig
    WaitResponse { deadline: Instant },
    /// A válasz megjött; ack_time-kor kerül sorra a nyugta
    WaitAckTime { ack_time: Instant, deadline: Instant },
    /// A nyugta a probe_out-ban, kiküldésre vár
    SendingAck { deadline: Instant },
    /// A nyugta kiment; a visszhangot és az ablak végét kivárjuk
    Tail { until: Instant },
}

/// Egy probe vége. evaluate = true esetén az eredmény is kiértékelődik:
///  - 0x00 első válaszbájt: a hibaszámláló nullázódik
///  - nincs válasz, vagy más az első bájt: a számláló nő, és PROBE_FAIL_LIMIT elérésekor
///    a baudlista következő elemére váltás kérése (AUTO_BAUD)
/// Az IDLE állapotot ez nem szünteti meg.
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
// Taskok
// ============================================================================

/// A mért átlagokból (tizedmikroszekundum) a polaritás eldöntése. true = invertálni kell.
///  - on < 8 µs és off > 10 µs: invertált
///  - on > 8 µs és off < 10 µs: nem invertált
///  - egyéb eset: az első érték kisebb-e a másodiknál; egyenlőségnél az eddigi (invertált) működés
fn decide_inverted(on_x10: u32, off_x10: u32) -> bool {
    if on_x10 < POLARITY_ON_LIMIT_X10 && off_x10 > POLARITY_OFF_LIMIT_X10 {
        true
    } else if on_x10 > POLARITY_ON_LIMIT_X10 && off_x10 < POLARITY_OFF_LIMIT_X10 {
        false
    } else {
        on_x10 <= off_x10
    }
}

/// Indulási mérés: a GPIO1 (TX) kimenetet billentjük, és mérjük, mennyi idő alatt követi
/// a GPIO0 (RX) bemenet a felfutó (on) és a lefutó (off) élt. Visszatérés: true, ha a soros
/// jeleket invertálni kell.
///
/// A két pint csak a mérés idejére kölcsönözzük (unsafe steal, mint a LEDC-nél), a függvény
/// végén eldobjuk őket, így utána az UART veszi át a GPIO0/GPIO1 singletonokat.
async fn measure_polarity() -> bool {
    let mut pin1 = Output::new(unsafe { AnyPin::steal(1) }, Level::Low, OutputConfig::default());
    let pin0 = Input::new(
        unsafe { AnyPin::steal(0) },
        InputConfig::default().with_pull(Pull::None),
    );

    Timer::after(POLARITY_PERIOD).await; // a vonal megnyugszik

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

        // Az él megjelenésének várakozása (rövid, blokkoló mérés, mint a diagnosztikai programban)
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

    // Ha valamelyik élt egyszer sem láttuk, az eddigi (invertált) működést tartjuk meg
    if n_on == 0 || n_off == 0 {
        return true;
    }
    decide_inverted(sum_on * 10 / n_on, sum_off * 10 / n_off)
}

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) -> ! {
    // Indulási jelzés: a polaritás kijelzése 1 s-os periódusú villogással,
    // amíg az USB felől nem érkezik adat (a LED aktív alacsony: set_low = világít)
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
        LED_SIGNAL.reset(); // az indulás alatt felgyűlt jelzések törlése
    }

    // Normál működés: a LED a forgalmat jelzi
    loop {
        match with_timeout(LED_MIN_ON_DURATION, LED_SIGNAL.wait()).await {
            Ok(()) => led.set_low(),
            Err(TimeoutError) => led.set_high(),
        }
    }
}

/// USB RX folyamatosan, időbélyeggel az USB_BUF-ba (IDLE alatt is). Ha a buffer tele van,
/// vár: az USB-n visszanyomás keletkezik, adat nem vész el.
#[embassy_executor::task]
async fn usb_rx_task(mut usb_rx: esp_hal::usb::usb_serial_jtag::UsbSerialJtagRx<'static, Async>) {
    let mut buf = [0u8; BUFFER_SIZE];

    loop {
        match Read::read(&mut usb_rx, &mut buf).await {
            Ok(n) if n > 0 => {
                LED_STARTUP_DONE.signal(()); // az indulási villogás vége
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

/// Az egyetlen UART-író task: USB_BUF -> UART1 TX, UART1 RX -> UART_BUF,
/// IDLE állapot és probe, baudváltás.
///
/// Az UART-ra írás egyetlen helye a kiürítő ciklus `write_byte` hívása. A probe bájtjai
/// (lekérdezés, nyugta) a `probe_out` kis pufferből mennek ki, és elsőbbséget élveznek
/// a hosti adattal szemben, így az IDLE alatt az USB_BUF-ban gyűlő hosti adat sorrendje
/// nem keveredik a probe-éval.
#[embassy_executor::task]
async fn bridge_task(mut uart: Uart<'static, Async>) {
    let mut uart_byte = [0u8; 1];
    let mut frame_acc = [0u8; SET_BAUD_FRAME_LEN];
    let mut frame_len: usize = 0;

    let mut probe = Probe::Off;
    let mut probe_out = [0u8; 8];
    let mut probe_out_len: usize = 0;
    let mut probe_out_pos: usize = 0;

    // IDLE állapot
    let mut idle = false;
    let mut exit_pending = false; // USB adat érkezett: a slot végén kilépünk
    let mut slot_end = Instant::now(); // a jelenlegi 200 ms-os slot vége

    loop {
        // 0) A probe hibái miatt kért baudváltás: még az USB_BUF kiürítése előtt,
        //    hogy a várakozó hosti adat már az új sebességgel menjen ki
        let auto = AUTO_BAUD.load(Ordering::Relaxed);
        if auto != 0 {
            AUTO_BAUD.store(0, Ordering::Relaxed);
            let _ = set_uart_baud(&mut uart, auto).await;
            Timer::after(BAUD_SAFETY).await;
            mark_activity();
            continue;
        }

        // 1) UART1 TX: előbb a probe bájtjai, utána (csak normál állapotban) az USB_BUF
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
                break; // IDLE alatt a hosti adat az USB_BUF-ban vár
            };

            let ok = write_byte(&mut uart, byte).await;

            // --- a probe saját bájtja ---
            if from_probe {
                if !ok {
                    // Írási hiba: a probe megszakad, nem számít sikertelen lekérdezésnek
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
                            // A lekérdezés kiment: innen számít a válaszablak
                            let window_us = PROBE_WINDOW_US.load(Ordering::Relaxed);
                            LAST_PROBE_US.store(now_us(), Ordering::Relaxed);
                            PROBE_STARTED.store(true, Ordering::Release);
                            probe = Probe::WaitResponse {
                                deadline: Instant::now()
                                    + Duration::from_micros(window_us as u64),
                            };
                        }
                        Probe::SendingAck { deadline } => {
                            // A nyugta kiment: legalább 1 echo-ablaknyit, de az ablak végéig kivárunk
                            let echo_us = ECHO_WINDOW_US.load(Ordering::Relaxed) as u64;
                            let echo_end = Instant::now() + Duration::from_micros(echo_us);
                            probe = Probe::Tail {
                                until: if echo_end > deadline { echo_end } else { deadline },
                            };
                        }
                        _ => {}
                    }
                }
                continue; // a probe bájtja nem aktivitás, és nem része a baud-logikának
            }

            // --- hosti bájt ---
            USB_BUF.pop();
            mark_traffic();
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
                    baud_start(new_baud, kind); // a forgalom megy tovább a jelenlegi sebességen
                }
            }
        }

        // 2) Esedékes, host által kért baudváltás
        if baud_due_in_us() == Some(0) {
            apply_baud(&mut uart).await;
            continue;
        }

        // 3) Probe időzített lépései
        let now = Instant::now();
        let p = probe;
        match p {
            Probe::WaitResponse { deadline } if now >= deadline => {
                // Nem jött használható válasz (vagy nem 0x00 volt az első bájt): nincs nyugta
                probe = Probe::Off;
                probe_end(true);
                continue; // az esetleges automatikus baudváltás azonnal lefusson
            }
            Probe::WaitAckTime { ack_time, deadline } if now >= ack_time => {
                probe_out[0] = PROBE_ACK;
                probe_out_len = 1;
                probe_out_pos = 0;
                probe = Probe::SendingAck { deadline };
                continue; // a kiürítő ciklus azonnal kiküldi
            }
            Probe::Tail { until } if now >= until => {
                probe = Probe::Off;
                probe_end(true);
                continue;
            }
            _ => {}
        }

        // 3b) IDLE állapot: slotok, kilépés
        if idle {
            // USB adat érkezett: a futó probe befejezése után kilépünk
            if USB_BUF.peek().is_some() {
                exit_pending = true;
            }

            if matches!(probe, Probe::Off) && probe_out_len == 0 {
                if exit_pending {
                    // A probe lezárult: vissza a normál állapotba, az USB_BUF adatai mehetnek
                    idle = false;
                    exit_pending = false;
                    IDLE_MODE.store(false, Ordering::Release);
                    PROBE_STARTED.store(false, Ordering::Release);
                    mark_activity();
                    continue;
                }

                if now >= slot_end {
                    // Következő slot: új probe (a 200 ms-os ütem változatlan)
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
                    continue; // a kiürítő ciklus azonnal kiküldi
                }
            }
        }

        // 4) Várakozás: IDLE-be lépés / baudművelet / probe esemény / slot vége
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
                // 2 s forgalommentes idő, mindkét buffer üres: IDLE állapotba lépünk
                let elapsed = now_us().wrapping_sub(LAST_ACTIVITY_US.load(Ordering::Relaxed));
                if !idle
                    && elapsed >= IDLE_ENTER_US
                    && USB_BUF.peek().is_none()
                    && UART_BUF.peek().is_none()
                {
                    // A függő váltási kérelem, a tárolt érték és a keretablak törlése
                    baud_cancel();
                    frame_len = 0;

                    idle = true;
                    exit_pending = false;
                    IDLE_MODE.store(true, Ordering::Release);
                    slot_end = Instant::now(); // az első probe azonnal indul
                }
            }
            Either::Second(Ok(1)) => {
                handle_uart_rx_byte(uart_byte[0]);

                // Megjött-e a teljes, 0x00-val kezdődő válasz? A nyugta a 4. bájt +
                // 1 echo-ablak múlva kerül sorra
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

    // Indulási polaritásmérés (100 mérés, 10 ms-onként): invertált-e a soros jelút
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

    // Nincs split: a teljes Uart a bridge_task-é (apply_config a baudváltáshoz)

    let led = usb_uart_bridge::new_status_led();
    mark_activity();

    spawner.spawn(usb_rx_task(usb_rx).unwrap());
    spawner.spawn(bridge_task(uart).unwrap());
    spawner.spawn(delayed_usb_tx_task(usb_tx).unwrap());
    spawner.spawn(led_task(led).unwrap());
}
