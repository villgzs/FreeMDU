#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

use core::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use core::sync::atomic::AtomicU8;   // az import-sorhoz
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_executor::Spawner;
use embassy_time::{with_timeout, Duration, Instant, Timer, TimeoutError};
use embedded_io_async::{Read, Write};
use esp_hal::{
    timer::timg::TimerGroup,
    uart::{Config as UartConfig, Parity, Uart},
    gpio::{AnyPin, Output, DriveMode},
    gpio::interconnect::{InputSignal, OutputSignal},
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

const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);
static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

const BUFFER_SIZE: usize = 64;
const UART_BAUD: u32 = 2400;

/// Az echo-ablak (µs) az aktuális sebességhez igazítva; induláskor 2400 baudra
// static ECHO_WINDOW_US: AtomicU32 = AtomicU32::new(4700);
/// Az echo-ablak (µs) az aktuális sebességhez igazítva; induláskor a UART_BAUD-hoz
static ECHO_WINDOW_US: AtomicU32 = AtomicU32::new(echo_window_for(UART_BAUD));
/// Ráhagyás az echo-ablakban egy bájt ideje fölött (µs)
const ECHO_MARGIN_US: u32 = 120;

// const DELAY_US: u64 = 5;
const DELAY: Duration = Duration::from_micros(5);

// ÚJ: készenléti (standby) lekérdezés
/// Ennyi csend (µs) után megy ki a lekérdezés: nincs forgalom sem UART1 TX-en, sem JTAG TX-en.
const IDLE_TIMEOUT_US: u32 = 1_000_000;
/// A lekérdezés vége után ennyi ideig (µs) várjuk a választ (eldobjuk), és blokkoljuk a JTAG -> UART1 TX irányt.
const PROBE_WINDOW_US: u32 = 60_000;
/// TODO: ide a valódi lekérdező csomag kerül!
// const PROBE_PACKET: &[u8] = &[0x00];
/// Kapcsolat-lekérdezés: 11 00 00 02 13
const PROBE_PACKET: &[u8] = &[0x11, 0x00, 0x00, 0x02, 0x13];

/// A lekérdezésre várt válasz hossza (bájt)
const PROBE_RESPONSE_LEN: u8 = 4;
/// A válasz nyugtázása
const PROBE_ACK: u8 = 0x00;

/// Az ablakban eldobott (válasz) bájtok száma
static PROBE_RX_COUNT: AtomicU8 = AtomicU8::new(0);
/// Jelzés az uart_rx_task-tól: megjött a teljes válasz
static PROBE_RESPONSE: Signal<CriticalSectionRawMutex, ()> = Signal::new();

// --- Baudváltás kezelése ---
/// A baudváltó kérés hossza (bájt)
const SET_BAUD_FRAME_LEN: usize = 5;
/// A baudváltás nyugtája
// const BAUD_ACK_BYTE: u8 = 0x00;

/// Ez lefedi a készülék nyugtájának (0x00) megérkezését.
const WAIT_MULTIPLIER: u32 = 4;

/// Biztonsági várakozás a baudváltás után: ennyi ideig nem megy adat az UART1 TX felé
const BAUD_SAFETY: Duration = Duration::from_micros(1_000);
/// Ennyi ideig várunk a nyugtára; ha nem jön, nincs baudváltás (nehogy végleg blokkoljon)
// const BAUD_ACK_TIMEOUT: Duration = Duration::from_millis(100);

/// Igaz, ha a baudváltó kérés kiment, és a nyugtára várunk
// static BAUD_PENDING: AtomicBool = AtomicBool::new(false);
/// Jelzés az uart_rx_task-tól: megjött a nyugta
// static BAUD_ACK: Signal<CriticalSectionRawMutex, ()> = Signal::new();

struct TimedByte {
    data: u8,
    timestamp: Instant,
}

static LAST_TX_US: AtomicU32 = AtomicU32::new(0);
static TX_ACTIVE: AtomicBool = AtomicBool::new(false);

