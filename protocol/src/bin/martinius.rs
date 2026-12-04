  use std::{
      error::Error,
      fs::OpenOptions,
      io::{Seek, SeekFrom, Write},
      time::Duration,
  };
  
  #[tokio::main]
  async fn main() -> Result<(), Box<dyn Error>> {
      env_logger::init();
  
      let mut port = freemdu::serial::open("/dev/ttyACM0")?;
      println!("Connecting to device");
      let mut intf = freemdu::Interface::new(port);
   
      println!("Software ID: {}", intf.query_software_id().await?);
  
      intf.unlock_read_access(0x2b67).await?;
      intf.unlock_full_access(0x8235).await?;
  
      println!("Connection Successful");  
  
      let mut file = OpenOptions::new()
          .create(true)
          .append(true)
          .open("id_1262_memory_dump.bin")?;
  
      // Resume dumping process if previously interrupted
      let start: u16 = file.seek(SeekFrom::End(0))?.try_into()?;
  
      for addr in (start..=0xffff).step_by(0x80) {
          println!("Reading memory address {addr:04x}");
  
          let data: [u8; 0x80] = intf.read_memory(addr.into()).await?;
  
          file.write_all(&data)?;
          
          // Kis szünet a következő olvasás előtt
          // tokio::time::sleep(Duration::from_millis(100)).await;
      }
  
      Ok(())
  }
