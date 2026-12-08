use clap::Parser;
use std::{
    error::Error,
    fs::OpenOptions,
    io::{Seek, SeekFrom, Write},
    time::Duration,
};

use tokio::time::{sleep, timeout};

// Alapértelmezett EEPROM tartomány
// const DEFAULT_EEPROM_BASE_ADDR: u16 = 0x0000;
// const DEFAULT_EEPROM_FINISH_ADDR: u16 = 0x07FF;

// Alapértelmezett Flash / memory tartomány
// const DEFAULT_FLASH_BASE_ADDR: u32 = 0xA0000;
// const DEFAULT_FLASH_FINISH_ADDR: u32 = 0xFFFFF;

const MAX_RETRIES: u32 = 3;
const RETRY_DELAY_MS: u64 = 5000; // 1 másodperc (checksum hiba esetén)
const QUERY_RETRY_DELAY_MS: u64 = 1000; // 500 ms a software_id lekérdezések között
const MAX_QUERY_RETRIES: u32 = 3;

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

    /// Skip EEPROM dump
    #[arg(long, default_value = "false")]
    no_eeprom: bool,

    /// Dump only EEPROM (skip flash)
    #[arg(long, default_value = "false")]
    eeprom_only: bool,

    /// EEPROM start address (hex, e.g. 0x0000)
    #[arg(long, value_parser = parse_hex_u16, default_value = "0x0000")]
    eeprom_start: u16,

    /// EEPROM end address (hex, e.g. 0x07FF)
    #[arg(long, value_parser = parse_hex_u16, default_value = "0x07FF")]
    eeprom_end: u16,

    /// Flash start address (hex, e.g. 0xA0000)
    #[arg(long, value_parser = parse_hex_u32, default_value = "0xA0000")]
    flash_start: u32,

    /// Flash end address (hex, e.g. 0xFFFFF)
    #[arg(long, value_parser = parse_hex_u32, default_value = "0xFFFFF")]
    flash_end: u32,
}

fn parse_hex_u16(s: &str) -> Result<u16, std::num::ParseIntError> {
    if let Some(stripped) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u16::from_str_radix(stripped, 16)
    } else {
        u16::from_str_radix(s, 16)
    }
}

fn parse_hex_u32(s: &str) -> Result<u32, std::num::ParseIntError> {
    if let Some(stripped) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u32::from_str_radix(stripped, 16)
    } else {
        u32::from_str_radix(s, 16)
    }
}

/// Ellenőrzi, hogy a hiba IncorrectChecksum-e
fn is_checksum_error(err: &dyn Error) -> bool {
    let msg = err.to_string().to_lowercase();
    msg.contains("incorrectchecksum")
        || msg.contains("incorrect checksum")
        || msg.contains("checksum")
}