// ÚJ: utolsó "valódi" forgalom (UART1 TX vagy JTAG TX), a probe nem számít bele
static LAST_ACTIVITY_US: AtomicU32 = AtomicU32::new(0);
// ÚJ: a lekérdezés kiküldésének vége (az echo-ablakhoz hasonló időablak kezdete)
static LAST_PROBE_US: AtomicU32 = AtomicU32::new(0);
// ÚJ: volt-e már probe (hogy a 0 kezdőérték ne okozzon téves eldobást bootkor)
static PROBE_STARTED: AtomicBool = AtomicBool::new(false);

/// Diagnosztika (ideiglenes): 0 = nincs, b'D' = keret felismerve, b'A' = apply_config OK, b'E' = apply_config hiba
static DIAG: AtomicU8 = AtomicU8::new(0);

#[inline]
fn now_us() -> u32 {
    Instant::now().as_micros() as u32
}

// ÚJ
#[inline]
fn mark_activity() {
    LAST_ACTIVITY_US.store(now_us(), Ordering::Relaxed);
}

struct CircularBuffer {
    buf: [TimedByte; BUFFER_SIZE],
    head: AtomicUsize,
    tail: AtomicUsize,
}

impl CircularBuffer {
    const fn new() -> Self {
        const DUMMY: TimedByte = TimedByte { data: 0, timestamp: Instant::from_ticks(0) };
        Self {
            buf: [DUMMY; BUFFER_SIZE],
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
        }
    }

    fn push(&self, byte: u8, now: Instant) -> bool {
        let head = self.head.load(Ordering::Relaxed);
        let next = (head + 1) % BUFFER_SIZE;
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
        self.tail.store((tail + 1) % BUFFER_SIZE, Ordering::Release);
    }
}

static CIRC_BUF: CircularBuffer = CircularBuffer::new();

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) -> ! {
    loop {
        match with_timeout(LED_MIN_ON_DURATION, LED_SIGNAL.wait()).await {
            Ok(()) => led.set_low(),
            Err(TimeoutError) => led.set_high(),
        }
    }
}

/// Egy bájt ideje (µs): 11 bit (start + 8 adat + paritás + stop)
// fn echo_window_for(baud: u32) -> u32 {
//     11_000_000 / baud + ECHO_MARGIN_US
// }
/// Echo-ablak (µs) baudonként, táblázatosan: (baud, ablak)
const ECHO_WINDOWS: [(u32, u32); 7] = [
    (2400, 4700),
    (9600, 1200),
    (19200, 590),
    (38400, 310),
    (57600, 210),
    (76800, 170),
    (115_200, 120),
];

// fn echo_window_for(baud: u32) -> u32 {
//     for (b, window) in ECHO_WINDOWS {
//         if b == baud {
//             return window;
//         }
//     }
//     // Táblázatban nem szereplő sebességnél: egy bájt ideje + ráhagyás
//      11_000_000 / baud + ECHO_MARGIN_US
// }

const fn echo_window_for(baud: u32) -> u32 {
    let mut i = 0;
    while i < ECHO_WINDOWS.len() {
        if ECHO_WINDOWS[i].0 == baud {
            return ECHO_WINDOWS[i].1;
        }
        i += 1;
    }
    // Táblázatban nem szereplő sebességnél: egy bájt ideje + ráhagyás
    11_000_000 / baud + ECHO_MARGIN_US
}

/// Az UART1 beállítása adott sebességgel (a paritás változatlan)
fn uart_config(baud: u32) -> UartConfig {
    UartConfig::default()
        .with_baudrate(baud)
        .with_parity(Parity::Even)
}

/// Baudváltó kérés felismerése: [cmd, param_lo, param_hi, len, checksum]
fn detect_set_baud(data: &[u8]) -> Option<u32> {
    if data.len() < SET_BAUD_FRAME_LEN {
        return None;
    }

    // A checksum az első 4 bájt összege
    let sum = data[0]
        .wrapping_add(data[1])
        .wrapping_add(data[2])
        .wrapping_add(data[3]);
    if sum != data[4] {
        return None;
    }

    match data[0] {
        0x46 => Some(2400), // SetBaudRate2400
        0x47 => Some(9600), // SetBaudRate9600
        0x4b => match data[1] {
            0 => Some(2400),
            1 => Some(9600),
            2 => Some(19200),
            3 => Some(38400),
            4 => Some(57600),
            5 => Some(76800),
            6 => Some(115_200),
            _ => None,
        },
        _ => None,
    }
}

