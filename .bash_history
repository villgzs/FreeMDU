cd /usr/src/myapp/home
cd /usr/src/myapp/protocol
cd /usr/src/myapp/tui
compile_c3_automqtt.sh
compile_c3_bridge.sh
compile_c3_proximity.sh
compile_c3_standalone.sh
compile_c6_automqtt.sh
compile_c6_bridge.sh
compile_c6_proximity.sh
compile_c6_standalone.sh
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin asciisending
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin checkforerror
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin proximity
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin receiver
cd protocol/
cargo build --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
bash compile_c3_automqtt.sh
bash compile_c3_bridge.sh
bash compile_c3_proximity.sh
bash compile_c3_standalone.sh
bash compile_c6_automqtt.sh
bash compile_c6_bridge.sh
bash compile_c6_proximity.sh
bash compile_c6_standalone.sh
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin asciisending
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin checkforerror
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin proximity
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin receiver
cd /usr/src/myapp/protocol
cd /usr/src/myapp/tui
cd /usr/src/myapp/home
cd protocol/
cargo run --all-features --bin find_keys
cd protocol/
cat README.md 
cd protocol/
head ./src/bin/dump_memory.rs 
cat ./src/bin/dump_memory.rs 
cd protocol/
ls
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cd protocol/
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cd ..
cd home/
ls
bash compile_c3_bridge.sh 
cd ..
cd protocol/
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cd protocol/
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cargo run --all-features --bin find_keys
cd ..
cd home/
bash compile_c3_bridge.sh 
cd protocol/
cargo run --all-features --bin find_keys
bash compile_c3_automqtt.sh
bash compile_c3_bridge.sh
bash compile_c3_proximity.sh
bash compile_c3_standalone.sh
bash compile_c6_automqtt.sh
bash compile_c6_bridge.sh
bash compile_c6_proximity.sh
bash compile_c6_standalone.sh
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin asciisending
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin checkforerror
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin proximity
cargo run --features esp32c3 --target riscv32imc-unknown-none-elf --release --bin receiver
cd /usr/src/myapp/protocol
cd /usr/src/myapp/tui
cd /usr/src/myapp/home
cd protocol/
cd ..
ps
cd protocol/
cat README.md 
cargo run --all-features --bin dump_raw
cargo run --all-features --bin dump_raw
mv id_1262_memory_dump.bin id_1262_memory_dump.bin.old1
cargo run --all-features --bin dump_raw
cargo run --all-features --bin dump_raw
cargo run --all-features --bin dump_raw
cargo run --all-features --bin dump_raw
nano src/bin/dump_raw_eeprom.rs
cargo run --all-features --bin dump_raw_eeprom
mv id_1262_eeprom_dump.bin id_1262_eeprom_dump.bin.07FFF.tst1
cargo run --all-features --bin dump_raw_eeprom
mv id_1262_eeprom_dump.bin id_1262_eeprom_dump_W.No1.bin
cargo run --all-features --bin dump_raw_eeprom
mv id_1262_eeprom_dump_w.bin id_1262_eeprom_dump_W.No2.bin
cargo run --all-features --bin dump_raw_eeprom
cargo run --all-features --bin dump_raw
cargo run --all-features --bin dump_raw
cargo run --all-features --bin dump_raw
mv id_1262_eeprom_dump_W.bin id_1262_eeprom_dump_W.No3.bin
mv id_1262_eeprom_dump_B.bin id_1262_eeprom_dump_B.No3.bin
cargo run --all-features --bin dump_raw -- --no-eeprom
cargo run --all-features --bin dump_raw 
mv id_1262_eeprom_dump_B.bin id_1262_eeprom_dump_B.No4.bin
mv id_1262_flash_dump_000a0000_to_000fffff.bin id_1262_flash_dump_000a0000_to_000fffff.No4.bin 
nohup cargo run --all-features --bin dump_raw &
ps
ps ax
kill 5661
cd protocol/
nohup cargo run --all-features --bin dump_raw &
cd protocol/
tail -n 20 nohup.out 
ls -las
diff id_1262_memory_dump.bin.old1 id_1262_flash_dump_000a0000_to_000fefff.bin 
diff id_1262_eeprom_dump_B.bin id_1262_eeprom_dump_W.bin 
cd protocol/
nohup cargo run --all-features --bin dump_raw -- --no-eeprom &
tail -f nohup.out 
ps 
kill 5814
nohup cargo run --all-features --bin dump_raw -- --no-eeprom &
tail -f nohup.out 
ps 
kill 5934
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
rm id_1262_flash_dump_00000000_to_00007fff.bin 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
ls
ls -las
cd usb-uart-bridge/
cat README.md 
cargo run --release --bin usb-uart-bridge
cd ..
cd home/
ls
bash compile_c3_bridge.sh 
cd ..
cd protocol/
ls -las
mv id_1262_flash_dump_00000000_to_00007fff.bin  id_1262_flash_dump_00000000_to_00007fff.No1.bin 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
mv id_1262_flash_dump_00000000_to_00007fff.bin  id_1262_flash_dump_00000000_to_00007fff.No2.bin 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
mv id_1262_flash_dump_00000000_to_00007fff.bin  id_1262_flash_dump_00000000_to_00007fff.No3.bin 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom 
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF
cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0xFFFF

cargo run --all-features --bin dump_raw -- --no-eeprom --flash-start 0x0000 --flash-end 0x7FFF
cargo run --all-features --bin dump_raw -- --no-eeprom 
