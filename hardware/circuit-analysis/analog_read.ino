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

// Pin kiosztás
const int OUTPUT_PIN = 1;   // GPIO1: két másodpercenként vált
const int ADC_PIN    = 0;   // GPIO0: analóg bemenet (ADC1_CH0)
const int LED_PIN    = 8;   // Beépített LED (a legtöbb Super Mini-n GPIO8)

// A beépített LED a legtöbb Super Mini kártyán fordított logikájú
// (LOW = világít). Ha a te kártyádon nem így van, állítsd false-ra.
const bool LED_ACTIVE_LOW = true;

const unsigned long TOGGLE_INTERVAL_MS = 2000;
const unsigned long READ_INTERVAL_MS   = 1000;

bool outputState = false;
unsigned long lastToggle = 0;
unsigned long lastRead   = 0;

void setOutput(bool high) {
  digitalWrite(OUTPUT_PIN, high ? HIGH : LOW);
  // A LED kövesse a kimenet szintjét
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

  // ADC felbontás: 12 bit (0-4095)
  analogReadResolution(12);
  // 0-3,3 V körüli mérési tartomány
  analogSetPinAttenuation(ADC_PIN, ADC_11db);

  setOutput(outputState);
}

void loop() {
  unsigned long now = millis();

  // Kimenet váltása 2 másodpercenként
  if (now - lastToggle >= TOGGLE_INTERVAL_MS) {
    lastToggle = now;
    outputState = !outputState;
    setOutput(outputState);
  }

  // ADC olvasás és kiírás
  if (now - lastRead >= READ_INTERVAL_MS) {
    lastRead = now;

    int rawValue = analogRead(ADC_PIN);
    int millivolts = analogReadMilliVolts(ADC_PIN);

    Serial.printf("ADC nyers = %d | Feszultseg = %d mV (%.3f V) | Kimenet = %s\n",
                  rawValue,
                  millivolts,
                  millivolts / 1000.0,
                  outputState ? "MAGAS" : "ALACSONY");
  }
}