/// A baudváltás végrehajtása. EGYELŐRE ÜRES: csak a jelzőket állítja alaphelyzetbe.
// fn apply_baud_change(_new_baud: u32) {
//     // TODO: UART1 baudrate átállítása (és az időzítések igazítása)
//     BAUD_PENDING.store(false, Ordering::Release);
//     BAUD_ACK.reset();
// }

/// A baudváltás végrehajtása: UART1 átállítása, echo-ablak igazítása, jelzők alaphelyzetbe
// fn apply_baud_change(writer: &mut esp_hal::uart::UartTx<'static, Async>, new_baud: u32) {
//    if writer.apply_config(&uart_config(new_baud)).is_ok() {
//        ECHO_WINDOW_US.store(echo_window_for(new_baud), Ordering::Relaxed);
//    }
//}

fn apply_baud_change(writer: &mut esp_hal::uart::UartTx<'static, Async>, new_baud: u32) {
    if writer.apply_config(&uart_config(new_baud)).is_ok() {
        ECHO_WINDOW_US.store(echo_window_for(new_baud), Ordering::Relaxed);
        DIAG.store(b'A', Ordering::Relaxed);
    } else {
        DIAG.store(b'E', Ordering::Relaxed);
    }
}



// async fn baud_change_handshake(
//     writer: &mut esp_hal::uart::UartTx<'static, Async>,
//     new_baud: u32,
// ) {
//     let acked = with_timeout(BAUD_ACK_TIMEOUT, BAUD_ACK.wait()).await.is_ok();
// 
//     if acked {
//         apply_baud_change(writer, new_baud);
//         Timer::after(BAUD_SAFETY).await; // 1000 µs ráhagyás
//     } else {
//         BAUD_PENDING.store(false, Ordering::Release);
//         BAUD_ACK.reset();
//     }
// 
//     mark_activity();
// }

/// Várakozás WAIT_MULTIPLIER * echo-ablak ideig (a készülék nyugtája ez alatt megérkezik
/// és visszamegy az USB felé), majd baudváltás és biztonsági idő.
/// Amíg ez fut, a task nem olvas az USB-ről, így az USB-adat a hardveres FIFO-ban vár.
async fn baud_change_handshake(
    writer: &mut esp_hal::uart::UartTx<'static, Async>,
    new_baud: u32,
) {
    // A régi sebességhez tartozó echo-ablakkal számolunk (a váltás még nem történt meg)
    let wait_us = ECHO_WINDOW_US.load(Ordering::Relaxed) as u64 * WAIT_MULTIPLIER as u64;
    Timer::after(Duration::from_micros(wait_us)).await;

    apply_baud_change(writer, new_baud);
    Timer::after(BAUD_SAFETY).await; // 1000 µs ráhagyás

    mark_activity(); // az idle-számláló innen indul újra
}

/// Nyugta megvárása, baudváltás, biztonsági idő.
/// Amíg ez fut, a task nem olvas az USB-ről, így az USB-adat a hardveres FIFO-ban vár.
// async fn baud_change_handshake(new_baud: u32) {
//     let acked = with_timeout(BAUD_ACK_TIMEOUT, BAUD_ACK.wait()).await.is_ok();
// 
//     if acked {
//         apply_baud_change(new_baud);
//         Timer::after(BAUD_SAFETY).await; // 1000 µs ráhagyás
//     } else {
//         // Nem jött nyugta: nincs baudváltás, csak a jelzőket állítjuk vissza
//         BAUD_PENDING.store(false, Ordering::Release);
//         BAUD_ACK.reset();
//     }
// 
//     mark_activity(); // az idle-számláló innen indul újra
// }

// ÚJ: egy bájt kiküldése UART1 TX-en (echo-szűrő flagekkel)
async fn write_byte(writer: &mut esp_hal::uart::UartTx<'static, Async>, byte: u8) -> bool {
    TX_ACTIVE.store(true, Ordering::Release);
    let ok = Write::write_all(writer, core::slice::from_ref(&byte)).await.is_ok()
        && Write::flush(writer).await.is_ok();
    LAST_TX_US.store(now_us(), Ordering::Relaxed);
    TX_ACTIVE.store(false, Ordering::Release);
    ok
}

