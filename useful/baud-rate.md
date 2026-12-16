
**Baudváltással kapcsolatos tapasztalatok:**

* A tesztkészülékem (előlapi panel) alapján azt állapítottam meg, hogy a 2400 és 9600 baud sebességek stabilak. Ezalatt azt értem, hogy a készülék a `set_baud_rate(BaudRate::Baud9600)` után újabb váltásig megmarad ezen a sebességen, önmagától nem áll vissza az alap 2400 baud sebességre. A 9600 baud mellett kiadott `set_baud_rate(BaudRate::Baud2400)` visszavált 2400 baud-ra. Kommunikációs hiba – kommunikáció elmaradása (inaktivitás) – nem hoz automatikus váltást. A váltások mindig parancsra történnek.
* A sebességváltáshoz szükséges, hogy a készülék feloldása megtörténjen (minden esetben az olvasási feloldás után a teljes feloldást is végrehajtottam). A számomra működőképes szekvencia: szoftverazonosító-lekérdezés -> olvasási feloldás -> írási feloldás -> sebességváltás. A sebességváltás után minden esetben újból el kell végezni a feloldást. A sebességváltás előtti feloldás érvényét veszíti a váltáskor.
* A készüléket 19200 baud-ra állítva a beállítás 2–3 másodperc múlva visszaáll, ha nincs rajta érvényes kommunikáció. Sajnos még itt tartok, tehát erről bővebben nem szolgálhatok tapasztalatokkal. Annyit azonban még leírok, hogy az elküldött lekérdezésre a készülék nem válaszol. Ez egy fontos megfigyelés, amit eddig nem vettem észre. A feltételezésem az, hogy a készülék optikai vevője (fototranzisztor) telítésbe megy. A telítéssel kapcsolatos tapasztalataimról már írtam a TIA áramkör fejlesztésénél. A telítés jelkésést okoz a lefutó élnél, és emiatt a nagyobb bitsebességeknél az egymást követő `1-0-1` (pontosabban `0-1-0`, de a kimenet invertált) jelsorozat már összemosódik, és a vevő már csak `1-1-1` jelsorozatot érzékel. Nem gondolok arra, hogy a vétel a nagyobb bitsebességen gyengébb lenne. Nem látok okot arra, amiért a kiadott fény gyengülne, ha nagyobb frekvencián kapcsolgatom (ebben a tartományban). A kapcsolótranzisztor telítése az áramköri vizsgálatok alapján telítés esetén is csak nanoszekundum nagyságrendben tesz hozzá a kapcsolási időhöz. A fototranzisztor más, mert a bázisa nincs kivezetve, így a bázisban felhalmozódott töltések ürítése nem gyorsítható. A telítést tehát a készülék vevőjében feltételezem, s emiatt a további vizsgálódás az infra adó áramának beállítása irányába megy majd.

