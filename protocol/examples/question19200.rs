use freemdu::{BaudRate, Interface, serial::Port};
use serial2_tokio::{Parity, SerialPort, Settings};
use std::{
    error::Error,
    fs::OpenOptions,
    io::{Seek, SeekFrom, Write},
};
//use tokio::time;
use tokio::time::{timeout, Duration};

/// Serial port nyitás tetszőleges baud-dal (a stock open() mindig 2400).
fn open_at(path: &str, baud: u32) -> Result<Port, Box<dyn Error>> {
    let port = SerialPort::open(path, |mut settings: Settings| {
        settings.set_raw();
        settings.set_baud_rate(baud)?;
        settings.set_parity(Parity::Even);
        Ok(settings)
    })?;
    port.discard_buffers()?;
    Ok(embedded_io_adapters::tokio_1::FromTokio::new(port))
}

/// Próbál magasabb sebességre váltani (Smart Home unlock-kal, kulcs nélkül).
/// Siker esetén új Interface-t ad vissza az új baud-on.
async fn commtest(path: &str) -> Result<(Interface<Port>, BaudRate), Box<dyn Error>> {
    let port = freemdu::serial::open(path)?;
    let mut intf = Interface::new(port);

    use tokio::time::{timeout, Duration};
    
//    let mut do_speed_change: bool = false;
//    let mut enable_baudchange: bool = true;

    tokio::time::sleep(std::time::Duration::from_millis(100)).await;            

    println!("Trying to speed up...");

    // Igaz, ha legalább egyszer sikerült kiolvasni és kiírni az ID-t
    let mut id_ok = false;

    for i in 0..5 {
        println!("~~~ QUERY {} ~~~", i + 1);

        match timeout(
            Duration::from_millis(100),
            intf.query_software_id(),
        )
        .await
        {
            Ok(Ok(swid)) => {
                println!("ID from timed query): {:?}", swid);
                println!("0-Software ID: {}", intf.query_software_id().await?);
                // tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                id_ok = true;
            }
            Ok(Err(err)) => {
                println!("FreeMDU hiba: {:?}", err);
            }
            Err(_) => {
                println!("timeout");
            }
        }
        tokio::time::sleep(std::time::Duration::from_millis(1000)).await;            
    }

    if !id_ok {
        return Err("No software ID received in 3 attempts (all timed out or failed)".into());
    }

    intf.unlock_read_access(0xbde7).await?;
    intf.unlock_full_access(0x902f).await?;
    println!("- Unlock -");

    let max = intf.query_max_baud_rate().await?;
    println!("Max baud rate: {:?}", max);
    
    Ok((intf, max))
}


#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();
   
    let path = "/dev/ttyACM0";

    // 1) Próbáljunk felgyorsítani (újabb eszközökön)
    let mut intf = match commtest(path).await {
        Ok((intf, rate)) => {
            println!("- Possible maximum is {} baud", rate.as_baud());
            intf
        }
        Err(e) => {
            eprintln!("Comm test failed (old device?): {e}");
            let port = freemdu::serial::open(path)?;
            let mut intf = Interface::new(port);

            // Régi eszköz: visszaállás 2400 baudra (legfeljebb 100 ms-ig, mert nyugta nem biztos, hogy érkezik)
            println!("- Falling back to 2400 baud...");
            match tokio::time::timeout(
                std::time::Duration::from_millis(100),
                intf.set_baud_rate(BaudRate::Baud9600),
            )
            .await
            {
                Ok(Ok(())) => println!("- 9600 baud set"),
                Ok(Err(err)) => eprintln!("Set 9600 baud failed: {err:?}"),
                Err(_) => println!("- No ack within 100 ms, continuing at 9600 baud"),
            }

            // Várunk, hogy a híd befejezze a baudváltást (nyugta + 1 ms biztonsági idő)
            tokio::time::sleep(std::time::Duration::from_millis(500)).await;

            intf
        }
    };
    println!("- Software ID: {}", intf.query_software_id().await?);
    
    intf.unlock_read_access(0xbde7).await?;
    intf.unlock_full_access(0x902f).await?;    
    
    println!("- Max baud rate: {:?}", intf.query_max_baud_rate().await? );

    println!("- Connection Successful");  

    intf.set_baud_rate(BaudRate::Baud19200).await?;  

    println!("- Baudrate set to 19200 baud.");  

    // 1) Próbáljunk felgyorsítani (újabb eszközökön)
    let mut intf = match commtest(path).await {
        Ok((intf, rate)) => {
            println!("- Possible maximum is {} baud", rate.as_baud());
            intf
        }
        Err(e) => {
            eprintln!("Comm test failed (old device?): {e}");
            let port = freemdu::serial::open(path)?;
            let mut intf = Interface::new(port);

            // Régi eszköz: visszaállás 2400 baudra (legfeljebb 100 ms-ig, mert nyugta nem biztos, hogy érkezik)
            println!("- Falling back to 2400 baud...");
            match tokio::time::timeout(
                std::time::Duration::from_millis(100),
                intf.set_baud_rate(BaudRate::Baud2400),
            )
            .await
            {
                Ok(Ok(())) => println!("- 2400 baud set"),
                Ok(Err(err)) => eprintln!("Set 2400 baud failed: {err:?}"),
                Err(_) => println!("- No ack within 100 ms, continuing at 2400 baud"),
            }

            // Várunk, hogy a híd befejezze a baudváltást (nyugta + 1 ms biztonsági idő)
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;

            intf
        }
    };


    println!("- Software ID: {}", intf.query_software_id().await?);
    
    intf.unlock_read_access(0xbde7).await?;
    intf.unlock_full_access(0x902f).await?;    
    
    println!("- Max baud rate: {:?}", intf.query_max_baud_rate().await? );

    println!("- Connection Successful");  

    intf.set_baud_rate(BaudRate::Baud2400).await?;  

    println!("- Baudrate set to 2400 baud.");  

    // 1) Próbáljunk felgyorsítani (újabb eszközökön)
    let mut intf = match commtest(path).await {
        Ok((intf, rate)) => {
            println!("- Possible maximum is {} baud", rate.as_baud());
            intf
        }
        Err(e) => {
            eprintln!("Comm test failed (old device?): {e}");
            let port = freemdu::serial::open(path)?;
            Interface::new(port)
        }
    };

    println!("- Software ID: {}", intf.query_software_id().await?);
    
    intf.unlock_read_access(0xbde7).await?;
    intf.unlock_full_access(0x902f).await?;    
    
    println!("- Max baud rate: {:?}", intf.query_max_baud_rate().await? );

    println!("- Connection Successful");  

    intf.set_baud_rate(BaudRate::Baud2400).await?;  

    println!("- Baudrate set to 2400 baud.");  


    Ok(())
}