// ÚJ: lekérdezés + 60 ms válaszablak
// async fn send_probe(writer: &mut esp_hal::uart::UartTx<'static, Async>) {
//    for b in PROBE_PACKET {
//        if !write_byte(writer, *b).await {
//            break;
//        }
//    }
    // A válaszablak a lekérdezés kiküldésének végétől számít
//    LAST_PROBE_US.store(now_us(), Ordering::Relaxed);
//    PROBE_STARTED.store(true, Ordering::Release);

    // Amíg az ablak tart, ez a task nem továbbít USB -> UART1 TX irányba.
    // A bejövő USB-adat addig a USB Serial/JTAG hardveres FIFO-jában vár.
//    Timer::after(Duration::from_micros(PROBE_WINDOW_US as u64)).await;

    // Az ablak lejárt: a várakozó kérés mehet; az idle-számláló újraindul
//    mark_activity();
//}

async fn send_probe(writer: &mut esp_hal::uart::UartTx<'static, Async>) {
    PROBE_RX_COUNT.store(0, Ordering::Relaxed);
    PROBE_RESPONSE.reset();

    for b in PROBE_PACKET {
        if !write_byte(writer, *b).await {
            break;
        }
    }

    LAST_PROBE_US.store(now_us(), Ordering::Relaxed);
    PROBE_STARTED.store(true, Ordering::Release);
    let deadline = Instant::now() + Duration::from_micros(PROBE_WINDOW_US as u64);

    // Megvárjuk a teljes választ, de legfeljebb az ablak végéig
    let got_response = with_timeout(
        Duration::from_micros(PROBE_WINDOW_US as u64),
        PROBE_RESPONSE.wait(),
    )
    .await
    .is_ok();

    // Nyugtázás nullával (csak ha megjött mind a 4 bájt)
    if got_response {
        let _ = write_byte(writer, PROBE_ACK).await;
    }

    // Az ablak végéig továbbra sincs JTAG -> UART1 TX továbbítás
    Timer::at(deadline).await;

    // Az ablak lejárt: a várakozó kérés mehet; az idle-számláló újraindul
    mark_activity();
}
#[embassy_executor::task]
async fn usb_to_uart_task(
    mut reader: esp_hal::usb::usb_serial_jtag::UsbSerialJtagRx<'static, Async>,
    mut writer: esp_hal::uart::UartTx<'static, Async>,
) {
    let mut buf = [0u8; BUFFER_SIZE];

    loop {
        // ÚJ: hátralévő idő az idle-timeoutig
        let elapsed = now_us().wrapping_sub(LAST_ACTIVITY_US.load(Ordering::Relaxed));
        let remaining = IDLE_TIMEOUT_US.saturating_sub(elapsed);

        match with_timeout(
            Duration::from_micros(remaining as u64),
            Read::read(&mut reader, &mut buf),
        )
        .await
        {
            // Ok(Ok(n)) if n > 0 => {
            //     for byte in &buf[..n] {
             //         let ok = write_byte(&mut writer, *byte).await;
             //         mark_activity(); // ÚJ
             //         if !ok {
             //             break;
             //         }
             //     }
             // }

            Ok(Ok(n)) if n > 0 => {
                let set_baud = detect_set_baud(&buf[..n]);

                for (i, byte) in buf[..n].iter().enumerate() {
                    let ok = write_byte(&mut writer, *byte).await;
                    mark_activity();
                    if !ok {
                        break;
                    }

                    // A baudváltó kérés utolsó bájtja is kiment: nyugtára várunk,
                    // és a következő bájt csak a baudváltás után mehet
                    // if let Some(baud) = set_baud {
                    //     if i + 1 == SET_BAUD_FRAME_LEN {
                    //         BAUD_ACK.reset();
                    //         BAUD_PENDING.store(true, Ordering::Release);
                    //         baud_change_handshake(baud).await;
                    //     }
                    // }

                    if let Some(baud) = set_baud {
                        if i + 1 == SET_BAUD_FRAME_LEN {
                            baud_change_handshake(&mut writer, baud).await;
                        }
                    }

                    let set_baud = detect_set_baud(&buf[..n]);
                    if set_baud.is_some() {
                        DIAG.store(b'D', Ordering::Relaxed);
                    }
                }
            }


            Ok(_) => {}
            // ÚJ: letelt az idő; ha tényleg nem volt forgalom, jön a lekérdezés
            Err(TimeoutError) => {
                let elapsed = now_us().wrapping_sub(LAST_ACTIVITY_US.load(Ordering::Relaxed));
                if elapsed >= IDLE_TIMEOUT_US {
                    send_probe(&mut writer).await;
                }
            }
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

                if TX_ACTIVE.load(Ordering::Acquire) {
                    continue;
                }

                let now32 = now.as_micros() as u32;

                // let elapsed = now32.wrapping_sub(LAST_TX_US.load(Ordering::Relaxed));
                // if elapsed <= ECHO_WINDOW_US {
                //     continue;
                // }

                let elapsed = now32.wrapping_sub(LAST_TX_US.load(Ordering::Relaxed));
                if elapsed <= ECHO_WINDOW_US.load(Ordering::Relaxed) {
                    continue;
                }

                // ÚJ: a lekérdezésre adott válasz eldobása (60 ms)
                // if PROBE_STARTED.load(Ordering::Acquire) {
                //    let since_probe = now32.wrapping_sub(LAST_PROBE_US.load(Ordering::Relaxed));
                //    if since_probe <= PROBE_WINDOW_US {
                //        continue;
                //    }
                // }

                // A lekérdezésre adott válasz eldobása (60 ms)
                if PROBE_STARTED.load(Ordering::Acquire) {
                    let since_probe = now32.wrapping_sub(LAST_PROBE_US.load(Ordering::Relaxed));
                    if since_probe <= PROBE_WINDOW_US {
                        // Egyetlen író (ez a task), ezért load + store elég
                        let count = PROBE_RX_COUNT.load(Ordering::Relaxed).saturating_add(1);
                        PROBE_RX_COUNT.store(count, Ordering::Relaxed);
                        if count == PROBE_RESPONSE_LEN {
                            PROBE_RESPONSE.signal(());
                        }
                        continue; // eldobjuk
                    }
                }


                
                let _ = CIRC_BUF.push(byte[0], now);
            }
            _ => {}
        }
    }
}

