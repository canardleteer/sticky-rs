# Not yet confirmed

Measurement backlog for this product. **Closed items leave this file**; the
fact goes into the matching `references/` page. Do not grow a confirmed-history
section here.

Schematic Rev 01 closed GPIO7, GPIO9, GPIO40, GPIO43/44, SD detect, RTC
INT, SHT40 package, buzzer PN, USB-C PD, and the public schematic URL.
Those facts live in the subsystem pages and
[datasheets.md](datasheets.md#verified-against-the-schematic).

Do not record another person’s MAC, serial, NVS, or flash image. UART
geometry: [measure.md](../references/measure.md).

Companion skill and its upstreams: [external.md](external.md).

The [NYK divergences](#nyk-divergences) track differences between current
upstream sources and sticky-rs that need a compatibility check or a bench
measurement.

## How to close an item

1. Run the recipe (or read a schematic net that answers it).
2. Write the result into the **Write the answer** target.
3. Delete the row and the recipe section from this file.

Status is only `open`. If blocked on tools, say so in the recipe, do not add
a second status column.

## Index

| ID | Topic | Write the answer |
| --- | --- | --- |
| [nyc-gpio46-pulse](#nyc-gpio46-pulse) | GPIO46 pulse vs hold-high | [power-and-sleep.md](../references/power-and-sleep.md) |
| [nyc-latch-deadline](#nyc-latch-deadline) | Max delay from reset to latch | [power-and-sleep.md](../references/power-and-sleep.md) |
| [nyc-sleep-current](#nyc-sleep-current) | Deep-sleep current | [power-and-sleep.md](../references/power-and-sleep.md) |
| [nyc-gauge-profile](#nyc-gauge-profile) | BQ27220 CEDV values and chemistry on a factory unit | [sensors.md](../references/sensors.md) |
| [nyc-mic-pdm](#nyc-mic-pdm) | PDM high-fidelity rate / slot / hole | [sensors.md](../references/sensors.md) |
| [nyc-panel-glass](#nyc-panel-glass) | Official glass PN (candidate sheet on file) | [display.md](../references/display.md) |
| [nyc-esphome-orient](#nyc-esphome-orient) | ESPHome `mirror_x` vs 180° confirmed on a physical unit | [display.md](../references/display.md) |
| [nyc-charge-stat](#nyc-charge-stat) | Charge-to-done and gauge current scale | [power-and-sleep.md](../references/power-and-sleep.md) |
| [nyc-gpio7-edge](#nyc-gpio7-edge) | GPIO7 edges with IMU or gauge armed | [sensors.md](../references/sensors.md) |
| [nyk-ssd2677-panel](#nyk-ssd2677-panel) | Qualify the updated controller on Sticky SKU `100056818` | [Display](../references/display.md) |
| [nyk-target-refresh](#nyk-target-refresh) | Verify Targets monochrome partial updates on an SSD1677 Sticky | [Display](../references/display.md) |
| [nyk-shared-spi](#nyk-shared-spi) | Compare mounted-card arbitration with Seeed's unmount-before-paint policy | [Storage](../../../../docs/storage.md) |
| [nyk-deep-sleep](#nyk-deep-sleep) | Compare the panel rail and wake key in deep sleep | [Power and sleep](../references/power-and-sleep.md) |
| [nyk-rtc-initialization](#nyk-rtc-initialization) | Handle RTC integrity after battery loss | [Sensors](../references/sensors.md) |
| [nyk-opendisplay-battery](#nyk-opendisplay-battery) | Verify the OpenDisplay power preset against the fitted battery | [Power and sleep](../references/power-and-sleep.md) |
| [nyk-espflash-download-reset](#nyk-espflash-download-reset) | Check the upstream change to post-flash reset | [Rust host tools](../../sticky-rs/references/rust.md) |
| [nyc-buzzer-spl](#nyc-buzzer-spl) | Buzzer resonance / SPL | [input-storage.md](../references/input-storage.md) |

Software knobs (CPU 160 vs 240 MHz, flash DIO vs QIO, partition tables, SKU
`p-6861` vs `p-6398`, simple-debug still on the INT-high GT911 dance)
are not listed. Those are firmware choices, not open nets. Do not add a
row that asks anyone to invent the deleted GT911 register map.

## Recipes

### nyc-gpio46-pulse

This skill, official `Sticky_dashboard_demo`, ESPHome, and Bunny:
**GPIO45 and GPIO46 stay high**. The official zip never pulses GPIO46.
Some third-party write-ups pulse GPIO46 (low→high→low) after raising
GPIO45.

- On battery, with USB unplugged after boot: compare hold-both-high vs the
  pulse sequence. Does the rail drop with either recipe?
- Confirmed when pulse is either equivalent, required, or harmful.

### nyc-latch-deadline

Maximum legal time from chip reset to asserting the latch is unpublished.

- Cold boot on battery, vary delay before driving 45/46 high, note the last
  delay that still stays powered.
- Confirmed with a measured upper bound (and that bring-up still does it
  first).

### nyc-sleep-current

Deep-sleep current with latch held and peripheral rails off is unmeasured.

- Current meter in the battery path (not USB) after the sleep rail table in
  [power-and-sleep.md](../references/power-and-sleep.md).
- Confirmed with a number and the rail recipe used.

### nyc-gauge-profile

Family and mechanism are settled: **CEDV**, with stock firmware maintaining
Full Charge Capacity through the CFGUPDATE path and persisting it off-chip
([sensors.md](../references/sensors.md)). What remains is the pack profile's
actual content on a factory unit.

- Read the CEDV core and thresholds plus design capacity from a factory board,
  and check whether SOC tracks a known discharge without any writes.
- Confirmed with the shipped values (or “OTP is empty and the app supplies
  them”) and the cell chemistry ID. Do not enter CFGUPDATE to answer this.

UART learning firmware read DeviceType `0x0220` plus standard-command V/I/SoC
while sitting on USB (`/CE` off). CEDV data-memory was not read (the in-repo
driver does not implement that block).

### nyc-mic-pdm

Pins 19/20/38 work on a physical unit (embassy-debug `--features mic`). Energy
jumps on a whistle. A GPIO48 1 kHz dump shows a ~16-sample period
(board / EMI, not the hole). A phone tone through the USB-C-edge hole,
dump with the buzzer off, shows a ~36–40-sample sine in the window
tail (left / 16 kHz). That is **not** high-fidelity confirmation.
Facts:
[sensors.md](../references/sensors.md#on-a-physical-unit-embassy-debug-mic-feature).
Schematic Rev 01 names **MSM261DDB020** and **TPS22916CYFPR** on
`PDM_EN`.

ESPHome firmware that has run on production Stickys
([sira-fiinikkusu/reterminal-sticky-voice-companion](https://github.com/sira-fiinikkusu/reterminal-sticky-voice-companion))
uses the same 16 kHz / left / GPIO19/20 recipe and documents that
deep-sleep wake remuxes those pins back to USB-Serial-JTAG until the
USB pad is disabled.

Still open: slot A/B, hole vs waveform polarity, rail settle time
after GPIO38 rises, and USB-Serial-JTAG pad reclaim after deep-sleep
wake (third-party notes say disable the pad before PDM RX).

- Note slot A vs B and which way the hole faces vs the waveform.
  Time GPIO38 high to first valid window. After a deep-sleep wake,
  confirm whether PDM works only once the USB pad is disabled.
  Confirmed with those at high fidelity.

### nyc-panel-glass

The earlier SSD1677 revision uses panel OTP over mono film in Seeed's
`seeed_epaper` and the measured stock firmware
([display.md](../references/display.md)). Schematic Rev 01 names analog
rails (VGH / VGL / VSH1 / VSH2 / VCOM / VPP / `EP_3V3`) but **no glass
PN**. Temperature-compensated waveform *sets* (beyond the one gray4
0x1A override) are still unpublished. Do not invent a four-gray MCU table
from a generic SSD1677 sheet.

**Hint (not a PN):** third-party sources converge on the Good Display
3.97" 800×480 SSD1677 T81 / T81P family. Use those strings to search a
marking or sheet. Do not treat any of them as this board's BOM line.

- OpenDisplay Toolbox / TRMNL bb_epaper label the Sticky panel
  **GDEM0397T81P** (EP397). Partner firmware claim. Their gray4 path
  uses a one-byte `0x1A = 0x5A` and data entry `0x11 = 0x01`, which
  Seeed does not. OpenDisplay Unified retains the GDEM0397T81P name.
  [EP397 preset](https://github.com/OpenDisplay/Firmware_Unified/blob/3.4.0/presets/simple_config/displays/ep397-800x480.yaml)
- Waveshare's 3.97" e-Paper HAT+ raw panel publishes the same
  mechanical numbers as that family (86.40 × 51.84 mm active, 96.62 ×
  56.24 × 0.92 mm outline, 0.108 mm pitch, 24-pin 0.5 mm FPC). The
  wiki does not print a Good Display SKU. Published refresh times
  (2.8 / 0.6 / 3.5 s, 0–40 °C) do not match Good Display's
  GDEY0397T81P sheet (1.5 / 0.3 / 3 s, 0–50 °C).
- Arduino [GxEPD2](https://github.com/ZinggJM/GxEPD2) class
  `GxEPD2_397_GDEM0397T81` is written for "SPI e-paper panels from
  Dalian Good Display and boards from Waveshare." The header names
  panel **GDEM0397T81** (no `P`) and links Good Display product
  [613](https://www.good-display.com/product/613.html), which today
  lists **GDEY0397T81P**. The driver is based on a Good Display demo,
  not a Seeed BOM. Picker comment: `FPC-7750`.

`GDEM` vs `GDEY` and the `P` suffix are different Good Display SKUs
(film / OTP / thickness). Do not collapse them.

**Datasheet (candidate, keep on file):** Good Display
**GDEY0397T81P** Rev 1.0 (2026-08-13). Not a confirmed Sticky part.
Do not add it to [datasheets.md](datasheets.md) until a marking or BOM
names this SKU.

- Product page: good-display.com/product/613.html
- CDN PDF (bare curl may 403; a browser `User-Agent` worked):
  `https://v4.cecdn.yun300.cn/100001_1909185148/GDEY0397T81P.pdf`
- Local cache (gitignored):
  `resources/datasheets/pdf/gdey0397t81p.pdf` and `md/gdey0397t81p.md`.
  If missing, copy the skill user's `~/Downloads/GDEY0397T81P.pdf`.
- SHA-256
  `e28ea298457108bb3431b8c4de065834f62390b6caf2dc58e216d134fe559dbc`

Desk check against schematic Rev 01
`J3` (24P top-contact): pins 2–4 / 8–24 match the sheet (GDR, RESE,
BS1, BUSY, RESET#, DC#, CS#, SCL, SDA, VCI, VSS, VDD, VPP, VSH1,
VGH, VSL, VGL, VCOM). Seeed names pin 5 **VSH2**; the sheet names it
**VDHR** (red-source leftover). That is the SSD1677 second source
rail, not a different connector. Sheet pin 19 is **VPP FOR TEST**;
Seeed brings it out to `TP17`. Pins 6–7 are NC on the sheet; Seeed
has `R66` 10 kΩ there.

Do **not** ask to inspect the FPC tail. It is not visible on an
assembled unit and will not be. Do **not** treat wall-clock BUSY as
a part-number proof. Do **not** send this sheet's MCU LUT, `0x32`,
or `0x03` / `0x04` / `0x2C` analog bytes. Command-table pages in
the PDF are images; do not invent opcodes from them. SSD1677 `0x2E`
can read a 10-byte User ID; that is not the waveform table and is
not a close.

The SSD1677 does not read the factory **waveform** table back over
SPI. Host UART/flash tools do not talk to the panel. Closing this
item is **not** “uncomment FreeInk after a bench run.”

Keep the candidate sheet on file. Close only with **official**
evidence that names this board's glass SKU (Seeed BOM, a schematic
that prints the PN, or a vendor doc for this product). Third-party
labels stay hints. Temperature-band which-set stays unpublished
until that same class of document says so. Still not a 105-byte
`0x32` table.

### nyc-esphome-orient

ESPHome preset: `mirror_x`, 10 MHz, no packed 180° rotate. Bunny on a
physical unit: `mirror_x` + 180° packed rotate.

- Draw a known corner using the ESPHome preset and check its orientation on
  glass on an identified SSD1677 unit. Use a verified app-only payload for
  `flash-app`. A merged Playground
  `.factory.bin` requires extracting and validating the application slice.

### nyc-charge-stat

GPIO40 is BQ25616 STAT. With USB present, STAT followed an attended `/CE`
pulse and returned high after disabled parking and settling. This confirms
the STAT transition. The reported gauge samples do not establish a credible
charge-current scale or charge-to-done behavior. Keep `/CE` parked in default
images.

### nyc-gpio7-edge

Schematic: GPIO7 is IMU INT1 and gauge GPOUT. Polled IMU on a physical unit
changed pose with **no** GPIO7 edges; interrupts were not armed. Leave
the pin an input. Do not enable both chips as push-pull.

- Arm **one** chip as open-drain. Tilt (IMU) or finish a charge (gauge
  GPOUT — only with [nyc-charge-stat](#nyc-charge-stat) parked after).
  Confirmed when GPIO7 edges match that source.

### nyc-buzzer-spl

GPIO48 PWM beeps on a physical unit. Embassy-debug `--features mic` already
heard the 1 kHz AI Voice tone on the PDM path (left slot, ~16-sample
period). That is enclosure / EMI coupling, not a calibrated SPL.

- Sweep a known PWM on GPIO48 and record on-board `mic rms=` /
  `peak=` (or a PCM dump) vs frequency. Confirmed with a relative
  resonance (which Hz peaked). Absolute dB SPL stays unmeasured
  unless someone later meters. Not a destroy-the-board row.

## NYK divergences

### nyk-ssd2677-panel

Seeed PCN `PCN20261111-001` names SSD2677 for the updated module. Both
variants use SKU `100056818`. The current Rust display task
uses `Ssd1677` and waits for active-high BUSY. Seeed's Git example selects
a controller-specific driver. The demo archive hashes identify the earlier
source used for the Rust sequence. The current dashboard supplies a sensor
temperature to the component and falls back to the controller sensor. The
SSD2677 driver uses that temperature to select the OTP waveform.
[Current dashboard source](https://github.com/Seeed-Projects/OSHW-reTerminal-Sticky/blob/53b67d8536bb187f5a456912ef1a6912155e01d3/examples/esp-idf/dashboard/main/devices/sticky_display.cpp)
[Seeed change notice](https://files.seeedstudio.com/wiki/reterminal_sticky/res/PCN-100056818_reTerminal_Sticky_v1.0.pdf)
[Current Seeed ESP-IDF guide](https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-basics/)

A contributor with an SSD2677-equipped Sticky needs to write and run the
qualification test. Confirm the panel revision from its markings or Seeed's
controller detection before choosing an image. Compare reset and BUSY
polarity with the SSD2677 datasheet and Seeed driver. Use the panel's
documented OTP path. Verify orientation, grayscale packing, the temperature
source, and BUSY completion through wake and sleep. Keep per-unit evidence
with the matching snapshot.
[Solomon SSD2677 datasheet, Waveshare copy](https://files.waveshare.com/wiki/common/SSD2677_1.0.pdf)

### nyk-target-refresh

Targets uses full monochrome to establish a frame, then sends the old
and new frames for OTP partial updates while the hold stays fixed. The Rust
path uses `0xFF` from Seeed's archived SSD1677 driver. The current dashboard
uses `0xFC` when the panel is awake and `0xFF` after standby. It also writes
`0x21` for partial refresh.
[Seeed display guide](https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-refresh/)
[Current SSD1677 driver](https://github.com/Seeed-Projects/OSHW-reTerminal-Sticky/blob/53b67d8536bb187f5a456912ef1a6912155e01d3/examples/esp-idf/components/seeed_epaper/driver/ssd1677.c#L175-L202)

On a first-generation physical Sticky held steady, the first disk taps
advanced the mark without a full-screen black flash. Verify the complete
dot and slide walk in all four holds, including visible corner hits. Run
three loops at a fixed hold and check for residual marks. The Embassy debug
image configures a full refresh on the next mark after 20 completed partial
updates. Check entry from gray4 and standby resume for a clean first frame.
If tracing, verify one activation and one completed BUSY pulse per accepted
mark.

### nyk-shared-spi

Seeed's Note example unmounts MicroSD after reading and then refreshes the
panel. Embassy storage leaves the volume mounted. Core 1 serializes card
and panel SPI2 transactions, and card work may continue during panel BUSY.
[Seeed peripheral guide](https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-pages/)
[Storage contract and evidence](../../../../docs/storage.md#physical-validation)

Trace both chip selects, SCLK and BUSY while the mounted volume is active.
Check the switch from card setup clock to panel clock and verify readback
through the storage procedure. Record the tested card and switching
conditions privately.

### nyk-deep-sleep

Seeed's dashboard keeps `EPD_EN` high for MCU deep sleep and wakes on the
AI button (GPIO4, EXT1). Embassy sends the panel sleep command, parks
`EPD_EN` low, and wakes on Page Up (GPIO5, EXT1). It paints Ferris before
sleep and requires the documented Page Up hold after wake. The dashboard
also requests standby after a quiet interval for modes that need it.
Embassy enters standby through Page Up.
[Seeed low-power guide](https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-refresh/)
[Embassy sleep path](../../../../firmware/embassy-debug/src/sleep.rs)

Measure the panel rail and settled current with the applicable panel
identified. Record retention of the last image, which key woke the MCU,
and whether the first frame completed BUSY after wake. Use the existing
[deep-sleep current recipe](#nyc-sleep-current) for measurement conditions.

### nyk-rtc-initialization

Seeed's dashboard seeds a readable but invalid RTC with a demo date.
Simple debug reads `VL_seconds` and reports the integrity flag without
setting the clock. [Seeed display and RTC guide](https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-refresh/)
[Simple debug RTC read](../../../../firmware/simple-debug/src/main.rs)

On a unit that reports an invalid RTC, record the integrity flag and check
whether seconds advance. Repeat after the clock is set through the stock
UI. Use that result to document when an application needs a valid time.

### nyk-opendisplay-battery

OpenDisplay Unified's Sticky preset selects `battery-650`. Seeed lists a
750 mAh pack for the Sticky. The preset is a software input. Confirm the
pack marking or BOM for the tested revision and check how that preset
feeds battery reporting. Use read-only gauge evidence.
[OpenDisplay board preset](https://github.com/OpenDisplay/Firmware_Unified/blob/3.4.0/presets/simple_config/boards/reterminal-sticky.yaml)
[Seeed hardware overview](https://www.seeedstudio.com/sticky/docs/en/device-guide/hardware-overview/)

### nyk-espflash-download-reset

The Sticky host lockfile resolves espflash 4.7.0. An upstream commit after
that release clears the software download flag before hard or watchdog
reset. The fix addresses firmware that entered ROM download over USB.
Sticky's host opens CH343 on UART0 and requests a hard reset after flash.
[Release](https://github.com/esp-rs/espflash/releases/tag/v4.7.0)
[Upstream change](https://github.com/esp-rs/espflash/commit/ae4a595098b2c4aa0dea840b678dd2853726d64b)

When evaluating the first release with the fix, compare app boot and CDC
reattach after the usual matched-snapshot app0 flash. Record whether the
original pin-strapped UART path ever leaves the board in download mode.
