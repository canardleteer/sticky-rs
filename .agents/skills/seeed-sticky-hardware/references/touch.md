# Touch (GT911)

Vendor document: Goodix GT911 datasheet **Rev.09 (11 Mar 2015)**
([catalog](../resources/datasheets.md)). Rev.07 **deleted the register map**;
this PDF still has I2C addressing, INT/sleep behaviour, and “up to 5”
contacts. Discuss the hex as crate enums, not raw ports:

| Hex | Type | What it is |
| --- | --- | --- |
| `0x8040` | `Register::Command` | **Address** of the command port. Rev.09 §8.1 still names this port for Gesture (opcode `Command::Gesture` = `8`, also written to `0x8046`). The crate `init()` opcode `Command::ReadCoordinates` = `0` is **not** in Rev.09. |
| `0x814E` | `Register::Status` | **Address** of the buffer handshake. A host write is `StatusWrite` (`Clear` = `0`). A read is `StatusBits` (bitfield: bit 7 ready, bits 3–0 count) — crate / on-unit, **not** a Rev.09 table. |
| `0x8150` | `Register::Points` | First contact record (on-unit). Coords are LE at `POINT_X_OFFSET` / `POINT_Y_OFFSET`. |

Rev.07 **deleted the register map** (Rev.09 revision history). Do not treat
`0x814E` as a mode enum. Local cache: `resources/datasheets/pdf/gt911.pdf`
(id `gt911`).

## Wiring

Schematic Rev 01. Speeds are Rev.09 §6.1 (at or below 400 kbps).

| Signal | GPIO | Role |
| --- | ---: | --- |
| SDA | 3 | Dedicated I2C. **ESP32-S3 strapping pin** (v2.2 §3.4). |
| SCL | 2 | Dedicated I2C. After reset: input, no internal pull. |
| INT | 21 | Address select during reset, then input. **No MCU default pull** (v2.2 Table 2-1). Leave it floating after address select unless the schematic shows a board pull. |
| RST | 41 | Reset. Default pad function is JTAG `MTDI`; mux to GPIO before the dance. |
| `TOUCH_EN` | 42 | Active-high power. ~250 ms settle. Default pad function is JTAG `MTMS`; mux to GPIO. |

Digitizer is **portrait 480×800** under a **landscape 800×480** panel.
Must **not** share the sensor I2C bus (GPIO0 is a strap). GPIO3 is also a
strap: do not toggle SDA until strapping hold time has passed.

## Address selection

Rev.09 §6.1: two **8-bit** slave pairs, named in code as
`SlaveAddress::Pair28_29` (`0x28`/`0x29`) and `SlaveAddress::PairBaBb`
(`0xBA`/`0xBB`). The 7-bit addresses used on the wire are
`SlaveAddress::seven_bit`. The host selects the pair with Reset and INT
during power-on / reset (timing diagrams on datasheet p.10; the extracted
markdown has no T2/T3 numbers).

Mapping on a physical unit (both 7-bit addresses ACK on this unit):

| INT level at RST rising | 8-bit write/read | 7-bit |
| --- | --- | ---: |
| 0 | `0xBA`/`0xBB` | `0x5D` |
| 1 | `0x28`/`0x29` | `0x14` |

