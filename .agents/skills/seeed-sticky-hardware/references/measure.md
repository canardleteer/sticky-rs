# Measure silicon on a Sticky

Observed hardware on a **real reTerminal Sticky** outranks SDK pin sheets,
DevKit board JSON, and compiled profiles that were never run on this
product. Layers and conflicts: [sources.md](sources.md). The skill user
weighs disagreements.

This page summarizes observed behavior. Use the subsystem references for
pin assignments, sensor configuration, and display geometry. Keep MACs,
serials, NVS, and flash images out of shared docs.

Consuming projects supply their own host capture tools. Do not open a port
unless a human asked.

Vendor C++ trees are wiring evidence in [cpp-platformio.md](cpp-platformio.md).

## Find the UART

USB-C debug is a WCH CH343P CDC-ACM bridge (`1a86:55d3`, QinHeng “USB Single
Serial”), not Espressif USB-Serial/JTAG.

Prefer a stable by-id node (ACM numbers move). udev names this product's
QinHeng node with an **underscore** before the USB serial:

```text
/dev/serial/by-id/usb-1a86_USB_Single_Serial_<SERIAL>-if00
```

The host user needs `dialout` (or equivalent). Ignore other CDC devices on
the same machine.

ROM-download DTR/RTS into the stub, then a hard-reset, is expected for
board-info and flash I/O. The board stays powered if USB and the power latch
are up. E-paper keeps the last frame while the ROM stub holds the CPU (a
frozen loading bar on the panel is not a hung MCU).

QinHeng is not an Espressif VID. Bare Espressif port lists often print
“no known ports” without `--list-all-ports`:

```shell
espflash list-ports --list-all-ports --skip-update-check
probe-rs list   # expected: no probes on this connector
```

Prefer a consuming project’s QinHeng inventory over that fallback when it
already answers.

## Confirmed live

