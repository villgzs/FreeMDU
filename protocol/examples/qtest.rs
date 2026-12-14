use freemdu::{BaudRate, Interface, serial::Port};
use std::error::Error;
use tokio::time::{sleep, timeout, Duration};

const PATH: &str = "/dev/ttyACM0";

/// Ennyit várunk egy szoftver-ID lekérdezés válaszára
const QUERY_TIMEOUT: Duration = Duration::from_millis(100);
/// Lekérdezések száma egy körben
const QUERY_ATTEMPTS: u32 = 5;
/// Szünet két lekérdezés között
const QUERY_PAUSE: Duration = Duration::from_millis(1000);
/// A baudváltó parancs legfeljebb ennyit fut (nyugta nem biztos, hogy érkezik)
const BAUD_CMD_TIMEOUT: Duration = Duration::from_millis(100);
/// Várakozás a baudváltás után (a híd 4x echo-ablak + 1 ms biztonsági időt vár)
const BAUD_SETTLE: Duration = Duration::from_millis(200);

/// Háromszor lekérdezi a szoftver ID-t, kiírja az eredményeket.
/// Igaz, ha legalább egy lekérdezés sikerült.
async fn query_id_rounds(intf: &mut Interface<Port>) -> bool {
    let mut any_ok = false;

    for i in 0..QUERY_ATTEMPTS {
        println!("~~~ QUERY {} ~~~", i + 1);

        match timeout(QUERY_TIMEOUT, intf.query_software_id()).await {
            Ok(Ok(swid)) => {
                println!("Software ID: {}", swid);
                any_ok = true;
            }
            Ok(Err(err)) => println!("FreeMDU error: {:?}", err),
            Err(_) => println!("timeout"),
        }

        if i + 1 < QUERY_ATTEMPTS {
            sleep(QUERY_PAUSE).await;
        }
    }

    any_ok
}

/// Baudváltó parancs kiküldése, legfeljebb BAUD_CMD_TIMEOUT ideig
async fn change_baud(intf: &mut Interface<Port>, rate: BaudRate, name: &str) {
    println!("- Setting {} baud...", name);

    match timeout(BAUD_CMD_TIMEOUT, intf.set_baud_rate(rate)).await {
        Ok(Ok(_)) => println!("- {} baud command acknowledged", name),
        Ok(Err(err)) => eprintln!("- Set {} baud failed: {:?}", name, err),
        Err(_) => println!("- No ack within 100 ms, continuing"),
    }

    // Várunk, hogy a híd befejezze az átállást
    sleep(BAUD_SETTLE).await;
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let port = freemdu::serial::open(PATH)?;
    let mut intf = Interface::new(port);

    sleep(Duration::from_millis(100)).await;

    // Induláskor nincs baudváltás: először csak az ID lekérdezése
    println!("=== Initial query (no baud change) ===");
    if query_id_rounds(&mut intf).await {
        println!("Result: OK (initial baud)");
        return Ok(());
    }

    // 1. baudváltás: 2400
    println!("=== Initial query failed, trying 2400 baud ===");
    change_baud(&mut intf, BaudRate::Baud2400, "2400").await;
    if query_id_rounds(&mut intf).await {
        println!("Result: OK (2400 baud)");
        return Ok(());
    }

    // 2. baudváltás: 19200
    println!("=== 2400 failed, trying 9600 baud ===");
    change_baud(&mut intf, BaudRate::Baud19200, "19200").await;
    if query_id_rounds(&mut intf).await {
        println!("Result: OK (19200 baud)");
        return Ok(());
    }

    Err("No software ID received at any baud rate".into())
}
