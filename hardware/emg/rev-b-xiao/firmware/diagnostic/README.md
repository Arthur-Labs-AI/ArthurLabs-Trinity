# Rev B USB bench diagnostic

For the headerless XIAO ESP32-S3 on the Rev B carrier. This firmware is deliberately
USB-only: GPIO4 / AFE_EN_REQ stays low; GPIO43 is input-only; no UART0 console,
SPI activity, reset pulses to the ADS131M04, RF activity, or battery charging configuration.
It does not bypass the hardware USB inhibit, burn eFuses, or erase the entire flash.

## What this checks

- ESP32 identity, flash/PSRAM sizes and a 16 KiB PSRAM read/write pattern.
  The `psram_bytes` field is Arduino's allocatable PSRAM heap total, which is
  slightly smaller than the nominal chip capacity because of allocator overhead.
- USB_PRESENT on GPIO43 and an approximate VBAT reading on GPIO1 (1M/1M divider).
- Signed 24-bit limits, CRC-16/CCITT-FALSE known-answer vector, good-frame acceptance
  and deliberate corruption rejection.
- 1000 software-generated, four-channel, 18-byte ADC-format frames at a target
  1 kHz cadence. All frames are decoded on the ESP; only every 25th sample is sent
  over USB. Synthetic counts are demonstrative, not measured electrode voltages.

**This does not test the physical ADS131M04, SPI solder joints, DRDY/clock,
analog rails, BAT+ post, electrode inputs, or usable ADC resolution.** A passing
24-bit parser is not evidence of 24-bit effective resolution.

## Build, flash and check

From this directory:

```sh
uv tool run --from platformio pio run
uv tool run --from platformio pio run --target upload --upload-port /dev/cu.usbmodem101
uv run --with pyserial python verify.py --port /dev/cu.usbmodem101
```

USB serial commands, one per line at 115200 baud: `status`, `selftest`, `sim`,
`stop`, `adc-test`. The last reports BLOCKED, never a fake hardware pass.
The host checker stores the captured JSON messages in ignored `local/verification.json`.
Build outputs and the original full 8 MiB flash backup are ignored, in `.pio/` and `local/`.
Back up the original before any first upload; restore only to this same physical module.

## Real converter test still needed

No electrodes are necessary for the ADC's internal shorted-input and positive/negative
DC test modes (nominal ±2/15 full scale). Those need working AVDD, DVDD and CLKIN.
Rev B inhibits AVDD when USB is attached, and the analog LDO input is supplied by
VBAT, not directly by USB. With no battery or suitable bench supply, real conversion
testing is unavailable. This firmware intentionally contains no real-ADC driver or
automatic battery-mode enable. A later battery-powered diagnostic must check rails,
ID/register readback, DRDY timing, output CRC and all four channels before claiming success.

Sources: [Rev B interface](../../../REVB_INTERFACE_SPEC.md),
[firmware connectivity audit](../../../REVB_FIRMWARE_CONNECTIVITY_AUDIT.md),
[TI ADS131M04 datasheet](https://www.ti.com/lit/ds/symlink/ads131m04.pdf),
[PlatformIO XIAO board](https://docs.platformio.org/en/latest/boards/espressif32/seeed_xiao_esp32s3.html).