These observations apply to the tested hardware and conditions. Use the
subsystem references for the operational setup and the
[source conflicts](sources.md#conflicts) for unresolved discrepancies.

| Item | Observation |
| --- | --- |
| USB-C UART | QinHeng CH343P `1a86:55d3`, product “USB Single Serial”, bound to `cdc_acm`. Use the by-id pattern above. |
| Chip and memory | ESP32-S3 QFN56 rev v0.2, 40 MHz crystal, 8 MB embedded PSRAM `AP_3v3`, and 32 MB quad 3.3 V flash (JEDEC `ef 4019`). ROM board-info omits PSRAM. |
| Security | Secure boot and flash encryption were off on the tested unit. Verify the flags on the target unit before a write that requires known-disabled security. |
| Factory UART | `serial_number` prints about 4.5–6.5 s after an EN/RTS pulse into run mode. Opening the ACM node alone does not reprint it. Keep the value private. |
| Factory flash | A replacement app booted at `0x90000` through the factory ESP-IDF bootloader. Restoring that unit's stock app0 produced a full-flash comparison that matched its original. |
| UART and keys | Top, middle, and bottom right-edge keys report `btn 4`, `btn 5`, and `btn 6`. Both firmware images produced idle captures accepted by `vet-idle-log` with the charger parked. |
| GT911 contact report | INT low during reset selects `0x5D`. The Embassy register poll reported five concurrent contacts with `st=0x85`. With INT high, `0x14` ACKed but status stayed `0x00` and the simple-debug operator contact step timed out. [Touch bring-up](touch.md#on-a-physical-unit-embassy-debug) |
| Touch mapping | Raw 480×800 samples map to the observed 800×480 glass corners. The visible START control responds to framebuffer hit testing. [Coordinate transform](touch.md#coordinate-transform-on-a-physical-unit) |
| Display holds | Splash text was readable in all four in-plane poses using the hold map and landscape mirror. [Orientation](display.md#orientation-on-a-physical-unit) |
| Panel SPI | Refresh was clean at 10 and 20 MHz with the card inserted, SD CS high, and its rail off. The board default remains 10 MHz. |
| SD read-only | The `sd` diagnostic initialized an SDHC card at 400 kHz and read status at 10 and 20 MHz. FAT root enumeration and a bounded read-only file read succeeded. [MicroSD](input-storage.md#microsd-spi-shared-with-epd) |
| Radio | Wi-Fi and BLE scans ran together. BlueZ Connect completed DisplayOnly SMP. A SoftAP client joined, received DHCP, and read the status JSON. [Radio evidence](pin-map.md#on-a-physical-unit-embassy-debug-radio-feature) |
| Charger | With USB present, STAT followed the attended `/CE` pulse and returned high after disabled parking. The gauge readings do not establish charge-current calibration. [Open charge measurements](../resources/not-yet-confirmed.md#nyc-charge-stat) |
| Deep sleep | GPIO6 ANY_LOW woke a diagnostic image with its latch asserted and CH343 enumerated. The image restored the selected page after the wake hold and re-slept on early release. [Wake policies](power-and-sleep.md) |

ROM board-info omits PSRAM. Trust the PSRAM / JEDEC row above rather than a
second `esptool flash-id` run. `esptool flash-id` also listed dual-core +
LP core and a **240 MHz** chip capability; that is not the factory app clock
(UART has logged **160 MHz**).

## Factory UART log

After a hard-reset, 115200 on UART0. Sample a few seconds (the HMI loading
bar may not finish). Look for:

- CPU frequency, IDF version, project name / app version
- `spi_flash: detected chip` and `flash io:`
- `esp_psram:` heap size and SRAM test
- `board: init … result=ok` lines (which blocks ACK)
- `power_en_lock` / “power latched inside”

The observed factory image is `reterminal_template` 1.1.0, ESP-IDF
`v5.4-dirty`, PROD. It runs at 160 MHz with Winbond DIO. Its boot log
reports about 5 MiB of PSRAM added to the heap, instructions mapped into
SPIRAM, and 256 KiB of internal memory reserved for DMA.

HAL blocks that have ACK’d `result=ok` on a Sticky:

button_up, button_down, button_ok, `power_en_lock`, buzzer, spi, display,
sensor_i2c, touch_i2c, touch, battery_gauge, rtc, environment_sensor, imu,
battery_charge_input, microphone, sd_card, sd_hotplug_monitor.

That proves those peripherals exist. It is not a GPIO map. NVS keys
(timezone, language, bind state, sleep intervals) are per-device settings.

## Partition table

Factory layout seen on hardware (32 MiB, table at `0x8000`, bootloader at
`0x0`):

| Name | Type | Offset | Size |
| --- | --- | --- | --- |
| nvs | nvs | `0x9000` | `0x7d000` (500 KiB) |
| otadata | ota | `0x86000` | `0x2000` |
| phy_init | phy | `0x88000` | `0x1000` |
| app0 | ota_0 | `0x90000` | `0x600000` (6 MiB) |
| app1 | ota_1 | `0x690000` | `0x600000` (6 MiB) |
| sys_storage | littlefs `0x83` | `0xc90000` | `0x930000` |
| usr_storage | littlefs `0x83` | `0x15c0000` | `0xa00000` |
| coredump | coredump | `0x1fc0000` | `0x40000` |

Read `otadata` to see which slot is active. `app_desc` in the active app
gives project name, version, and IDF version. Do not commit those ELF hashes
or copy another unit’s NVS. A matching original dump may keep
`partitions.csv` next to the image (keep that tree out of git).

### What NVS holds (never erase it)

The `nvs` partition at `0x9000` is **not** regenerable by you. It carries:

- **Wi-Fi RF calibration** (`nvs.net80211` calibration data, calibration MAC,
  calibration version) written during factory test
- **Device identity** — serial number, provisioning UUID, client id
- **Persisted gauge state**, including a saved Full Charge Capacity the app
  restores into the BQ27220 at boot
- Per-device settings (timezone, language, bind state, sleep intervals)

Consequences, in order of how much they will ruin your evening:

1. No `erase-flash` / `erase_flash`, no full-chip erase, no writes below
   `0x90000`. Radio performance after losing calibration is not something you
   can re-derive with hobby tools.
2. The only restore is a full-chip image of **that same unit**, taken before
   the damage. Take that backup before your first write.
3. Secure boot and flash encryption have been seen **off**, so a restore needs
   no key material — but that also means nothing stops a careless erase.

Keep replacement firmware inside factory `app0` and leave the data
partitions alone.

## Stock firmware image inspection

Static reads of a stock image you already have on disk are host-only work: no
port, no reset, no device. They answer *how vendor firmware drives this board*
where UART logs only prove a block ACK’d.

Useful, in rough order of yield:

- **Board init order and names** — the `board: init …` sequence, plus HAL pin
  macro identifiers (`HAL_EPD_*`, `HAL_SD_*`, `HAL_PWRIN_VOLT`, `HAL_SD_DET`),
  which show which nets the vendor owns and how they are grouped.
- **Driver API shape** — exported symbol and log-format strings reveal the
  panel, touch, and gauge call sequences, including operations a datasheet
  lists but firmware never uses.
- **Interrupt and wake wiring** — which pins get ISRs, which are armed as
  `ext1` wake sources, and which levels are held across sleep.
- **Device configuration sequences** — for example the gauge’s
  unseal / CFGUPDATE / verify / seal path, which tells you what the vendor
  considered necessary and therefore what is risky.

Limits, and they matter:

- Use the firmware to identify intent and sequencing. Use schematic Rev 01
  for the GPIO9 divider on `PWR_IN_VOLT` and a meter for the pin voltage.
  [Source precedence](../SKILL.md#authority)
- Vendor binaries are **not a source of bytes**. Do not lift LUTs, calibration
  tables, or code out of a stock image into your own project; they are
  copyrighted. Port from a licensed source instead.
- Per-unit data (MAC, serial, UUID, NVS blobs, calibration) stays on the unit.
  Record derived facts as "stock firmware does X", with no path, filename, or
  unit identifier.

## Full-flash backup

A single `espflash read-flash 0x0 0x2000000` at 1.5 Mbaud can buffer the
entire 32 MiB in RAM and **never create the output file**. Do not run that.
Chunk 32 × 1 MiB at 921600 (~14 s/MiB, ~8 min). Restore factory `app0` is
write-bin of that unit’s `app0` at `0x90000` (confirmed: stock app booted,
confirm matched). A full-image restore is write-bin at offset `0x0` of a
32 MiB image **from that same unit**. Do not flash someone else’s dump.
Never `erase-flash`.

## Re-measuring PSRAM, JEDEC, and security (human-asked only)

ROM board-info omits PSRAM. The product-class values are already in
[Confirmed live](#confirmed-live). If a human asked to re-measure those
fields on the unit in hand:

```shell
esptool --chip esp32s3 --port "$PORT" flash-id
esptool --chip esp32s3 --port "$PORT" get-security-info
```

(`esptool` 5.x uses hyphens: `flash-id`. Older `esptool.py flash_id` is the
same report.) Do not run them while another tool holds the UART. Station and
BLE MACs and any `serial_number` in factory logs are **per-device**. Keep
them out of the skill and out of committed notes.

## What this method does not give you

GPIO pinout, SPI clock, BUSY polarity, GT911 address/transform, IMU axes,
charger GPIO polarity, or other firmware’s partition tables. Measure those
from pin maps / bring-up on a physical unit, not from ROM `board-info`.
