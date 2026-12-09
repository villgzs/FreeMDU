Arduino scketch for testing the hardware from the analog viewpoint:

```cpp
/*
 * Board package: esp32 by Espressif Systems
 * Board package version: 3.3.12
 */

/*
 * Board: ESP32C3 Dev Module
 * FQBN: esp32:esp32:esp32c3
 *
 * JTAG Adapter: Builtin
 * USB CDC On Boot: Enabled (CDC)
 * Partition Scheme: Default 4MB with spiffs
 * CPU Frequency: 160MHz
 * Flash Mode: QIO
 * Flash Frequency: 80MHz
 * Flash Size: 4MB
 * Upload Speed: 921600
 * Core Debug Level: None
 * Erase All Flash Before Sketch Upload: Disabled
 * Zigbee Mode: Default
 */

#include <Arduino.h>

// Pin assignments
const int OUTPUT_PIN = 1;   // GPIO1: toggles every two seconds
const int ADC_PIN    = 0;   // GPIO0: analog input (ADC1_CH0)
const int LED_PIN    = 8;   // Built-in LED (GPIO8 on most Super Mini boards)

// The built-in LED is active-low on most Super Mini boards
// (LOW = ON). Set to false if your board uses active-high logic.
const bool LED_ACTIVE_LOW = true;

const unsigned long TOGGLE_INTERVAL_MS = 2000;
const unsigned long READ_INTERVAL_MS   = 1000;

bool outputState = false;
unsigned long lastToggle = 0;
unsigned long lastRead   = 0;

void setOutput(bool high) {
  digitalWrite(OUTPUT_PIN, high ? HIGH : LOW);

  // The LED follows the output signal level
  if (LED_ACTIVE_LOW) {
    digitalWrite(LED_PIN, high ? LOW : HIGH);
  } else {
    digitalWrite(LED_PIN, high ? HIGH : LOW);
  }
}

void setup() {
  Serial.begin(115200);

  pinMode(OUTPUT_PIN, OUTPUT);
  pinMode(LED_PIN, OUTPUT);

  // ADC resolution: 12 bits (0-4095)
  analogReadResolution(12);

  // Measurement range of approximately 0-3.3 V
  analogSetPinAttenuation(ADC_PIN, ADC_11db);

  setOutput(outputState);
}

void loop() {
  unsigned long now = millis();

  // Toggle the output every two seconds
  if (now - lastToggle >= TOGGLE_INTERVAL_MS) {
    lastToggle = now;
    outputState = !outputState;
    setOutput(outputState);
  }

  // Read and print ADC values
  if (now - lastRead >= READ_INTERVAL_MS) {
    lastRead = now;

    int rawValue = analogRead(ADC_PIN);
    int millivolts = analogReadMilliVolts(ADC_PIN);

    Serial.printf("ADC raw = %d | Voltage = %d mV (%.3f V) | Output = %s\n",
                  rawValue,
                  millivolts,
                  millivolts / 1000.0,
                  outputState ? "HIGH" : "LOW");
  }
}
```