INT=0 → `0x5D` delivered contacts (`touch n=5`). INT=1 → `0x14`
ACKed; an init `StatusWrite::Clear` path stayed at `st=0x00`. Probe
the address the dance selected. Do not silently flip
`addresses::GT911_PRIMARY` (`0x14`). The
[ESPHome Playground recipe](cpp-platformio.md#esphome) selects `0x5D`.

I2C must stay at or below **400 kbps** (Rev.09 §6.1). embassy-debug
uses that cap. simple-debug uses 100 kHz (inside the cap).

`/RSTB` is active-low and wants an external 10 kΩ pull-up (pin table).
Initialization, including self-calibration of the idle capacitance, finishes
in **< 200 ms** (features + §8.6). Do not expect a first valid scan before
that window.

Address-select reset (Rev.09 §6.1; extracted markdown has no T2/T3).
embassy-debug holds that worked on a physical unit, inside the 200 ms window:

1. RST=0, INT driven at the select level, hold **10 ms**.
2. RST=1, INT still driven, wait **10 ms**, then **50 ms**.
3. INT as a **floating** input (no MCU pull-up), wait **50 ms**.
4. I2C probe, read ID at `Register::Id`.

A longer conservative hold (20 / 20 / 80 / 30 ms) ACKed `0x14` after
INT-high select and is what simple-debug uses.

Neither path writes `Register::Command` or GT911 config RAM.
embassy-debug does **not** write `StatusWrite::Clear` at begin. Poll
`Register::Status`; if bit 7 is set, read `Register::Points`, then
clear. simple-debug clears Status at init and has not printed a
contact line.

Third-party C++ sequences that used the same INT-low-first combination
are wiring evidence only
([cpp-platformio.md](cpp-platformio.md#freeink--crosspoint)). They
are not the source of these numbers.

The `gt911` crate `init()` writes `Command::ReadCoordinates` at
`Register::Command` before the product-ID check and status clear. That
encoding is **not** in Rev.09 (the map is gone). The PDF still names
`Register::Command` as a command port for Gesture mode
(`Command::Gesture` to `0x8046` then `0x8040`, §8.1). Espressif’s
`ENTER_SLEEP` name for the same address is not a Rev.09 claim. Sleep in
this datasheet is: drive INT **low**, then the screen-off I2C command; wake
by driving INT **high** for 2–5 ms, at least 58 ms after screen-off. That
is not the same as cutting `TOUCH_EN`.

INT notify polarity is a **config bit** (§8.2): `0` = rising (idle low),
`1` = falling (idle high). A stuck-high INT with a host pull-up matches
falling-edge idle, or a chip that never pulses. GPIO21 has **no** reset
pull on the ESP32-S3 (v2.2 Table 2-1); an MCU `Pull::Up` is firmware, not
silicon default, and can hold INT high so a rising-edge notify never looks
like a pulse. After address select, leave INT floating. GPIO hold on
RST/INT is an ESP32-S3 **TRM** topic (that PDF is not in the local
cache yet).

`get_multi_touch` returns `Err(NotReady)` when status bit `0x80` is clear
(idle in the crate / on-unit drivers; **not** a Rev.09 bit name). The
operator image prints `gt911 st=0xNN` each heartbeat so a miss is status vs
count. embassy-debug prints the same token when
`touch::STATUS_HEARTBEAT` is on (read-only; it does not write
`Register::Status` for that line).

## On a physical unit (embassy-debug)

Use INT low during reset to select `SlaveAddress::PairBaBb` (`0x5D`).
With that sequence, `0x5D` ACKed, `0x14` NAKed, and the register poll
reported up to five contacts with `gt911 st=0x85`. With INT high,
`0x14` ACKed but the Status-clear path stayed at `st=0x00`. Check the
reset sequence when I2C responds but no contacts arrive.

Enable the rail before reset and leave INT floating after address select.
Point data starts at byte zero. The board holds `TOUCH_EN` and `TOUCH_RST`
low during sleep. Touch wake requires a powered sensor.

## Sensor resolution

Hardware reports **480×800**. Keep that geometry in the software map when
the resolution register is invalid. Preserve the sensor's existing config
RAM and sensor-specific channel order.

## Coordinate transform (on a physical unit)

Use the [draw and hit-test guide](draw-and-touch.md) to choose coordinate spaces.
The GT911 sample `(cx, cy)` is portrait 480×800. The official dashboard's
`GT911::begin(800, 480)` sets the landscape software canvas. Its driver reads
the sensor dimensions from `0x8146` and applies `mapCoord` before
`transform_touch_coordinate` evaluates the mapped point.

Map raw samples to the pre-rotation canvas and derive glass coordinates
separately. Set `W=800`, `H=480`, `Pw=480`, and `Ph=800`, using rounded
integer scaling from the input end point to the output end point.

1. `fb_x = scale(min(cy, Ph-1), Ph-1, W-1)`
2. `fb_y = scale(min(cx, Pw-1), Pw-1, H-1)`
3. `sx = W - fb_x - 1`
4. `sy = H - fb_y - 1`

| GT911 sample | Glass point with USB-C down and keys on the right |
| --- | --- |
| `(0, 0)` | Near USB, away from keys `(799, 479)` |
| `(479, 0)` | Near USB, next to keys `(799, 0)` |
| `(0, 799)` | Far from USB and keys `(0, 479)` |
| `(479, 799)` | Far from USB, next to keys `(0, 0)` |

UART `p0=` uses `to_screen` (glass). Native hit testing uses
`to_framebuffer`. For a rotated page, use `View::from_hold` and
`map_touch_framebuffer`, which applies `gray4_touch_framebuffer` before
`framebuffer_to_page`. Portrait flips framebuffer Y, which mirrors X in
page space. Both landscape holds use a single 180° framebuffer transform.

Check orientation at the corners and tap the opposite side of a visible
button to check for a false hit. Polling rate, tap slop, and stuck-contact
recovery are application policies. Re-run the reset and address sequence if
the controller stops responding.
