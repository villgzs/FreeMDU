Mérési eredmények a Local_echo változattal illetve a T tested időtartam beállítás a timedrop változatoknál:
|Speed(baud)|Tmax(us)|Tnorm(us)|Testimated|T tested|
|----|----|-----|----|----|
|2400|4596|4403 |4583 |4700 - OK  |
|9600|1310|1120 |1146 |1400 - OK  |
|19200|763|575  |573  |800 -   |
|38400|490|300  |287  |  |
|57600|426|209  |191  |  |
|115200|421|117 |96   |  |

A becsült időt jól közelíti a mérés.



Az alábbi kód a meglévő `reactiontime.rs` mintájára készült, de GPIO-szintű jelváltás helyett **UART1**-en küld/fogad egy bájtot (TX = GPIO1, RX = GPIO0).

### Működés
- Másodpercenként kiküld egy bájtot az UART1 TX-en.
- A küldés pillanatában elindul az időmérés (`Instant::now()`).
- Vár a bájt megérkezésére az UART1 RX-en.
- Amikor kiolvassa, leállítja az időzítőt és kiírja a kettő közötti időt µs-ban az USB Serial/JTAG-ra.
- Ha timeout van (pl. 5 ms), azt is jelzi.

A kód a projekt meglévő stílusát és függőségeit követi (ESP32-C3, embassy, esp-hal).

```rust
#![no_std]
#![no_main]

esp_bootloader_esp_idf::esp_app_desc!();

use core::fmt::Write as FmtWrite;
use embassy_executor::Spawner;
use embassy_time::{Duration, Instant, Timer};
use embedded_io_async::{Read, Write};
use esp_hal::{
    gpio::interconnect::{InputSignal, OutputSignal},
    timer::timg::TimerGroup,
    uart::{Config as UartConfig, Parity, Uart},
    usb::usb_serial_jtag::{UsbSerialJtag, UsbSerialJtagTx},
    Async,
};
use esp_backtrace as _;
use heapless::String;

/// Baudrate – a Miele interfészhez igazítva (szükség szerint módosítható)
const UART_BAUD: u32 = 2400;

/// Maximális várakozási idő a válaszra (µs)
const TIMEOUT_US: u64 = 5000;

#[embassy_executor::task]
async fn measure_task(
    mut uart_tx: esp_hal::uart::UartTx<'static, Async>,
    mut uart_rx: esp_hal::uart::UartRx<'static, Async>,
    mut usb_tx: UsbSerialJtagTx<'static, Async>,
) -> ! {
    let mut rx_byte = [0u8; 1];
    // A kiküldött "csomag" – tetszőleges nem nulla bájt
    let tx_byte = [0x55u8];

    loop {
        // 1. Küldés + időzítő indítása
        let start = Instant::now();

        // Bájt kiküldése
        let _ = uart_tx.write_all(&tx_byte).await;
        let _ = uart_tx.flush().await;

        // 2. Várakozás a beérkező bájtra timeout-tal
        let mut received = false;
        let mut delta_us: u64 = TIMEOUT_US;

        let deadline = start + Duration::from_micros(TIMEOUT_US);

        while Instant::now() < deadline {
            // Nem blokkoló jellegű olvasási kísérlet (rövid timeout-tal)
            match embassy_time::with_timeout(
                Duration::from_micros(50),
                uart_rx.read(&mut rx_byte),
            )
            .await
            {
                Ok(Ok(1)) => {
                    // Bájt megérkezett → idő mérése
                    delta_us = Instant::now()
                        .duration_since(start)
                        .as_micros();
                    received = true;
                    break;
                }
                _ => {
                    // még nincs adat, folytatjuk a várakozást
                }
            }
        }

        // 3. Eredmény kiírása az USB Serial/JTAG-ra
        let mut s: String<48> = String::new();
        if received {
            let _ = write!(s, "uart_delta(us): {}\r\n", delta_us);
        } else {
            let _ = write!(s, "uart_delta(us): TIMEOUT\r\n");
        }

        let _ = usb_tx.write_all(s.as_bytes()).await;
        let _ = usb_tx.flush().await;

        // Másodpercenkénti ismétlés
        Timer::after(Duration::from_secs(1)).await;
    }
}

#[esp_rtos::main]
async fn main(spawner: Spawner) {
    let peripherals = esp_hal::init(esp_hal::Config::default());

    let timg0 = TimerGroup::new(peripherals.TIMG0);
    esp_rtos::start(timg0.timer0, peripherals.FROM_CPU_INTR0);

    // USB Serial/JTAG
    let usb = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();
    let (_usb_rx, usb_tx) = usb.split();

    // UART1 konfiguráció – TX=GPIO1, RX=GPIO0
    // (az inverterek a meglévő bridge kódokhoz igazodnak; ha nem kell, vedd ki)
    let uart_config = UartConfig::default()
        .with_baudrate(UART_BAUD)
        .with_parity(Parity::Even);

    let uart = Uart::new(peripherals.UART1, uart_config)
        .unwrap()
        .with_rx(InputSignal::from(peripherals.GPIO0).with_input_inverter(true))
        .with_tx(OutputSignal::from(peripherals.GPIO1).with_output_inverter(true))
        .into_async();

    let (uart_rx, uart_tx) = uart.split();

    spawner
        .spawn(measure_task(uart_tx, uart_rx, usb_tx))
        .unwrap();
}
```

### Használat
A meglévő `Cargo.toml`-ban már van a `reactiontime` bináris. Ha új fájlként szeretnéd, pl. `src/bin/uart_reactiontime.rs`, akkor add hozzá a `Cargo.toml`-hoz:

```toml
[[bin]]
name = "uart_reactiontime"
path = "./src/bin/uart_reactiontime.rs"
```

Futtatás:

```bash
cargo run --release --bin uart_reactiontime -- --monitor
```

### Megjegyzések / finomhangolás
- **Baudrate / parity**: jelenleg 2400 + Even (Miele stílus). Ha tiszta loopback-tesztet csinálsz, nyugodtan állítsd 115200-ra és `Parity::None`-ra.
- **Inverterek**: a meglévő bridge kódokban benne vannak (optikai adapter miatt). Ha közvetlen drótozással (TX↔RX) tesztelsz, vedd ki a `.with_input_inverter(true)` / `.with_output_inverter(true)` hívásokat.
- **Csomagméret**: most egyetlen bájtot küld. Ha hosszabb csomagot szeretnél, cseréld a `tx_byte`-ot pl. `[0x55, 0xAA, 0x01, 0x02]`-re, és a fogadó oldalon addig olvass, amíg a várt hossz meg nem érkezik.
- **Pontosság**: a `with_timeout` + rövid poll miatt a mérés néhány tíz µs-os felbontású. Ha még pontosabb kell, a GPIO-s mintához hasonló tight-loop-ot is lehet csinálni, de UART-nál a hardveres FIFO és a baudrate is korlátozza a minimális mérhető időt.

Ha szeretnéd, hogy hosszabb csomagot mérjen, vagy hogy a küldött és fogadott adatot is kiírja, szólj, és módosítom.
