[dump_raw](https://github.com/villgzs/FreeMDU/blob/a8687bfb1e4be509bc38c032d75a2776cd4578e0/protocol/src/bin/dump_raw.rs)

```
I have no name!@45f1b0ed4c1a:~/protocol$ mv id_1262_flash_dump_00000000_to_00007fff.bin  id_1262_flash_dump_00000000_to_00007fff.No1.bin 
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 1.64s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00000000
Reading flash address 00000080
Reading flash address 00000100
Reading flash address 00000180
Reading flash address 00000200
Reading flash address 00000280
Reading flash address 00000300
Reading flash address 00000380
Reading flash address 00000400
Reading flash address 00000480
Reading flash address 00000500
Reading flash address 00000580
Reading flash address 00000600
Reading flash address 00000680
Reading flash address 00000700
Reading flash address 00000780
Reading flash address 00000800
Reading flash address 00000880
Reading flash address 00000900
Reading flash address 00000980
Reading flash address 00000a00
Reading flash address 00000a80
Reading flash address 00000b00
Reading flash address 00000b80
Reading flash address 00000c00
Reading flash address 00000c80
Reading flash address 00000d00
Reading flash address 00000d80
Reading flash address 00000e00
Reading flash address 00000e80
Reading flash address 00000f00
Reading flash address 00000f80
Reading flash address 00001000
Reading flash address 00001080
Reading flash address 00001100
Reading flash address 00001180
Reading flash address 00001200
Reading flash address 00001280
Reading flash address 00001300
Reading flash address 00001380
Reading flash address 00001400
Reading flash address 00001480
Reading flash address 00001500
Reading flash address 00001580
Reading flash address 00001600
Reading flash address 00001680
Reading flash address 00001700
Reading flash address 00001780
Reading flash address 00001800
Reading flash address 00001880
Reading flash address 00001900
Reading flash address 00001980
Reading flash address 00001a00
Reading flash address 00001a80
Reading flash address 00001b00
Reading flash address 00001b80
Reading flash address 00001c00
Reading flash address 00001c80
Reading flash address 00001d00
Reading flash address 00001d80
Reading flash address 00001e00
Reading flash address 00001e80
Reading flash address 00001f00
Reading flash address 00001f80
Reading flash address 00002000
Reading flash address 00002080
Reading flash address 00002100
Reading flash address 00002180
Reading flash address 00002200
Reading flash address 00002280
Reading flash address 00002300
Error: IncorrectChecksum
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.56s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00002300
Reading flash address 00002380
Reading flash address 00002400
Reading flash address 00002480
Reading flash address 00002500
Reading flash address 00002580
Reading flash address 00002600
Reading flash address 00002680
Reading flash address 00002700
Reading flash address 00002780
Reading flash address 00002800
Reading flash address 00002880
Reading flash address 00002900
Reading flash address 00002980
Reading flash address 00002a00
Reading flash address 00002a80
Reading flash address 00002b00
Reading flash address 00002b80
Reading flash address 00002c00
Reading flash address 00002c80
Reading flash address 00002d00
Reading flash address 00002d80
Reading flash address 00002e00
Reading flash address 00002e80
Reading flash address 00002f00
Reading flash address 00002f80
Reading flash address 00003000
Reading flash address 00003080
Reading flash address 00003100
Reading flash address 00003180
Reading flash address 00003200
Reading flash address 00003280
Reading flash address 00003300
Reading flash address 00003380
Error: IncorrectChecksum
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.50s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00003380
Reading flash address 00003400
Reading flash address 00003480
Reading flash address 00003500
Reading flash address 00003580
Reading flash address 00003600
Reading flash address 00003680
Reading flash address 00003700
Reading flash address 00003780
Reading flash address 00003800
Reading flash address 00003880
Reading flash address 00003900
Reading flash address 00003980
Error: IncorrectChecksum
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.50s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00003980
Reading flash address 00003a00
Reading flash address 00003a80
Reading flash address 00003b00
Reading flash address 00003b80
Reading flash address 00003c00
Reading flash address 00003c80
Error: IncorrectChecksum
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.55s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
^C
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.52s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00003c80
Reading flash address 00003d00
Reading flash address 00003d80
Reading flash address 00003e00
Reading flash address 00003e80
Reading flash address 00003f00
Reading flash address 00003f80
Error: IncorrectChecksum
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.64s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00003f80
Reading flash address 00004000
Reading flash address 00004080
Reading flash address 00004100
Reading flash address 00004180
Reading flash address 00004200
Reading flash address 00004280
Reading flash address 00004300
Reading flash address 00004380
Reading flash address 00004400
Reading flash address 00004480
Reading flash address 00004500
Reading flash address 00004580
Reading flash address 00004600
Reading flash address 00004680
Reading flash address 00004700
Reading flash address 00004780
Reading flash address 00004800
Reading flash address 00004880
Reading flash address 00004900
Reading flash address 00004980
Reading flash address 00004a00
Reading flash address 00004a80
Reading flash address 00004b00
Reading flash address 00004b80
Reading flash address 00004c00
Reading flash address 00004c80
Reading flash address 00004d00
Reading flash address 00004d80
Reading flash address 00004e00
Reading flash address 00004e80
Reading flash address 00004f00
Reading flash address 00004f80
Reading flash address 00005000
Reading flash address 00005080
Reading flash address 00005100
Reading flash address 00005180
Reading flash address 00005200
Reading flash address 00005280
Reading flash address 00005300
Reading flash address 00005380
Reading flash address 00005400
Reading flash address 00005480
Reading flash address 00005500
Reading flash address 00005580
Reading flash address 00005600
Reading flash address 00005680
Reading flash address 00005700
Reading flash address 00005780
Reading flash address 00005800
Reading flash address 00005880
Reading flash address 00005900
Reading flash address 00005980
Reading flash address 00005a00
Reading flash address 00005a80
Reading flash address 00005b00
Reading flash address 00005b80
Reading flash address 00005c00
Reading flash address 00005c80
Reading flash address 00005d00
Reading flash address 00005d80
Reading flash address 00005e00
Reading flash address 00005e80
Reading flash address 00005f00
Reading flash address 00005f80
Reading flash address 00006000
Reading flash address 00006080
Reading flash address 00006100
Reading flash address 00006180
Reading flash address 00006200
Reading flash address 00006280
Reading flash address 00006300
Reading flash address 00006380
Reading flash address 00006400
Reading flash address 00006480
Reading flash address 00006500
Reading flash address 00006580
Reading flash address 00006600
Reading flash address 00006680
Reading flash address 00006700
Reading flash address 00006780
Reading flash address 00006800
Reading flash address 00006880
Reading flash address 00006900
Reading flash address 00006980
Reading flash address 00006a00
Reading flash address 00006a80
Reading flash address 00006b00
Reading flash address 00006b80
Reading flash address 00006c00
Reading flash address 00006c80
Reading flash address 00006d00
Reading flash address 00006d80
Reading flash address 00006e00
Reading flash address 00006e80
Reading flash address 00006f00
Reading flash address 00006f80
Reading flash address 00007000
Reading flash address 00007080
Reading flash address 00007100
Reading flash address 00007180
Reading flash address 00007200
Reading flash address 00007280
Reading flash address 00007300
Reading flash address 00007380
Reading flash address 00007400
Reading flash address 00007480
Reading flash address 00007500
Reading flash address 00007580
Reading flash address 00007600
Reading flash address 00007680
Reading flash address 00007700
Reading flash address 00007780
Reading flash address 00007800
Reading flash address 00007880
Reading flash address 00007900
Reading flash address 00007980
Reading flash address 00007a00
Reading flash address 00007a80
Reading flash address 00007b00
Reading flash address 00007b80
Reading flash address 00007c00
Reading flash address 00007c80
Reading flash address 00007d00
Reading flash address 00007d80
Reading flash address 00007e00
Reading flash address 00007e80
Reading flash address 00007f00
Reading flash address 00007f80
Finished: id_1262_flash_dump_00000000_to_00007fff.bin
I have no name!@45f1b0ed4c1a:~/protocol$
```
Next try...

```
I have no name!@45f1b0ed4c1a:~/protocol$ mv id_1262_flash_dump_00000000_to_00007fff.bin  id_1262_flash_dump_00000000_to_00007fff.No2.bin 
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.58s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00000000
Reading flash address 00000080
Reading flash address 00000100
Reading flash address 00000180
Reading flash address 00000200
Reading flash address 00000280
Reading flash address 00000300
Reading flash address 00000380
Reading flash address 00000400
Reading flash address 00000480
Reading flash address 00000500
Reading flash address 00000580
Reading flash address 00000600
Reading flash address 00000680
Reading flash address 00000700
Reading flash address 00000780
Reading flash address 00000800
Reading flash address 00000880
Reading flash address 00000900
Reading flash address 00000980
Reading flash address 00000a00
Reading flash address 00000a80
Reading flash address 00000b00
Reading flash address 00000b80
Reading flash address 00000c00
Reading flash address 00000c80
Reading flash address 00000d00
Reading flash address 00000d80
Reading flash address 00000e00
Reading flash address 00000e80
Reading flash address 00000f00
Reading flash address 00000f80
Reading flash address 00001000
Reading flash address 00001080
Reading flash address 00001100
Reading flash address 00001180
Reading flash address 00001200
Reading flash address 00001280
Reading flash address 00001300
Reading flash address 00001380
Reading flash address 00001400
Reading flash address 00001480
Reading flash address 00001500
Reading flash address 00001580
Reading flash address 00001600
Reading flash address 00001680
Reading flash address 00001700
Reading flash address 00001780
Reading flash address 00001800
Reading flash address 00001880
Reading flash address 00001900
Reading flash address 00001980
Reading flash address 00001a00
Reading flash address 00001a80
Reading flash address 00001b00
Reading flash address 00001b80
Reading flash address 00001c00
Reading flash address 00001c80
Reading flash address 00001d00
Reading flash address 00001d80
Reading flash address 00001e00
Reading flash address 00001e80
Reading flash address 00001f00
Reading flash address 00001f80
Reading flash address 00002000
Reading flash address 00002080
Reading flash address 00002100
Reading flash address 00002180
Reading flash address 00002200
Reading flash address 00002280
Reading flash address 00002300
Reading flash address 00002380
Reading flash address 00002400
Reading flash address 00002480
Reading flash address 00002500
Reading flash address 00002580
Reading flash address 00002600
Reading flash address 00002680
Reading flash address 00002700
Reading flash address 00002780
Reading flash address 00002800
Reading flash address 00002880
Reading flash address 00002900
Error: IncorrectChecksum
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.55s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00002900
Reading flash address 00002980
Reading flash address 00002a00
Reading flash address 00002a80
Reading flash address 00002b00
Reading flash address 00002b80
Reading flash address 00002c00
Reading flash address 00002c80
Reading flash address 00002d00
Reading flash address 00002d80
Reading flash address 00002e00
Reading flash address 00002e80
Reading flash address 00002f00
Reading flash address 00002f80
Reading flash address 00003000
Reading flash address 00003080
Reading flash address 00003100
Reading flash address 00003180
Reading flash address 00003200
Reading flash address 00003280
Reading flash address 00003300
Reading flash address 00003380
Reading flash address 00003400
Reading flash address 00003480
Error: IncorrectChecksum
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.55s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00003480
Reading flash address 00003500
Reading flash address 00003580
Reading flash address 00003600
Reading flash address 00003680
Reading flash address 00003700
Reading flash address 00003780
Reading flash address 00003800
Reading flash address 00003880
Reading flash address 00003900
Reading flash address 00003980
Reading flash address 00003a00
Error: IncorrectChecksum
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.55s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00003a00
Reading flash address 00003a80
Reading flash address 00003b00
Reading flash address 00003b80
Reading flash address 00003c00
Reading flash address 00003c80
Reading flash address 00003d00
Reading flash address 00003d80
Reading flash address 00003e00
Reading flash address 00003e80
Reading flash address 00003f00
Reading flash address 00003f80
Error: IncorrectChecksum
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.50s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00003f80
Reading flash address 00004000
Reading flash address 00004080
Reading flash address 00004100
Reading flash address 00004180
Error: IncorrectChecksum
I have no name!@45f1b0ed4c1a:~/protocol$ cargo run --all-features --bin dump_raw -- --no-eeprom 
    Finished `dev` profile [unoptimized + debuginfo] target(s) in 0.57s
     Running `target/debug/dump_raw --no-eeprom`
Connecting to device on /dev/ttyACM0
Software ID: 1262
Unlocking with read_key=0x2b67, full_key=0x8235
Connection Successful

=== EEPROM dump skipped (--no-eeprom) ===

=== Dumping flash → id_1262_flash_dump_00000000_to_00007fff.bin ===
Reading flash address 00004180
Reading flash address 00004200
Reading flash address 00004280
Reading flash address 00004300
Reading flash address 00004380
Reading flash address 00004400
Reading flash address 00004480
Reading flash address 00004500
Reading flash address 00004580
Reading flash address 00004600
Reading flash address 00004680
Reading flash address 00004700
Reading flash address 00004780
Reading flash address 00004800
Reading flash address 00004880
Reading flash address 00004900
Reading flash address 00004980
Reading flash address 00004a00
Reading flash address 00004a80
Reading flash address 00004b00
Reading flash address 00004b80
Reading flash address 00004c00
Reading flash address 00004c80
Reading flash address 00004d00
Reading flash address 00004d80
Reading flash address 00004e00
Reading flash address 00004e80
Reading flash address 00004f00
Reading flash address 00004f80
Reading flash address 00005000
Reading flash address 00005080
Reading flash address 00005100
Reading flash address 00005180
Reading flash address 00005200
Reading flash address 00005280
Reading flash address 00005300
Reading flash address 00005380
Reading flash address 00005400
Reading flash address 00005480
Reading flash address 00005500
Reading flash address 00005580
Reading flash address 00005600
Reading flash address 00005680
Reading flash address 00005700
Reading flash address 00005780
Reading flash address 00005800
Reading flash address 00005880
Reading flash address 00005900
Reading flash address 00005980
Reading flash address 00005a00
Reading flash address 00005a80
Reading flash address 00005b00
Reading flash address 00005b80
Reading flash address 00005c00
Reading flash address 00005c80
Reading flash address 00005d00
Reading flash address 00005d80
Reading flash address 00005e00
Reading flash address 00005e80
Reading flash address 00005f00
Reading flash address 00005f80
Reading flash address 00006000
Reading flash address 00006080
Reading flash address 00006100
Reading flash address 00006180
Reading flash address 00006200
Reading flash address 00006280
Reading flash address 00006300
Reading flash address 00006380
Reading flash address 00006400
Reading flash address 00006480
Reading flash address 00006500
Reading flash address 00006580
Reading flash address 00006600
Reading flash address 00006680
Reading flash address 00006700
Reading flash address 00006780
Reading flash address 00006800
Reading flash address 00006880
Reading flash address 00006900
Reading flash address 00006980
Reading flash address 00006a00
Reading flash address 00006a80
Reading flash address 00006b00
Reading flash address 00006b80
Reading flash address 00006c00
Reading flash address 00006c80
Reading flash address 00006d00
Reading flash address 00006d80
Reading flash address 00006e00
Reading flash address 00006e80
Reading flash address 00006f00
Reading flash address 00006f80
Reading flash address 00007000
Reading flash address 00007080
Reading flash address 00007100
Reading flash address 00007180
Reading flash address 00007200
Reading flash address 00007280
Reading flash address 00007300
Reading flash address 00007380
Reading flash address 00007400
Reading flash address 00007480
Reading flash address 00007500
Reading flash address 00007580
Reading flash address 00007600
Reading flash address 00007680
Reading flash address 00007700
Reading flash address 00007780
Reading flash address 00007800
Reading flash address 00007880
Reading flash address 00007900
Reading flash address 00007980
Reading flash address 00007a00
Reading flash address 00007a80
Reading flash address 00007b00
Reading flash address 00007b80
Reading flash address 00007c00
Reading flash address 00007c80
Reading flash address 00007d00
Reading flash address 00007d80
Reading flash address 00007e00
Reading flash address 00007e80
Reading flash address 00007f00
Reading flash address 00007f80
Finished: id_1262_flash_dump_00000000_to_00007fff.bin
I have no name!@45f1b0ed4c1a:~/protocol$
```
