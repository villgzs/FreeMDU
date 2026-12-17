use freemdu::{BaudRate, Interface, serial::Port};
use serial2_tokio::{Parity, SerialPort, Settings};
use std::{
    error::Error,
//    fs::OpenOptions,
//    io::{Seek, SeekFrom, Write},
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
async fn commtest(
    intf: &mut Interface<Port>,
) -> Result<BaudRate, Box<dyn Error>> {

    tokio::time::sleep(Duration::from_millis(100)).await;

    println!("Trying to speed up...");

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
                println!("Software ID: {:?}", swid);
                id_ok = true;
                // break;
            }
            Ok(Err(err)) => {
                println!("FreeMDU hiba: {:?}", err);
            }
            Err(_) => {
                println!("timeout");
            }
        }

        tokio::time::sleep(Duration::from_millis(500)).await;
    }

    if !id_ok {
        return Err("No software ID received".into());
    }

    intf.unlock_read_access(0xbde7).await?;
    intf.unlock_full_access(0x902f).await?;

    println!("- Unlock -");

    let max = intf.query_max_baud_rate().await?;

    println!("Max baud rate: {:?}", max);

    Ok(max)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();
   
    let path = "/dev/ttyACM0";
    let port = freemdu::serial::open(path)?;
    let mut intf = Interface::new(port);
    
    let baud_rate = match std::env::args().nth(1).as_deref() {
        Some("--Baud2400") => BaudRate::Baud2400,
        Some("--Baud9600") => BaudRate::Baud9600,
        Some("--Baud19200") => BaudRate::Baud19200,
        _ => BaudRate::Baud2400,
    };
    
    let baud_value = baud_rate.as_baud();

    // 1) Próbáljunk felgyorsítani (újabb eszközökön)
    let max_rate = match commtest(&mut intf).await {
        Ok(rate) => {
            println!("- Possible maximum is {} baud", rate.as_baud());
            rate
        }
        Err(e) => {
            eprintln!("Comm test failed (old device?): {e}");
            BaudRate::Baud2400
        }
    };
    println!("- Software ID: {}", intf.query_software_id().await?);
    
    intf.unlock_read_access(0xbde7).await?;
    intf.unlock_full_access(0x902f).await?;    
    
    println!("- Max baud rate: {:?}", intf.query_max_baud_rate().await? );

    println!("- Connection Successful");  
    
    

    intf.set_baud_rate(baud_rate).await?;  

    println!("- Baudrate set to as parameter... {}", baud_value);  

    // 1) Próbáljunk felgyorsítani (újabb eszközökön)
    let max_rate = match commtest(&mut intf).await {
        Ok(rate) => {
            println!("- Possible maximum is {} baud", rate.as_baud());
            rate
        }
        Err(e) => {
            eprintln!("Comm test failed (old device?): {e}");
            BaudRate::Baud2400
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
    let max_rate = match commtest(&mut intf).await {
        Ok(rate) => {
            println!("- Possible maximum is {} baud", rate.as_baud());
            rate
        }
        Err(e) => {
            eprintln!("Comm test failed (old device?): {e}");
            BaudRate::Baud2400
        }
    };

    println!("- Software ID: {}", intf.query_software_id().await?);
    
    intf.unlock_read_access(0xbde7).await?;
    intf.unlock_full_access(0x902f).await?;    
    
    println!("- Max baud rate: {:?}", intf.query_max_baud_rate().await? );

    println!("- Connection Successful");  

    intf.set_baud_rate(BaudRate::Baud9600).await?;  

    println!("- Baudrate set to 2400 baud.");  


    Ok(())
}


