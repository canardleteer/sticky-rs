# Official docs and firmware catalog

Seeed’s **Playground** is a website catalog of whole-image firmware for this
product. Flashing an entry **replaces** whatever is on the board. There is no
on-device app sandbox. The public git backing store is the
[Playground registry](https://github.com/Seeed-Projects/reterminal-sticky-playground-registry).

This page is a map, not a pinout. Pins and rails stay in the other reference
files. Do not copy pin numbers from reTerminal **E-series** wiki pages.

## Official documentation

Seeed states these pages are still being written. When they disagree with
observed silicon or other sources, name both sides
([sources.md](sources.md)); the skill user weighs them.

| Page | URL |
| --- | --- |
| Support hub | https://www.seeedstudio.com/sticky/docs/ |
| Quick start | https://www.seeedstudio.com/sticky/docs/en/quick-start/ — appearance diagram vendored as [resources/enclosure/appearance_en.png](../resources/enclosure/appearance_en.png); layout: [enclosure.md](enclosure.md) |
| Release notes | https://www.seeedstudio.com/sticky/docs/en/quick-start/release-notes |
| Hardware overview | https://www.seeedstudio.com/sticky/docs/en/device-guide/hardware-overview/ |
| ESP-IDF basics | https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-basics/ — demo zip download buttons; project tree |
| Pages and peripherals | https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-pages/ — official bus-sharing, SD-then-panel, GPIO0 SPI trap, GPIO9 as “charging”/VBUS. Walks the dashboard zip |
| Display refresh and low power | https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-refresh/ — official gray4 / mono / partial, panel-wide comparison frame, AI-hold deep sleep, GPIO4 `ext1` |
| Playground (flash catalog) | https://www.seeedstudio.com/sticky/playground/ |
| Playground: CrossPoint Reader | https://www.seeedstudio.com/sticky/docs/en/playground-docs/crosspoint-reader/ |
| Playground: OpenDisplay | https://www.seeedstudio.com/sticky/docs/en/playground-docs/opendisplay/ — firmware is [OpenDisplay/Firmware](https://github.com/OpenDisplay/Firmware), not the Seeed registry |
| Playground: ESPHome | https://www.seeedstudio.com/sticky/docs/en/playground-docs/esphome/ — YAML generator; driver is [esphome `epaper_spi` SSD1677](https://github.com/esphome/esphome) |
| Playground: TRMNL | https://www.seeedstudio.com/sticky/docs/en/playground-docs/trmnl/ — registry firmware-only → [usetrmnl/trmnl-firmware](https://github.com/usetrmnl/trmnl-firmware) `env:seeed_sticky` |
| Product marketing | https://www.seeedstudio.com/sticky/ |
| Store listing | https://www.seeedstudio.com/reTerminal-Sticky-p-6861.html |

Hardware Overview Resources publishes the board schematic, identified as
`seeed-sticky-schematic` in the [datasheet catalog](../resources/datasheets.md).
Use it for official nets and orderable part numbers. The Resources list also
publishes a vendor-hosted
[case STL](https://files.seeedstudio.com/wiki/reterminal_sticky/res/sticky_case_simple.stl)
(Faulince Huang) plus third-party stand / wallet links. The Hardware Overview
pin tables omit latch 45/46, `/CE` 39, STAT 40, GPIO9, SD EN/DET, and mic EN;
the official demo `pin_config.h` is the fuller published pin list
([cpp-platformio.md](cpp-platformio.md#official-esp-idf-demos)).

## Firmware you can actually run

| Firmware | Kind | Notes |
| --- | --- | --- |
| Factory `reterminal_template` | Stock image (measured) | Dual-OTA LittleFS, 160 MHz, Winbond DIO. Use the internal board name `reterminal_e1005` when looking for Sticky-specific sources. Restore the target unit's own dump. [Factory image evidence](measure.md#factory-uart-log) |
| `reTerminal_Sticky_Bunny` | Community ESP-IDF / PlatformIO | [limengdu/reTerminal_Sticky_Bunny](https://github.com/limengdu/reTerminal_Sticky_Bunny). Same `seeed_epaper` OTP SSD1677 as stock (no 0x32). Latch on a physical unit, 10 MHz SPI, display/touch, IMU, sleep. [cpp-platformio.md](cpp-platformio.md) |
| ESPHome `seeed-reterminal-sticky` | YAML / Playground | Playground generates YAML using ESPHome's SSD1677 `epaper_spi` driver in mono mode. The [ESPHome recipe](cpp-platformio.md#esphome) covers sensor and wake wiring. Compare its orientation with the [measured panel map](display.md#orientation-on-a-physical-unit). |
| Official `Sticky_dashboard_demo` / `Sticky_peripheral_demo` | Vendor ESP-IDF archives | Published on the [ESP-IDF basics](https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-basics/) page. [Dashboard zip](https://files.seeedstudio.com/wiki/reterminal_sticky/res/Sticky_dashboard_demo.zip) SHA-256 `f52918c42411f73375db1125b4c5ee0fc8691d8b8523c26d3c8aab7e8a256101`. [Peripheral zip](https://files.seeedstudio.com/wiki/reterminal_sticky/res/Sticky_peripheral_demo.zip) SHA-256 `2872c5c10629e8eff55f8c3c1c6a6026dd511bd313f04385b1fae4cb0a49d7cc`. Official `pin_config.h`, latch, OTP `seeed_epaper`, charger enable. Use these as evidence of vendor sequencing. [cpp-platformio.md](cpp-platformio.md#official-esp-idf-demos). |
| FreeInk `STICKY` / CrossPoint | Compiled board profile | Wiring intent for mic/SHT40/GPIO40; GPIO39 left undriven (prefer over official-demo / Bunny boot-enable for default debug images). Default 40 MHz SPI and `n16r8` 16 MB limits are wrong for this flash. MCU gray LUT is **not** factory data. |
| Playground `sticky-2048` | Community ESP-IDF in the registry | [Lukilyy/reterminal-sticky-2048-eink-game](https://github.com/Lukilyy/reterminal-sticky-2048-eink-game). **In-tree source** in the [Seeed Playground registry](https://github.com/Seeed-Projects/reterminal-sticky-playground-registry) at `integrations/sticky-2048/source/`. Buildable `seeed_epaper` OTP reference. Portrait 270° + `mirror_x` is an **app** choice. GPIO7 appears as `PIN_BFG_INT` there. |
| OpenDisplay | Partner firmware (not in registry) | [OpenDisplay/Firmware](https://github.com/OpenDisplay/Firmware), GPL-3.0. Toolbox preset `reterminal-sticky` / panel **GDEM0397T81P** via bb_epaper EP397. OTP, but gray4 uses `0x1A = 0x5A` (one byte) and partial `0x22 = 0xFC`. GT911 default `0x5D` — probe `0x14` first. |
| TRMNL | Partner, registry firmware-only | [usetrmnl/trmnl-firmware](https://github.com/usetrmnl/trmnl-firmware) `env:seeed_sticky`. Same bb_epaper EP397 path as OpenDisplay. Env uses `esp32s3_n16r8` on a **32 MB** part and SPI 8 MHz. Playground docs say erase-from-0 — that destroys factory NVS. |
| Lotus | Community, registry firmware-only | [inkOne/sticky-lotus](https://github.com/inkOne/sticky-lotus). Custom SSD1677 driver (not `seeed_epaper`): OTP, partial `0xFC`, writes 0x21, sleep `0x01` (a no-op for deep sleep). Independent note that activation is panel-wide. |
| Other Playground cards | Partner / community | CrossInk, Sticky Arcade, Followup, etc. Read each project’s pins before copying them. |

Use the official CDN zips for vendor sequencing and the
[Sticky pin map](pin-map.md) for wiring. The E-series uses a different
board layout.

## Native ESP-IDF (no Playground)

Bare skeleton (latch, 32 MB, octal PSRAM, UART0, SPI GPIO0 trap) for reading
vendor C++ trees: [cpp-platformio.md](cpp-platformio.md#bare-esp-idf-skeleton).
This repository does not add an IDF project and does not flash with
`idf.py` / PlatformIO.

## External skill

[varo6/reTerminal-sticky-skill](https://github.com/varo6/reTerminal-sticky-skill)
and the Seeed/registry/2048 sources it distilled:
[external.md](../resources/external.md).
