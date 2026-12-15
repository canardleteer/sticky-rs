# Display (800×480, four levels)

## Panel variants

Seeed lists the SSD2677 as a module change for Sticky SKU `100056818`.
The official panel component identifies the controller before choosing the
driver. Its SSD2677 path uses active-low BUSY. The current Rust task uses
SSD1677 commands and active-high BUSY. The table and bring-up below cover
that SSD1677 path. Identify the fitted controller before applying the
sequence to another revision.
[Seeed change notice](https://files.seeedstudio.com/wiki/reterminal_sticky/res/PCN-100056818_reTerminal_Sticky_v1.0.pdf)
[Seeed panel drivers](https://github.com/Seeed-Projects/OSHW-reTerminal-Sticky/tree/53b67d8536bb187f5a456912ef1a6912155e01d3/examples/esp-idf/components/seeed_epaper/driver)
[SSD2677 qualification](../resources/not-yet-confirmed.md#nyk-ssd2677-panel)

## Panel

| Item | Value |
| --- | --- |
| Size | 3.97 inch, 235 ppi |
| Native resolution | **800 × 480** landscape |
| Film | **Mono** (black/white) E-Ink |
| Colors | Black/white, plus **4-level grayscale synthesized** by dual-plane writes with the panel OTP |
| Controller | SSD1677-compatible SPI |
| Power | GPIO47 `EPD_EN`, active high, ~100 ms settle |
| SPI | Shared bus, **10 MHz**, mode 0, CS GPIO15 |
| D/C | GPIO16 |
| RST | GPIO17, 10 ms low / 10 ms high works |
| BUSY | GPIO18, busy = **1** (timeouts of several seconds are normal). Edge-capable: stock firmware waits on a BUSY **interrupt**, not a spin loop |
| Frontlight | None |

SSD1677 serial clock max is 20 MHz. Clean refresh at 10 and 20 MHz was
observed with an inserted card held deselected and unpowered. Keep
`SPI_MAX_HZ` at 10 MHz. Card transfers start at or below 400 kHz.
[MicroSD bus and read-only evidence](input-storage.md#microsd-spi-shared-with-epd)

## Bring-up

1. Deselect MicroSD (CS high). Leave SD power parked (see
   [input-storage.md](input-storage.md)).
2. `EPD_EN` = 1, wait ~100 ms.
3. SPI with only SCLK/MOSI/MISO/CS as listed. Do not attach GPIO0.
4. Reset, then wait BUSY. Panel needs **horizontal mirror** plus a **180°**
   framebuffer rotation to match a physical unit (see below).
5. On a cold boot, full **white** clear. E-paper retains the last frame across
   reset and ROM download.

Drive `EPD_EN` from GPIO, not as an afterthought of the controller driver.

## Refresh verification

A full-screen gray4 update can flash black within one activation. Count
master activations and completed BUSY pulses to tell that phase from a
second refresh. Embassy debug compares the requested card and hold with
the last completed paint using the same capture for comparison and drawing.
It forces a paint on boot and standby resume and paints Ferris before
shutdown. Targets starts with a full monochrome refresh. At a fixed hold,
the display task sends the previous and next marks as complete monochrome
frames for a partial update. Hold changes, resume, and recovery rebuild the
full frame. The Embassy debug example selects 20 successful partial updates
in its [display configuration](../../../../firmware/embassy-debug/src/main.rs)
so the next mark gets a full refresh during the ghosting test.
[Seeed refresh guide](https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-refresh/)
[Target refresh comparison](../resources/not-yet-confirmed.md#nyk-target-refresh)
[Display refresh test](../../../../firmware/embassy-debug/README.md#display-refresh-test)

## Framebuffer (logical)

Logical canvas is 800×480, origin top-left, independent of FPC mount.

| Format | Packing | Size |
| --- | --- | --- |
| Gray4 | 2 bits/pixel, 4 pixels/byte, **MSB-first** | stride 200, **96,000** bytes |
| Mono 1 bpp | MSB-first | stride 100, **48,000** bytes |

| Name | Value |
| --- | ---: |
| Black | 0 |
| DarkGray | 1 |
| LightGray | 2 |
| White | 3 |

Gray4 → mono: values ≥ 2 white, 0–1 black. Two 96 KiB gray4 buffers (draw +
rotated TX) fit in octal PSRAM. Keep SPI DMA bounce buffers in internal RAM.

## Orientation (on a physical unit)

First-time draw and hit-test:
[draw-and-touch.md](draw-and-touch.md). Native 800×480 or IMU
page. Sit tokens stay on this page and
[touch.md](touch.md#coordinate-transform-on-a-physical-unit).

Working mapping:

1. Draw in normal 800×480 coordinates.
2. **Rotate the packed buffer 180°** (reverse byte order and reverse the four
   2-bit pixels in each byte) before SPI.
3. Controller **mirror_x**.

A compiled profile shipped `NO_FLIP` and called mount unknown. Trust the
mirror + 180° combination that actually matched a physical unit. If you
change either step, change the [touch transform](touch.md) with it.
ESPHome `mirror_x` only:
[nyc-esphome-orient](../resources/not-yet-confirmed.md#nyc-esphome-orient).

IMU-driven UI rotation is a logical-canvas concern: keep the physical
framebuffer mapping fixed, then rotate drawing/touch into page axes.
The board crate’s `view::View` is that map and implements
`panel-view`’s `PanelView` trait. **`View::native` is the
zero-cost default** (800×480 panel RAM; `map_draw` /
`map_touch_framebuffer` are identity). The four `PageRotation` holds
are opt-in remaps. Native is not official `begin(800, 480)` /
Landscape0 (USB-C right) — that hold is the most expensive gray4
hit-test. embassy-debug composes splash, shapes, legend, tones, pair,
Wi-Fi survey / SoftAP, and the sleep card in the IMU page (480×800 or
800×480) and maps through `View::from_hold`. FaceUp / FaceDown
keep the last in-plane page. Gray4 `set_gray` writes
`(W-1-x, H-1-y)` of the canvas. Portrait
`page_to_framebuffer` already includes a 180-ish map, so
`framebuffer_to_page` on `to_framebuffer` matches the compose
canvas. Portrait gray4 hit testing flips framebuffer Y. Landscape drawing
mirrors X for left-to-right text, and `gray4_touch_framebuffer` applies
the single OTP 180° transform in both landscape holds. Use framebuffer
coordinates for hit testing. [Touch geometry](touch.md#coordinate-transform-on-a-physical-unit)

Observed with the splash screen facing the operator:

| USB-C | UART | Splash |
| --- | --- | --- |
| Toward the floor | `imu=Portrait0` | Readable |
| Toward the ceiling | `imu=Portrait180` | Readable |
| Toward the operator’s right | `imu=Landscape0` | Readable |
| Toward the operator’s left | `imu=Landscape180` | Readable |

## Waveforms

Refresh is expensive; the panel holds pixels without power.

- **Full** black/white: OTP `UpdateSequence::DISPLAY_MODE_1_WITH_TEMP`
  (`0xF7`). Cold boot: white clear.
- **Partial** / DU black/white: OTP
  `UpdateSequence::DISPLAY_MODE_2_WITH_TEMP` (`0xFF`). Still panel-wide;
  send a full comparison frame, not a dirty rectangle alone. Official
  `sticky_display_refresh_partial()` and Lotus independently document
  that Master Activation drives the whole panel from 0x24; a RAM window
  only scopes the write. Official
  [Refresh and Low Power](https://www.seeedstudio.com/sticky/docs/en/device-guide/esp-refresh/)
  says the same and forbids mono partial on a gray4 page. Do not copy
  Lotus/bb_epaper `0xFC`.
- **Gray4**: OTP `SEEED_GRAY4_TEMPERATURE` then
  `UpdateSequence::SEEED_GRAY4` (`0xD7`), dual planes with Seeed’s inverted
  polarity (`PlaneMapping::SEEED_OTP`). Not an MCU 0x32 table.
- Deep sleep: `0x10` = `DEEP_SLEEP_ENTER` (`0x03`), wait ~100 ms, then
  `EPD_EN=0`. That drops controller RAM.
- Stock panel **standby** (keeps RAM): `0x22` =
  `UpdateSequence::DISABLE_ANALOG_AND_CLOCK` (`0x03`) then Master
  Activation `0x20`. **Resume:** `0x22` =
  `UpdateSequence::ENABLE_CLOCK_AND_ANALOG` (`0xC0`) then `0x20`.
  Same Table 7-1 stage bits the crate already names. Not a new
  opcode. Stock `ssd1677_standby` / `ssd1677_resume` send those
  bytes. The 2048 `seeed_epaper` copy has no vtable slots.
  UC8179 slots are NULL (`driver standby not supported`). Crate
  `Ssd1677::standby` / `resume` stay on `Active`. Deep sleep is
  still `sleep` → `Asleep`. On this Sticky (embassy-debug Page
  Up 2 s): after standby, BUSY stayed high. Stock `0xC0` and
  Table 7-1 `0x80` left `busy=1`. Recovery was hardware reset +
  OTP init + redraw (`epd resume rst`). That is not RAM-keep
  resume. The MCU stayed awake (`imu=` / `gt911` continued).
  The image stays in panel standby until a one-second Page Up hold,
  a deep-sleep request, or latch release.

Seeed’s official dashboard `seeed_epaper` SSD1677 driver and stock
`reterminal_template` agree on that OTP path (gray4 also writes
`0x1A = {0x67, 0x00}` before `0xD7`). They do **not** write a 105-byte LUT.
A FreeInk MCU
table for Sticky was compared to stock app0 and is **absent**; it stays
commented. Full register table, hazards, and the commented bytes:
[docs/ssd1677.md](../../../../docs/ssd1677.md).

Do not invent a four-gray LUT from a generic SSD1677 example. Crate
`ssd1677` on crates.io is a black/white(/red) skeleton, not this path.

Schematic Rev 01 names the panel analog rails on the 24-pin FPC: **VGH**,
**VGL**, **VSH1**, **VSH2**, **VCOM**, **VPP**, and `EP_3V3`. There is
**no glass part number** on that sheet. A Good Display
**GDEY0397T81P** sheet is on file as a candidate only. Close
[nyc-panel-glass](../resources/not-yet-confirmed.md#nyc-panel-glass)
with official evidence that names this board's SKU. Do not inspect
the FPC. Do not treat BUSY time as a PN.
