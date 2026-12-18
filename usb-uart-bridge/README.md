# Versions:

**buffered_idle_pol.rs** 

- Idle polling after 2 s quiet period (red LED response)
- Timer-based echo suppression (instead of RX byte counting)
- Baud-rate switching up to 19200 baud (higher baud rates not tested yet)
- Auto-baud scan triggered by missing ACK
- Optical interface polarity detection (normal / inverted) 
- 100 kHz output on GPIO-7 for a potential charge pump

**Note: The original SFH7250 + 47k + 100-ohm setup is limited to 2400 baud.**


```
cargo run --release --bin usb-uart-bridge
```

**buffered.rs** 

- 50% higher throughput at 2400 baud vs. home/bridge
- Only for 2400 baud


```
cargo run --release --bin buffered
```

**reactiontime.rs**

Designed to measure the response time of an adapter connected to the ESP32-C3. It measures the elapsed time from sending on (0→1) and off (1→0) signals on the TX pin until they appear on the RX pin, and outputs the results to the jtagserial console. 
(Toggles TX every seconds, 100kHz on GPIO-7 for chargepump)  
```
cargo run --release --bin reactiontime -- --monitor```
```

**uartecho.rs**

Measures the echo duration at the configured baud rate.

```
cargo run --release --bin uartecho -- --monitor
```

**voltage.rs**

Measures the voltage on PIN0.

```
cargo run --release --bin voltage -- --monitor
```

**analogtest.rs**

Measures the voltage at PIN0 while toggling PIN1 between low and high states.

```
cargo run --release --bin analogtest -- --monitor
```

**All variants (firmware/binaries) have only been tested on the ESP32-C3.**
