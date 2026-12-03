#include <Arduino.h>
#include <esp_heap_caps.h>
#include <math.h>

// USB-only bench diagnostic. Never enable the AFE or clock the unpowered ADC.
constexpr int VBAT_PIN = 1, DRDY_PIN = 2, RESET_PIN = 3;
constexpr int AFE_PIN = 4, USB_PIN = 43, CS_PIN = 44;
constexpr int SCLK_PIN = 7, MISO_PIN = 8, MOSI_PIN = 9;
constexpr uint32_t FRAME_COUNT = 1000;
bool simulation = false;
uint32_t count = 0, nextSample = 0, simStart = 0, crcErrors = 0;
int32_t minima[4], maxima[4];
String command;

uint16_t crc16(const uint8_t *p, size_t n) {
  uint16_t crc = 0xffff;
  while (n--) {
    crc ^= uint16_t(*p++) << 8;
    for (int i = 0; i < 8; ++i)
      crc = (crc & 0x8000) ? (crc << 1) ^ 0x1021 : crc << 1;
  }
  return crc;
}
void encode24(int32_t value, uint8_t *p) {
  uint32_t u = uint32_t(value);
  p[0] = u >> 16; p[1] = u >> 8; p[2] = u;
}
int32_t decode24(const uint8_t *p) {
  uint32_t u = (uint32_t(p[0]) << 16) | (uint32_t(p[1]) << 8) | p[2];
  return (u & 0x800000) ? int32_t(u) - 0x1000000 : int32_t(u);
}
bool frameCrcOK(const uint8_t *p) {
  return crc16(p, 15) == ((uint16_t(p[15]) << 8) | p[16]) && p[17] == 0;
}
void selfTest() {
  const int32_t vectors[] = {-8388608, -8388607, -1, 0, 1, 8388606, 8388607};
  bool signedOK = true;
  uint8_t b[3];
  for (int32_t v : vectors) {
    encode24(v, b);
    signedOK &= decode24(b) == v;
  }
  // Independent CRC-16/CCITT-FALSE known-answer vector.
  bool crcOK = crc16(reinterpret_cast<const uint8_t *>("123456789"), 9) == 0x29b1;
  uint8_t f[18] = {};
  encode24(-8388608, f + 3);
  uint16_t c = crc16(f, 15); f[15] = c >> 8; f[16] = c;
  bool goodFrame = frameCrcOK(f);
  f[4] ^= 0x01;
  bool rejectsCorruption = !frameCrcOK(f);
  uint8_t *ram = static_cast<uint8_t *>(heap_caps_malloc(16384, MALLOC_CAP_SPIRAM | MALLOC_CAP_8BIT));
  bool ramOK = ram != nullptr;
  if (ram) {
    for (size_t i = 0; i < 16384; ++i) ram[i] = uint8_t((i * 37) ^ (i >> 8));
    for (size_t i = 0; i < 16384; ++i) ramOK &= ram[i] == uint8_t((i * 37) ^ (i >> 8));
    free(ram);
  }
  Serial.printf("{\"type\":\"selftest\",\"source\":\"SOFTWARE_ONLY\",\"signed24\":%s,\"crc_known_vector\":%s,\"valid_frame\":%s,\"corrupt_frame_rejected\":%s,\"psram_16k\":%s,\"real_adc_tested\":false}\n",
    signedOK ? "true" : "false", crcOK ? "true" : "false", goodFrame ? "true" : "false",
    rejectsCorruption ? "true" : "false", ramOK ? "true" : "false");
}
void status() {
  uint32_t mv = 0;
  for (int i = 0; i < 32; ++i) mv += analogReadMilliVolts(VBAT_PIN);
  // 1M/1M divider: approximate only, uncalibrated board measurement.
  mv = (mv / 32) * 2;
  Serial.printf("{\"type\":\"status\",\"firmware\":\"revb-usb-diag-0.1.0\",\"chip\":\"%s\",\"revision\":%u,\"flash_bytes\":%u,\"psram_bytes\":%u,\"usb_present_gpio\":%d,\"vbat_estimate_mv\":%u,\"afe_request\":false,\"adc_test\":\"BLOCKED_USB_ONLY_NO_AVDD\",\"uptime_ms\":%u}\n",
    ESP.getChipModel(), ESP.getChipRevision(), ESP.getFlashChipSize(), ESP.getPsramSize(),
    digitalRead(USB_PIN), mv, millis());
}
void startSimulation() {
  simulation = true; count = crcErrors = 0;
  for (int ch = 0; ch < 4; ++ch) { minima[ch] = 8388607; maxima[ch] = -8388608; }
  simStart = nextSample = micros();
  Serial.println("{\"type\":\"sim_start\",\"source\":\"SIMULATED\",\"samples\":1000,\"channels\":4,\"target_rate_hz\":1000,\"word_bits\":24,\"frame_bytes\":18,\"real_adc_tested\":false}");
}
void sampleSimulation() {
  if (!simulation || int32_t(micros() - nextSample) < 0) return;
  nextSample += 1000;
  uint8_t frame[18] = {}; // response + four 24-bit words + padded CRC word
  frame[0] = 0x01; frame[1] = 0x0f;
  for (int ch = 0; ch < 4; ++ch) {
    const double seconds = count / 1000.0;
    const double envelope = 0.25 + 0.75 * pow(sin(PI * seconds), 2);
    int32_t value = int32_t(envelope * (300000 * sin(2 * PI * (73 + ch * 19) * seconds)
                                 + 80000 * sin(2 * PI * (167 + ch * 11) * seconds)));
    encode24(value, frame + 3 + ch * 3);
  }
  const uint16_t crc = crc16(frame, 15); frame[15] = crc >> 8; frame[16] = crc;
  if (!frameCrcOK(frame)) ++crcErrors;
  int32_t v[4];
  for (int ch = 0; ch < 4; ++ch) {
    v[ch] = decode24(frame + 3 + ch * 3);
    minima[ch] = min(minima[ch], v[ch]); maxima[ch] = max(maxima[ch], v[ch]);
  }
  // Decimated display only; all 1000 frames are generated and decoded on target.
  if (count % 25 == 0) {
    Serial.printf("{\"type\":\"sample\",\"source\":\"SIMULATED\",\"index\":%u,\"counts\":[%ld,%ld,%ld,%ld]}\n",
                  count, long(v[0]), long(v[1]), long(v[2]), long(v[3]));
  }
  if (++count == FRAME_COUNT) {
    simulation = false;
    Serial.printf("{\"type\":\"sim_done\",\"source\":\"SIMULATED\",\"frames\":%u,\"crc_errors\":%u,\"elapsed_us\":%u,\"min\":[%ld,%ld,%ld,%ld],\"max\":[%ld,%ld,%ld,%ld],\"real_adc_tested\":false}\n",
      count, crcErrors, micros() - simStart, long(minima[0]), long(minima[1]), long(minima[2]), long(minima[3]),
      long(maxima[0]), long(maxima[1]), long(maxima[2]), long(maxima[3]));
  }
}
void setup() {
  // Safe levels before enabling output drivers. GPIO43 remains sense-only.
  digitalWrite(AFE_PIN, LOW); pinMode(AFE_PIN, OUTPUT);
  digitalWrite(CS_PIN, HIGH); pinMode(CS_PIN, OUTPUT);
  pinMode(USB_PIN, INPUT); pinMode(DRDY_PIN, INPUT);
  pinMode(RESET_PIN, INPUT); pinMode(SCLK_PIN, INPUT);
  pinMode(MOSI_PIN, INPUT); pinMode(MISO_PIN, INPUT);
  pinMode(VBAT_PIN, INPUT); analogReadResolution(12); analogSetPinAttenuation(VBAT_PIN, ADC_11db);
  Serial.begin(115200); // Hardware USB-Serial/JTAG, never Serial0/UART0.
  delay(800); status(); selfTest();
}
void loop() {
  digitalWrite(AFE_PIN, LOW);
  while (Serial.available()) {
    char ch = Serial.read();
    if (ch == '\n') {
      command.trim();
      if (command == "status") status();
      else if (command == "selftest") selfTest();
      else if (command == "sim") startSimulation();
      else if (command == "stop") { simulation = false; Serial.println("{\"type\":\"stopped\"}"); }
      else if (command == "adc-test") Serial.println("{\"type\":\"adc_test\",\"result\":\"BLOCKED\",\"reason\":\"USB interlock disables AVDD; battery or suitable bench setup required\",\"real_adc_tested\":false}");
      else Serial.println("{\"type\":\"help\",\"commands\":[\"status\",\"selftest\",\"sim\",\"stop\",\"adc-test\"]}");
      command = "";
    } else if (ch != '\r' && command.length() < 64) command += ch;
  }
  sampleSimulation();
  delay(0);
}
