// # Alapértelmezett kulcsokkal
// cargo run --bin dump_raw_eeprom
// 
// # Egyedi kulcsokkal
// cargo run --bin dump_raw_eeprom -- --read-key 0x2b67 --full-key 0x8235
// 
// # Más porttal is
// cargo run --bin dump_raw_eeprom -- --read-key 0x1234 --full-key 0x5678 -p /dev/ttyUSB0

use clap::Parser;
use std::{
    error::Error,
    fs::OpenOptions,
    io::{Seek, SeekFrom, Write},
};

const BASE_ADDR: u16 = 0x0000;
const FINISH_ADDR: u16 = 0x07FF;

#[derive(Parser, Debug)]
#[command(author, version, about, long_about = None)]
struct Args {
    /// Unlock read access key (hex, e.g. 0x2b67)
    #[arg(long, value_parser = parse_hex_u16, default_value = "0x2b67")]
    read_key: u16,

    /// Unlock full access key (hex, e.g. 0x8235)
    #[arg(long, value_parser = parse_hex_u16, default_value = "0x8235")]
    full_key: u16,

    /// Serial port path
    #[arg(short, long, default_value = "/dev/ttyACM0")]
    port: String,
}

fn parse_hex_u16(s: &str) -> Result<u16, std::num::ParseIntError> {
    if let Some(stripped) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u16::from_str_radix(stripped, 16)
    } else {
        u16::from_str_radix(s, 16)
    }
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    let args = Args::parse();

    let port = freemdu::serial::open(&args.port)?;
    println!("Connecting to device on {}", args.port);
    let mut intf = freemdu::Interface::new(port);

    let software_id = intf.query_software_id().await?;
    println!("Software ID: {software_id}");

    println!("Unlocking with read_key={:#06x}, full_key={:#06x}", args.read_key, args.full_key);
    intf.unlock_read_access(args.read_key).await?;
    intf.unlock_full_access(args.full_key).await?;

    println!("Connection Successful");

    // 1. Byte addressing (direct address) → _B
    let filename_b = format!("id_{software_id}_eeprom_dump_B.bin");
    dump_eeprom(&mut intf, &filename_b, false).await?;

    // 2. Word addressing (address / 2) → _W
    let filename_w = format!("id_{software_id}_eeprom_dump_W.bin");
    dump_eeprom(&mut intf, &filename_w, true).await?;

    Ok(())
}

async fn dump_eeprom<P>(
    intf: &mut freemdu::Interface<P>,
    filename: &str,
    word_addressing: bool,
) -> Result<(), Box<dyn Error>>
where
    P: embedded_io_async::Read + embedded_io_async::Write,
    P::Error: std::error::Error + 'static,
{
    let mode = if word_addressing { "word (/2)" } else { "byte (direct)" };
    println!("\n=== Dumping with {mode} addressing → {filename} ===");

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(filename)?;

    // Resume dumping process if previously interrupted
    let offset: u16 = file.seek(SeekFrom::End(0))?.try_into()?;
    let start: u16 = BASE_ADDR + offset;

    for addr in (start..=FINISH_ADDR).step_by(0x80) {
        println!("Reading EEPROM address {addr:04x} ({mode})");

        let eeprom_addr = if word_addressing {
            addr / 2 // Older devices: word address
        } else {
            addr // Newer devices: byte address directly
        };

        let data: [u8; 0x80] = intf.read_eeprom(eeprom_addr).await?;

        file.write_all(&data)?;
    }

    println!("Finished: {filename}");
    Ok(())
}