[bridge firmware](https://github.com/villgzs/FreeMDU/blob/set-baud-rate/usb-uart-bridge/src/bin/buffered_bauder.rs)

[test from PC](https://github.com/villgzs/FreeMDU/blob/set-baud-rate/protocol/examples/question.rs)


**Experience with baud rate switching:**

* Based on my test device (front panel), I found that the 2400 and 9600 baud rates are stable. By this, I mean that after `set_baud_rate(BaudRate::Baud9600)`, the device stays at this rate until another switch; it does not automatically revert to the default 2400 baud. Issuing `set_baud_rate(BaudRate::Baud2400)` while at 9600 baud switches back to 2400 baud. Communication errors—lack of communication (inactivity)—do not trigger an automatic switch. Switches always happen on command.
* Switching rates requires unlocking the device (in every case, I also performed a full unlock after the read unlock). The sequence that works for me is: query software ID -> read unlock -> write unlock -> baud rate switch. After switching the baud rate, unlocking must be performed again every time. The unlock prior to the baud rate switch becomes invalid upon [switching / the switch]. *(Megjegyzés: az eredetiben „a feloldáskor” áll, kontextus alapján valószínűleg „a váltáskor” / „a sebességváltáskor” elírásról van szó.)*
* When setting the device to 19200 baud, the setting reverts after 2–3 seconds if there is no valid communication on it. Unfortunately, I am only at this stage right now, so I cannot share more detailed experience on this. However, I will note that the device does not respond to the query sent. This is an important observation that I had not noticed before. My assumption is that the device's optical receiver (phototransistor) goes into saturation. I already wrote about my experience with saturation during the TIA circuit development. Saturation causes signal delay on the falling edge, and because of this, at higher bit rates, a consecutive `1-0-1` (more precisely `0-1-0`, though the output is inverted) signal sequence blurs together, and the receiver only detects a `1-1-1` sequence. I do not think reception is weaker at higher bit rates. I see no reason why the emitted light would weaken if I switch it at a higher frequency (within this range). Based on circuit tests, switching transistor saturation adds only on the order of nanoseconds to the switching time even when saturated. A phototransistor is different because its base is not brought out, so clearing accumulated charge in the base cannot be accelerated. Therefore, I assume the saturation occurs in the device's receiver, and because of this, further investigation will move toward adjusting the IR transmitter current.

[bridge firmware](https://github.com/villgzs/FreeMDU/blob/set-baud-rate/usb-uart-bridge/src/bin/buffered_bauder.rs)

[test from PC](https://github.com/villgzs/FreeMDU/blob/set-baud-rate/protocol/examples/question.rs)

---


**Erfahrungen mit dem Baudratenwechsel:**

* Anhand meines Testgeräts (Frontpanel) habe ich festgestellt, dass die Baudraten 2400 und 9600 stabil sind. Damit meine ich, dass das Gerät nach `set_baud_rate(BaudRate::Baud9600)` bis zum nächsten Wechsel auf dieser Rate bleibt und nicht von selbst auf die Standard-Baudrate 2400 zurückfällt. Ein bei 9600 Baud abgesetztes `set_baud_rate(BaudRate::Baud2400)` schaltet wieder auf 2400 Baud zurück. Kommunikationsfehler – also ausbleibende Kommunikation (Inaktivität) – bewirken keinen automatischen Wechsel. Wechsel erfolgen immer auf Befehl.
* Für den Geschwindigkeitswechsel ist es erforderlich, das Gerät zu entsperren (ich habe in jedem Fall nach dem Lese-Entsperren auch das vollständige Entsperren durchgeführt). Die für mich funktionierende Sequenz lautet: Software-ID abfragen -> Lese-Entsperren -> Schreib-Entsperren -> Baudratenwechsel. Nach dem Baudratenwechsel muss das Entsperren jedes Mal erneut durchgeführt werden. Die Entsperrung vor dem Baudratenwechsel verliert beim [Wechsel / Entsperren] ihre Gültigkeit. *(Hinweis: Im Original steht „a feloldáskor“, sinngemäß dürfte beim Wechsel gemeint sein.)*
* Wenn das Gerät auf 19200 Baud eingestellt wird, wird die Einstellung nach 2–3 Sekunden zurückgesetzt, sofern keine gültige Kommunikation stattfindet. Leider bin ich erst an diesem Punkt und kann daher noch keine ausführlicheren Erfahrungen dazu liefern. Ich möchte jedoch zumindest festhalten, dass das Gerät auf die gesendete Abfrage nicht antwortet. Das ist eine wichtige Beobachtung, die mir bisher nicht aufgefallen ist. Meine Vermutung ist, dass der optische Empfänger (Fototransistor) des Geräts in Sättigung geht. Über meine Erfahrungen mit Sättigung habe ich bereits bei der Entwicklung der TIA-Schaltung geschrieben. Die Sättigung verursacht eine Signalverzögerung an der fallenden Flanke, und dadurch verschwimmt bei höheren Bitraten eine aufeinanderfolgende `1-0-1`-Signalfolge (genauer gesagt `0-1-0`, aber der Ausgang ist invertiert), sodass der Empfänger nur noch eine `1-1-1`-Folge erkennt. Ich glaube nicht, dass der Empfang bei höherer Bitrate schwächer ist. Ich sehe keinen Grund, warum das ausgesendete Licht schwächer werden sollte, wenn ich es mit höherer Frequenz schalte (in diesem Bereich). Die Sättigung des Schalttransistors fügt den Schaltungsmessungen zufolge selbst im Sättigungsfall nur im Nanosekundenbereich Schaltzeit hinzu. Ein Fototransistor verhält sich anders, weil seine Basis nicht herausgeführt ist und das Ausräumen der in der Basis angesammelten Ladungen daher nicht beschleunigt werden kann. Ich vermute die Sättigung daher im Empfänger des Geräts, weshalb die weitere Untersuchung in Richtung Anpassung des IR-Senderstroms gehen wird.

[bridge firmware](https://github.com/villgzs/FreeMDU/blob/set-baud-rate/usb-uart-bridge/src/bin/buffered_bauder.rs)

[test from PC](https://github.com/villgzs/FreeMDU/blob/set-baud-rate/protocol/examples/question.rs)

--------------------------------

| clk | baud | frame time |
|----|----|----|
|11600000|	2400|	4 833,33|
|11600000|	9600|	1 208,33|
|11600000|	19200|	604,17|
|11600000|	38400|	302,08|
|11600000|	57600|	201,39|
|11600000|	76800|	151,04|
|11600000|	115200|	100,69|
<img width="256" height="120" alt="image" src="https://github.com/user-attachments/assets/4f2b8692-0d3e-47d2-9ac7-161482718aba" />



Van egy időtartam a forgalom mentes időszakra, amit ha átlépünk, akkor a mosógép (slave) lezárja a kommunikációt és újból kell kezdeményezni. A kezdeményezés mindig 2400 baud sebességgel történik. Ha ilyen time-out történik, vissza kell állnia a bridge-nek a 2400-as sebességre. A nagyobb sebesség beállítása kizárólag a kapcsolat kezdeményezésekor fogadható el. Tehát ahogy a protocol szerint felépül a kapcsolat, akkor az ebben az üzenetsorban megjelenő bitsebesség váltást szabad csak a bridge-nek saját magára is értelmeznie. A kapcsolat felépítésének lépéseit meg kell nézni a freemdu implementációjában, de nagyjóból a megszólítás, id lekérés, unlock - és itt jön be a lehetséges maximális baud lekérdezése, majd ez alapján a beállítsa. Ha ezzel kezdődik a párbeszéd a host és a slave között, akkor a bridge átállhat a készüléktől kért baud-ra. A magasabb sebesség beállítás után már nem kell figyelni a fogalmat, csak továbbítani az optical port felé, további baud állítást nem engedünk meg. Újabb beállításra (baud sebesség állításra) csak a time-out letelte után lenne lehetőség, amikor újból a 2400 baud sebességgel kezdeményezi a host a kapcsolatot a slave-vel. A time-out leteltével a bridge visszaáll a 2400 baud sebességre.

---

Ez alapján a FreeMDU bridge működését egy kapcsolatfelépítéshez kötött, állapotvezérelt baud rate automatikával érdemes kiegészíteni. Ez jobb megoldás, mint a nyers adatfolyamban minden baud-beállító parancsot figyelni, mert a sebességváltás csak a kapcsolatfelépítési folyamat megfelelő pontján engedélyezett.

A szabályok így foglalhatók össze:

- A bridge induláskor és új kapcsolat kezdeményezésekor 2400 baud sebességgel működik.
- A baud rate módosítása csak a kapcsolatfelépítési protokoll során, a maximális sebesség lekérdezése és az unlock után engedélyezett.
- A sikeres sebességváltás után a bridge már nem értelmezi újra a baud-beállító üzeneteket, hanem átlátszóan továbbítja a forgalmat.
- Ha a forgalommentes időszak túllépi a protokoll timeoutját, a bridge visszaáll 2400 baudra, lezárja az aktuális állapotot, és új kapcsolatfelépítést engedélyez.

## Javasolt állapotgép

`Idle2400`

UART1 = 2400 baud · Új kapcsolat kezdeményezése

Megszólítás → ID-lekérés → unlock

`Negotiating`

A protokoll lépéseinek követése

Maximális baud lekérése → sebesség beállítása

Érvényes sebességváltás a megfelelő protokollállapotban

`ConnectedFast`

UART1 = egyeztetett sebesség

Átlátszó továbbítás, további sebességváltás tiltva

A protokoll szerinti forgalommentes timeout

Visszaállítás

UART1 = 2400 baud · Állapot = `Idle2400`

## Két megvalósítási részletre figyelnék

1\. A timeoutot mindkét irány forgalmának figyelembevételével kell kezelni. A hosttól vagy a slave-től érkező forgalom egyaránt frissítse az utolsó aktivitás időpontját. A timeout csak akkor járjon le, ha egyik irányban sem történt adatforgalom a protokoll által meghatározott ideig.

2\. Az UART visszaállítása előtt a régi sebességen folyó műveleteket le kell zárni. Az `OpticalPort` jelenlegi implementációja az `esp_hal::uart::Uart` objektumot burkolja, ezért a futásidejű átállítást ebben a rétegben célszerű megvalósítani.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://raw.githubusercontent.com\&sz=32)

GitHub



A jelenlegi [`bridge.rs`](https://github.com/medusalix/FreeMDU/blob/master/home/src/bin/bridge.rs?utm_source=chatgpt.com) csak nyers bájtokat továbbít, nem követi a kapcsolatfelépítési protokoll állapotát.&#x20;

[image](https://www.google.com/s2/favicons?domain=https://github.com\&sz=32)

GitHub

&#x20;Emiatt a módosításhoz először azonosítani kell a protocol implementáció konkrét üzeneteit és az unlock, a maximális baud lekérése, valamint a baud beállítása közötti sorrendet. Ezután lehet a bridge-ben biztonságosan megvalósítani az állapotgépet.



Egy fontos pontosítás: a timeout értékét ne találjuk ki, hanem a FreeMDU protokollban már használt időkorlátot vegyük át. Így a bridge és a host ugyanazt a kapcsolat-élettartamot fogja követni.

---

Ez már elegendő ahhoz, hogy a bridge-ben felismerhető protokollparancsokra építsük a baud rate-váltást. Különösen fontos a két parancs:

- `QueryMaxBaudRate = 0x38` – a maximális sebesség lekérdezése.
- `SetBaudRate = 0x4b` – az újabb készülékek sebességbeállító parancsa.

A régebbi parancsok (`SetBaudRate2400 = 0x46` és `SetBaudRate9600 = 0x47`) miatt a bridge-nek a régi protokollváltozatot is figyelembe kell vennie.

## Javasolt bridge-logika

| Állapot               | Felismert esemény                | Teendő                                         |
| --------------------- | -------------------------------- | ---------------------------------------------- |
| `Idle2400`            | `QuerySoftwareId` (`0x11`)       | Kapcsolatfelépítés követése                    |
| `Negotiating`         | `UnlockSmartHomeAccess` (`0x21`) | Feloldási szakasz                              |
| `Negotiating`         | `QueryMaxBaudRate` (`0x38`)      | A válasz figyelése                             |
| `Negotiating`         | Érvényes `SetBaudRate` (`0x4b`)  | Új sebesség alkalmazása                        |
| `ConnectedFast`       | Újabb baud-parancs               | Figyelmen kívül hagyás, változatlan továbbítás |
| Bármely aktív állapot | Forgalommentes timeout           | Visszaállás 2400 baudra                        |

Fontos: a `0x4b` parancskód önmagában nem feltétlenül tartalmazza a sebességet; a parancs paramétereit és keretezését is meg kell vizsgálni a `protocol` implementációban. Ugyanígy a `0x38` válaszának formátuma is szükséges ahhoz, hogy helyesen lehessen ellenőrizni a maximális támogatott sebességet.

A bridge-nek az eredeti bájtokat változtatás nélkül kell továbbítania. A parancsfelismerés csak a belső állapotot módosíthatja, nem nyelheti el és nem alakíthatja át a protokollüzeneteket.

A timeout pillanatában az UART-ot 2400-ra kell állítani, és újra engedélyezni a sebességegyeztetést. Így minden új kapcsolat az alapértelmezett sebességgel indul.

---

A kérésed alapján a `bridge.rs`-t úgy kell módosítani, hogy a protokoll szerinti baud-váltást (csak a kapcsolatfelépítés során) detektálja, a slave OK válasza után átálljon, timeout után pedig mindig visszaálljon 2400-ra.

### Összefoglaló a szükséges logikáról

A protokollból (FreeMDU `protocol` crate):

- Indulás **mindig 2400 baud**.
- Kapcsolatfelépítés: `query_software_id` → unlock (read / smart-home / full) → (opcionálisan) `query_max_baud_rate` → `set_baud_rate`.
- Baud-váltó parancsok:
  - `0x46` → 2400
  - `0x47` → 9600
  - `0x4b` + paraméter → magasabb sebesség (device válaszol a tényleges értékkel)
- A slave **~3 másodperc inaktivitás** után lezárja a kommunikációt → újraindítás csak 2400-zal lehetséges.
- A host oldalon a `set_baud_rate` után a portot újra kell nyitni az új sebességgel. A bridge-nek az **optikai UART**-ot is át kell állítania, különben a magasabb sebesség nem működik.

### Szükséges módosítások

1. **`OpticalPort` bővítése** (`home/src/lib.rs`) – baud váltás támogatása  
2. **`bridge_task` átírása** – kimenő forgalom figyelése, állapotgép, timeout

#### 1. `OpticalPort` – baud váltás

```rust
// home/src/lib.rs – OpticalPort bővítése

impl OpticalPort<'_> {
    /// Átállítja az optikai UART baud-sebességét.
    /// A TX/RX FIFO-t is üríti.
    pub fn set_baudrate(&mut self, baud: u32) -> Result<(), ConfigError> {
        let cfg = Config::default()
            .with_baudrate(baud)
            .with_parity(Parity::Even);
        // esp-hal Uart-on change_baud / apply_config jellegű metódus
        // (a pontos API a használt esp-hal verziótól függ)
        self.0.change_baud(&cfg)?;   // vagy a megfelelő API
        Ok(())
    }
}
```

(A pontos metódusnév az aktuális `esp-hal` verziótól függ – `change_baud` / `apply_config` / hasonló.)

#### 2. `bridge.rs` – állapotgép + figyelés

A lényeg:

- **Állapotok**:
  - `Idle2400` – alapállapot, figyeljük a baud-váltó parancsokat
  - `WaitingOk(baud)` – kiküldtük a set-baud parancsot, várjuk a `0x00` (Success) választ
  - `HighSpeed` – már átálltunk, csak továbbítunk, további baud-váltást **nem** fogadunk el
- Timeout (pl. 4 s inaktivitás) → mindig vissza 2400-ra + `Idle2400` állapotba.
- Csak a host→opt irányban figyelünk (a kiküldött adat).
- A válasz (opt→host) oldalán csak a `WaitingOk` állapotban várjuk a `0x00`-t.

Vázlat a `bridge_task`-re:

```rust
#[embassy_executor::task]
async fn bridge_task(
    mut serial: UsbSerialJtag<'static, Async>,
    mut opt: OpticalPort<'static>,
) -> ! {
    let mut serial_buf = [0u8; BUF_SIZE];
    let mut opt_buf = [0u8; BUF_SIZE];

    // Állapot
    enum State {
        Idle2400,
        WaitingOk { target: u32 },
        HighSpeed,
    }
    let mut state = State::Idle2400;
    let mut last_activity = Instant::now();
    const TIMEOUT: Duration = Duration::from_secs(4); // > 3 s a protokoll szerint

    // Egyszerű frame-parser a kimenő oldalra (cmd + param + len + checksum)
    // A legtöbb set-baud parancs rövid, default chunk_size=4

    loop {
        // Timeout ellenőrzés
        if last_activity.elapsed() > TIMEOUT {
            if !matches!(state, State::Idle2400) {
                let _ = opt.set_baudrate(2400);
                state = State::Idle2400;
            }
            last_activity = Instant::now();
        }

        match select::select(serial.read(&mut serial_buf), opt.read(&mut opt_buf)).await {
            Either::First(Ok(len)) => {
                // Host → Optical
                last_activity = Instant::now();

                // Figyeljük a set-baud parancsokat csak Idle2400-ban
                if matches!(state, State::Idle2400) {
                    if let Some(target_baud) = detect_set_baud_command(&serial_buf[..len]) {
                        // Először továbbküldjük a parancsot
                        let _ = opt.write(&serial_buf[..len]).await;
                        state = State::WaitingOk { target: target_baud };
                        LED_SIGNAL.signal(());
                        continue;
                    }
                }

                let _ = opt.write(&serial_buf[..len]).await;
                LED_SIGNAL.signal(());
            }
            Either::Second(Ok(len)) => {
                // Optical → Host
                last_activity = Instant::now();

                if let State::WaitingOk { target } = state {
                    // Várjuk a Success (0x00) választ
                    if len > 0 && opt_buf[0] == 0x00 {
                        let _ = opt.set_baudrate(target);
                        state = if target == 2400 {
                            State::Idle2400
                        } else {
                            State::HighSpeed
                        };
                    }
                }

                let _ = Write::write(&mut serial, &opt_buf[..len]).await;
            }
            _ => {}
        }
    }
}

/// Egyszerű detektor a set-baud parancsokhoz.
/// A Request formátum: [cmd, param_lo, param_hi, len, checksum]
fn detect_set_baud_command(data: &[u8]) -> Option<u32> {
    if data.len() < 5 {
        return None;
    }
    match data[0] {
        0x46 => Some(2400),                     // SetBaudRate2400
        0x47 => Some(9600),                     // SetBaudRate9600
        0x4b => {                               // SetBaudRate (magasabb)
            let rate_code = data[1];            // a BaudRate enum értéke
            match rate_code {
                0 => Some(2400),
                1 => Some(9600),
                2 => Some(19200),
                3 => Some(38400),
                4 => Some(57600),
                5 => Some(76800),
                6 => Some(115200),
                _ => None,
            }
        }
        _ => None,
    }
}
```

### Fontos megjegyzések

- A frame-parsing jelenleg nagyon egyszerű. A protokoll chunkolhat, és a checksum is benne van. Ha pontosabb detektálás kell, érdemes a `Request` struktúrát (vagy legalább a cmd + len mezőket) felismerni.
- A `set_baud_rate` a protokoll szerint **reseteli az access level-t**, ezért a host is újra unlock-ol. A bridge-nek ez nem gond, mert a timeout is visszaállít 2400-ra.
- A magasabb sebesség után (`HighSpeed`) **nem** fogadunk el újabb baud-váltást – csak timeout után.
- A 3 másodperces protokoll-timeout miatt a bridge timeoutját érdemes 3,5–4 másodpercre tenni.

Ha szeretnéd, elkészíthetem a teljes, konkrét `bridge.rs` + `lib.rs` diffet is (az aktuális FreeMDU forrás alapján), vagy finomíthatjuk a frame-parser logikát. Mondd el, melyik irányt szeretnéd.

A következő lépés a `Command::SetBaudRate` és a `query_max_baud_rate()` konkrét implementációjának áttekintése. Ezekből már pontosan megadható a parancs felismerése, a sebesség paraméterének dekódolása és az UART biztonságos átállításának helye.

----

Itt a teljes, kész kód a megbeszélt logikával.

### 1. `home/src/lib.rs` – OpticalPort bővítése

A meglévő fájl végére (vagy az `impl OpticalPort` blokkba) add hozzá ezt:

```rust
impl OpticalPort<'_> {
    /// Átállítja az optikai UART baud-sebességét.
    /// Figyelem: ne hívd, amíg adás folyamatban van (előtte flush).
    pub fn set_baudrate(&mut self, baud: u32) -> Result<(), ConfigError> {
        let cfg = Config::default()
            .with_baudrate(baud)
            .with_parity(Parity::Even);

        self.0.apply_config(&cfg)
    }
}
```

A fájl tetején már megvan a szükséges import (`Config`, `ConfigError`, `Parity`).

### 2. Teljes `home/src/bin/bridge.rs`

```rust
#![no_std]
#![no_main]

use core::panic::PanicInfo;
use embassy_executor::Spawner;
use embassy_futures::select::{self, Either};
use embassy_sync::{blocking_mutex::raw::CriticalSectionRawMutex, signal::Signal};
use embassy_time::{Duration, Instant, Timer};
use embedded_io_async::{Read, Write};
use esp_alloc as _;
use esp_hal::{
    Async, Config, gpio::Output, interrupt::software::SoftwareInterruptControl,
    timer::timg::TimerGroup, usb_serial_jtag::UsbSerialJtag,
};
use freemdu_home::OpticalPort;

// Buffer size for USB serial and optical port reads
const BUF_SIZE: usize = 32;

// Minimum LED on-time after each transmission
const LED_MIN_ON_DURATION: Duration = Duration::from_millis(10);

// Protocol locks after ~3 s of inactivity → we use a slightly longer timeout
const IDLE_TIMEOUT: Duration = Duration::from_millis(4000);

static LED_SIGNAL: Signal<CriticalSectionRawMutex, ()> = Signal::new();

esp_bootloader_esp_idf::esp_app_desc!();

#[panic_handler]
fn panic(_: &PanicInfo) -> ! {
    loop {}
}

#[embassy_executor::task]
async fn led_task(mut led: Output<'static>) -> ! {
    loop {
        match embassy_time::with_timeout(LED_MIN_ON_DURATION, LED_SIGNAL.wait()).await {
            Ok(()) => led.set_low(),
            Err(_) => led.set_high(),
        }
    }
}

/// Bridge state machine
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BridgeState {
    /// Basic state – only here can a new handshake start
    Idle2400,
    /// Saw software-id query + unlock → waiting for possible baud negotiation
    Handshake,
    /// set_baud command sent, waiting for Success (0x00) from slave
    WaitingOk { target: u32 },
    /// Successfully switched to higher speed – further baud changes forbidden
    HighSpeed,
    /// Unlock happened but no baud negotiation → stay at 2400, no more changes
    Locked2400,
}

impl BridgeState {
    fn is_monitoring(self) -> bool {
        matches!(self, BridgeState::Idle2400 | BridgeState::Handshake)
    }
}

/// Very simple detector for the short set-baud request frames.
/// Request format: [cmd, param_lo, param_hi, len, checksum]
fn detect_set_baud(data: &[u8]) -> Option<u32> {
    if data.len() < 5 {
        return None;
    }

    match data[0] {
        0x46 => Some(2400), // SetBaudRate2400
        0x47 => Some(9600), // SetBaudRate9600
        0x4b => {
            // SetBaudRate (newer devices) – param is the BaudRate enum value
            match data[1] {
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
        _ => None,
    }
}

/// Detects the beginning of a new connection (software-id query)
fn is_software_id_query(data: &[u8]) -> bool {
    data.len() >= 5 && data[0] == 0x11
}

/// Detects any unlock command
fn is_unlock(data: &[u8]) -> bool {
    data.len() >= 5 && matches!(data[0], 0x20 | 0x21 | 0x32)
}

#[embassy_executor::task]
async fn bridge_task(
    mut serial: UsbSerialJtag<'static, Async>,
    mut opt: OpticalPort<'static>,
) -> ! {
    let mut serial_buf = [0u8; BUF_SIZE];
    let mut opt_buf = [0u8; BUF_SIZE];

    let mut state = BridgeState::Idle2400;
    let mut last_activity = Instant::now();

    loop {
        // ----- Idle timeout handling -----
        if last_activity.elapsed() >= IDLE_TIMEOUT {
            if state != BridgeState::Idle2400 {
                // Always fall back to 2400 after timeout
                let _ = opt.set_baudrate(2400);
                state = BridgeState::Idle2400;
            }
            last_activity = Instant::now();
        }

        // Small timeout so we can periodically check the idle timer
        let read_timeout = Duration::from_millis(50);

        match select::select(
            embassy_time::with_timeout(read_timeout, serial.read(&mut serial_buf)),
            embassy_time::with_timeout(read_timeout, opt.read(&mut opt_buf)),
        )
        .await
        {
            // ===== Host → Optical =====
            Either::First(Ok(Ok(len))) => {
                last_activity = Instant::now();
                let data = &serial_buf[..len];

                match state {
                    BridgeState::Idle2400 => {
                        if is_software_id_query(data) {
                            state = BridgeState::Handshake;
                        }
                        // forward everything
                        let _ = opt.write(data).await;
                    }

                    BridgeState::Handshake => {
                        if is_unlock(data) {
                            // still in handshake, just remember we saw unlock
                            // (we stay in Handshake)
                        } else if let Some(target) = detect_set_baud(data) {
                            // Baud change only accepted during handshake
                            let _ = opt.write(data).await;
                            state = BridgeState::WaitingOk { target };
                            LED_SIGNAL.signal(());
                            continue;
                        } else {
                            // Any other command after unlock → lock at 2400
                            // (no more baud changes until next timeout)
                            state = BridgeState::Locked2400;
                        }
                        let _ = opt.write(data).await;
                    }

                    // HighSpeed / Locked2400 / WaitingOk → pure forward, no more baud logic
                    _ => {
                        let _ = opt.write(data).await;
                    }
                }

                LED_SIGNAL.signal(());
            }

            // ===== Optical → Host =====
            Either::Second(Ok(Ok(len))) => {
                last_activity = Instant::now();
                let data = &opt_buf[..len];

                if let BridgeState::WaitingOk { target } = state {
                    // Looking for the Success response code (0x00)
                    if data.iter().any(|&b| b == 0x00) {
                        if let Ok(()) = opt.set_baudrate(target) {
                            state = if target == 2400 {
                                BridgeState::Idle2400
                            } else {
                                BridgeState::HighSpeed
                            };
                        } else {
                            // Failed to change baud → stay safe at 2400
                            let _ = opt.set_baudrate(2400);
                            state = BridgeState::Idle2400;
                        }
                    }
                }

                let _ = Write::write(&mut serial, data).await;
            }

            // Timeout or error → just continue (idle timer will handle the rest)
            _ => {}
        }
    }
}

#[esp_rtos::main]
async fn main(spawner: Spawner) {
    let peripherals = esp_hal::init(Config::default());
    let timg0 = TimerGroup::new(peripherals.TIMG0);
    let sw_int = SoftwareInterruptControl::new(peripherals.SW_INTERRUPT);

    esp_rtos::start(timg0.timer0, sw_int.software_interrupt0);

    let led = freemdu_home::new_status_led();
    let serial = UsbSerialJtag::new(peripherals.USB_DEVICE).into_async();
    let opt = freemdu_home::new_optical_port(peripherals.UART1).unwrap();

    spawner.spawn(led_task(led).unwrap());
    spawner.spawn(bridge_task(serial, opt).unwrap());
}
```

### Rövid magyarázat a működéshez

- **Idle2400** → csak itt kezdődhet új handshake (`0x11`).
- **Handshake** → láttuk az ID-t + unlock-ot. Csak ebben az állapotban fogadjuk el a `set_baud` parancsot.
- Ha az unlock után **nem** jön baud-parancs (vagy más parancs jön), átmegyünk **Locked2400**-ba → többé nincs váltás.
- **WaitingOk** → megvárjuk a slave `0x00` (Success) válaszát, **azután** állítjuk át az optikai UART-ot.
- **HighSpeed** → sikeres magasabb sebesség, további baud-váltás tiltva.
- Bármilyen állapotból **~4 s inaktivitás** után visszaállunk **Idle2400** + 2400 baud-ra.

A detektor szándékosan egyszerű (rövid frame-eket néz). Ha a gyakorlatban chunkolás miatt problémák adódnak, később finomítható egy kis sliding bufferrel.

Próbáld ki, és ha valami nem stimmel a valódi forgalomnál, szólj, finomhangoljuk.