/// Software ID lekérdezése 3 próbálkozással (max. 500 ms várakozás a próbák között)
async fn query_software_id_with_retry<P>(
    intf: &mut freemdu::Interface<P>,
) -> Result<u16, Box<dyn Error>>
where
    P: embedded_io_async::Read + embedded_io_async::Write,
    P::Error: std::error::Error + 'static,
{
    let mut last_err: Option<Box<dyn Error>> = None;

    for attempt in 1..=MAX_QUERY_RETRIES {
        print!(
            "  Query Software ID attempt {}/{} ... ",
            attempt, MAX_QUERY_RETRIES
        );

        match timeout(Duration::from_millis(100), intf.query_software_id()).await {
            Ok(Ok(id)) => {
                println!("OK → Software ID: {id}");
                return Ok(id);
            }
            Ok(Err(e)) => {
                println!("FAILED → {e}");
                last_err = Some(e.into());
            }
            Err(_) => {
                println!("TIMEOUT (100 ms)");
                last_err = Some("Software ID query timed out after 100 ms".into());
            }
        }

        if attempt < MAX_QUERY_RETRIES {
            sleep(Duration::from_millis(QUERY_RETRY_DELAY_MS)).await;
        }
    }

    Err(last_err
        .unwrap_or_else(|| "Software ID query failed after 3 attempts".into()))
}
/// Kapcsolat felépítése / újracsatlakozás (induláskor és hiba esetén is ezt használjuk)
/// Visszaadja a software_id-t
async fn reinitialize_connection<P>(
    intf: &mut freemdu::Interface<P>,
    read_key: u16,
    full_key: u16,
) -> Result<u16, Box<dyn Error>>
where
    P: embedded_io_async::Read + embedded_io_async::Write,
    P::Error: std::error::Error + 'static,
{
    println!("  → Kapcsolat felépítése / újracsatlakozás...");

    // Software ID lekérdezése 3 próbálkozással (500 ms időközzel)
    let software_id = query_software_id_with_retry(intf).await?;

    println!(
        "Unlocking with read_key={:#06x}, full_key={:#06x}",
        read_key, full_key
    );
    intf.unlock_read_access(read_key).await?;
    intf.unlock_full_access(full_key).await?;

    println!("Connection Successful");
    Ok(software_id)
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn Error>> {
    env_logger::init();

    // Detect whether any CLI arguments were provided
    let no_args_provided = std::env::args().len() <= 1;

    let args = Args::parse();

    // Ellentmondó kapcsolók ellenőrzése
    if args.no_eeprom && args.eeprom_only {
        return Err("--no-eeprom és --eeprom-only egyszerre nem használható".into());
    }

    // Egyszerű ellenőrzés a tartományokra
    if args.eeprom_start > args.eeprom_end {
        return Err("eeprom-start nagyobb, mint eeprom-end".into());
    }
    if args.flash_start > args.flash_end {
        return Err("flash-start nagyobb, mint flash-end".into());
    }

    let port = freemdu::serial::open(&args.port)?;
    println!("Connecting to device on {}", args.port);
    let mut intf = freemdu::Interface::new(port);

    // Első (és egyetlen) kapcsolatfelépítés
    let software_id = reinitialize_connection(&mut intf, args.read_key, args.full_key).await?;

    if !args.no_eeprom {
        // --- EEPROM dump: byte addressing → _B ---
        let eeprom_filename_b = format!("id_{software_id}_eeprom_dump_B.bin");
        dump_eeprom(
            &mut intf,
            &eeprom_filename_b,
            false,
            args.eeprom_start,
            args.eeprom_end,
            args.read_key,
            args.full_key,
        )
        .await?;

        // --- EEPROM dump: word addressing → _W ---
        let eeprom_filename_w = format!("id_{software_id}_eeprom_dump_W.bin");
        dump_eeprom(
            &mut intf,
            &eeprom_filename_w,
            true,
            args.eeprom_start,
            args.eeprom_end,
            args.read_key,
            args.full_key,
        )
        .await?;
    } else {
        println!("\n=== EEPROM dump skipped (--no-eeprom) ===");
    }

    if !args.eeprom_only {
        // --- Flash dump ---
        let flash_filename = format!(
            "id_{software_id}_flash_dump_{:08X}_to_{:08X}.bin",
            args.flash_start, args.flash_end
        );
        dump_flash(
            &mut intf,
            &flash_filename,
            args.flash_start,
            args.flash_end,
            args.read_key,
            args.full_key,
        )
        .await?;
    } else {
        println!("\n=== Flash dump skipped (--eeprom-only) ===");
    }

    // Print usage guide if no parameters were given
    if no_args_provided {
        println!();
        println!("# Default keys és címek");
        println!("cargo run --bin dump_raw");
        println!();
        println!("# Egyedi kulcsok");
        println!("cargo run --bin dump_raw -- --read-key 0x2b67 --full-key 0x8235");
        println!();
        println!("# Egyedi kulcsok és port");
        println!("cargo run --bin dump_raw -- --read-key 0x1234 --full-key 0x5678 -p /dev/ttyUSB0");
        println!();
        println!("# Csak flash (EEPROM kihagyása)");
        println!("cargo run --bin dump_raw -- --no-eeprom");
        println!();
        println!("# Csak EEPROM (flash kihagyása)");
        println!("cargo run --bin dump_raw -- --eeprom-only");
        println!();
        println!("# Egyedi EEPROM tartomány");
        println!("cargo run --bin dump_raw -- --eeprom-start 0x0000 --eeprom-end 0x07FF");
        println!();
        println!("# Egyedi Flash tartomány");
        println!("cargo run --bin dump_raw -- --flash-start 0xA0000 --flash-end 0xFFFFF");
        println!();
        println!("# Teljes példa egyedi címekkel");
        println!("cargo run --bin dump_raw -- \\");
        println!("  --read-key 0x2b67 --full-key 0x8235 \\");
        println!("  --eeprom-start 0x0000 --eeprom-end 0x07FF \\");
        println!("  --flash-start 0xA0000 --flash-end 0xFFFFF \\");
        println!("  -p /dev/ttyACM0");
    }

    Ok(())
}

async fn dump_flash<P>(
    intf: &mut freemdu::Interface<P>,
    filename: &str,
    base_addr: u32,
    finish_addr: u32,
    read_key: u16,
    full_key: u16,
) -> Result<(), Box<dyn Error>>
where
    P: embedded_io_async::Read + embedded_io_async::Write,
    P::Error: std::error::Error + 'static,
{
    println!("\n=== Dumping flash → {filename} ===");
    println!("Range: {base_addr:08X} – {finish_addr:08X}");

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(filename)?;

    // Resume dumping process if previously interrupted
    let offset: u32 = file.seek(SeekFrom::End(0))?.try_into()?;
    let start: u32 = base_addr + offset;

    if start > finish_addr {
        println!("Flash dump already complete (file larger than requested range).");
        return Ok(());
    }

    for addr in (start..=finish_addr).step_by(0x80) {
        // println!("Reading flash address {addr:08X}");

        let data = read_flash_with_retry(intf, addr, read_key, full_key).await?;

        file.write_all(&data)?;
    }

    println!("Finished: {filename}");
    Ok(())
}

async fn read_flash_with_retry<P>(
    intf: &mut freemdu::Interface<P>,
    addr: u32,
    read_key: u16,
    full_key: u16,
) -> Result<[u8; 0x80], Box<dyn Error>>
where
    P: embedded_io_async::Read + embedded_io_async::Write,
    P::Error: std::error::Error + 'static,
{
    let mut last_err: Option<Box<dyn Error>> = None;

    for attempt in 1..=MAX_RETRIES {
        println!("Reading flash address {addr:08X}");
        match intf.read_memory(addr.into()).await {
            Ok(data) => return Ok(data),
            Err(e) => {
                let is_checksum = is_checksum_error(&e);
                last_err = Some(e.into());

                if is_checksum && attempt < MAX_RETRIES {
                    println!(
                        "  ⚠ IncorrectChecksum at {addr:08X}, retry {}/{} after 1s ...",
                        attempt, MAX_RETRIES
                    );
                    sleep(Duration::from_millis(RETRY_DELAY_MS)).await;

                    // Újracsatlakozás (ugyanaz a függvény, mint induláskor)
                    if let Err(reinit_err) =
                        reinitialize_connection(intf, read_key, full_key).await
                    {
                        println!("  ⚠ Reinitialize failed: {reinit_err}");
                        return Err(reinit_err);
                    }
                    continue;
                } else {
                    break;
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| "Unknown error during flash read".into()))
}

async fn dump_eeprom<P>(
    intf: &mut freemdu::Interface<P>,
    filename: &str,
    word_addressing: bool,
    base_addr: u16,
    finish_addr: u16,
    read_key: u16,
    full_key: u16,
) -> Result<(), Box<dyn Error>>
where
    P: embedded_io_async::Read + embedded_io_async::Write,
    P::Error: std::error::Error + 'static,
{
    let mode = if word_addressing {
        "word (/2)"
    } else {
        "byte (direct)"
    };
    println!("\n=== Dumping EEPROM with {mode} addressing → {filename} ===");
    println!("Range: {base_addr:04X} – {finish_addr:04X}");

    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(filename)?;

    // Resume dumping process if previously interrupted
    let offset: u16 = file.seek(SeekFrom::End(0))?.try_into()?;
    let start: u16 = base_addr.saturating_add(offset);

    if start > finish_addr {
        println!("EEPROM dump already complete (file larger than requested range).");
        return Ok(());
    }

    for addr in (start..=finish_addr).step_by(0x80) {
        println!("Reading EEPROM address {addr:04X} ({mode})");

        let eeprom_addr = if word_addressing {
            addr / 2 // Older devices: word address
        } else {
            addr // Newer devices: byte address directly
        };

        let data = read_eeprom_with_retry(intf, eeprom_addr, read_key, full_key).await?;

        file.write_all(&data)?;
    }

    println!("Finished: {filename}");
    Ok(())
}

async fn read_eeprom_with_retry<P>(
    intf: &mut freemdu::Interface<P>,
    eeprom_addr: u16,
    read_key: u16,
    full_key: u16,
) -> Result<[u8; 0x80], Box<dyn Error>>
where
    P: embedded_io_async::Read + embedded_io_async::Write,
    P::Error: std::error::Error + 'static,
{
    let mut last_err: Option<Box<dyn Error>> = None;

    for attempt in 1..=MAX_RETRIES {
        match intf.read_eeprom(eeprom_addr).await {
            Ok(data) => return Ok(data),
            Err(e) => {
                let is_checksum = is_checksum_error(&e);
                last_err = Some(e.into());

                if is_checksum && attempt < MAX_RETRIES {
                    println!(
                        "  ⚠ IncorrectChecksum at EEPROM {eeprom_addr:04X}, retry {}/{} after 1s ...",
                        attempt, MAX_RETRIES
                    );
                    sleep(Duration::from_millis(RETRY_DELAY_MS)).await;

                    // Újracsatlakozás (ugyanaz a függvény, mint induláskor)
                    if let Err(reinit_err) =
                        reinitialize_connection(intf, read_key, full_key).await
                    {
                        println!("  ⚠ Reinitialize failed: {reinit_err}");
                        return Err(reinit_err);
                    }
                    continue;
                } else {
                    break;
                }
            }
        }
    }

    Err(last_err.unwrap_or_else(|| "Unknown error during EEPROM read".into()))
}
