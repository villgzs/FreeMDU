use std::{
    error::Error,
    fs::OpenOptions,
    io::{Seek, SeekFrom, Write},
    time::Duration,
};

const BASE_ADDR: u16 = 0x0000;
const FINISH_ADDR: u16 = 0x7FFF;

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let port = freemdu::serial::open("/dev/ttyACM0")?;
    println!("Connecting to device");
    let mut intf = freemdu::Interface::new(port);

    println!("Software ID: {}", intf.query_software_id().await?);

    intf.unlock_read_access(0x2b67).await?;
    intf.unlock_full_access(0x8235).await?;

    println!("Connection Successful");

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open("id_1262_eeprom_dump.bin")?;

    // Resume dumping process if previously interrupted
    let offset: u16 = file.seek(SeekFrom::End(0))?.try_into()?;
    let start: u16 = BASE_ADDR + offset;

    for addr in (start..=FINISH_ADDR).step_by(0x80) {
        println!("Reading EEPROM address {addr:04x}");

        // Older devices: address is in words (byte address / 2)
        // Newer devices (byte addressing): use addr directly
        let eeprom_addr = addr / 2;

        let data: [u8; 0x80] = intf.read_eeprom(eeprom_addr).await?;

        file.write_all(&data)?;

        // Kis szünet a következő olvasás előtt
        // tokio::time::sleep(Duration::from_millis(100)).await;
    }

    Ok(())
}