#[embassy_executor::task]
async fn delayed_usb_tx_task(
    mut writer: esp_hal::usb::usb_serial_jtag::UsbSerialJtagTx<'static, Async>,
) {
    loop {
        if let Some((data, timestamp)) = CIRC_BUF.peek() {
            LED_SIGNAL.signal(());

            let elapsed = Instant::now().duration_since(timestamp);

            // if elapsed >= Duration::from_micros(DELAY_US) {
            if elapsed >= DELAY {
                let _ = Write::write_all(&mut writer, core::slice::from_ref(&data)).await;
                CIRC_BUF.pop();
                mark_activity(); // ÚJ: JTAG TX forgalom is aktivitás
            } else {
                // Timer::after(Duration::from_micros(DELAY_US) - elapsed).await;
                Timer::after(DELAY - elapsed).await;
            }
        } else {

            let d = DIAG.load(Ordering::Relaxed);
            if d != 0 {
                DIAG.store(0, Ordering::Relaxed);
                let _ = Write::write_all(&mut writer, core::slice::from_ref(&d)).await;
            }
            Timer::after(Duration::from_micros(10)).await;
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

    // let uart_config = UartConfig::default()
    //     .with_baudrate(UART_BAUD)
    //     .with_parity(Parity::Even);

    // let uart = Uart::new(peripherals.UART1, uart_config)
    let uart = Uart::new(peripherals.UART1, uart_config(UART_BAUD))
        .unwrap()
        .with_rx(InputSignal::from(peripherals.GPIO0).with_input_inverter(true))
        .with_tx(OutputSignal::from(peripherals.GPIO1).with_output_inverter(true))
        .into_async();

    let (uart_rx, uart_tx) = uart.split();

    let led = usb_uart_bridge::new_status_led();

    mark_activity(); // ÚJ: az idle-számláló indulása

    spawner.spawn(usb_to_uart_task(usb_rx, uart_tx).unwrap());
    spawner.spawn(uart_rx_task(uart_rx).unwrap());
    spawner.spawn(delayed_usb_tx_task(usb_tx).unwrap());
    spawner.spawn(led_task(led).unwrap());
}
