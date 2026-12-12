# Rust software paths

Hardware stays in
[`seeed-sticky-hardware`](../../seeed-sticky-hardware/SKILL.md). This page
is how to drive that hardware from **Rust** in this repository, including
the Cargo host toolchain. Command catalog: [xtask.md](xtask.md).

Two stacks are valid. This repository’s in-tree image
(`firmware/simple-debug`) is **`no_std` / `esp-hal`**:

| Stack | When |
| --- | --- |
| `no_std`: `esp-hal` + `esp-rtos` / Embassy | Bare-metal async; this repo’s default |
| `std`: `esp-idf-hal` + `esp-idf-svc` | Share ESP-IDF drivers/partition story with vendor C++ firmware |

Encode the hardware
[pin-map](../../seeed-sticky-hardware/references/pin-map.md) in
`seeed-reterminal-sticky`. Chip drivers (`bq25616`, `bq27220`,
`ssd1677-gray4`) stay MCU-agnostic. Adopt a crates.io driver only with a
recorded verdict in [`docs/CRATES.md`](../../../../docs/CRATES.md). Register
facts come from the hardware
[datasheet catalog](../../seeed-sticky-hardware/resources/datasheets.md);
if the local cache is missing, ask the user to populate it.

Do not mix this page with PlatformIO / `idf.py`. Those trees are wiring
evidence in
[cpp-platformio.md](../../seeed-sticky-hardware/references/cpp-platformio.md),
not a flash path here. UART geometry:
[flashing.md](../../seeed-sticky-hardware/references/flashing.md). Observed
silicon:
[measure.md](../../seeed-sticky-hardware/references/measure.md).

## Host toolchain (`cargo xtask`)

USB-C is a WCH CH343P (`1a86:55d3`), not Espressif USB-Serial/JTAG and not
probe-rs. QinHeng is not an Espressif VID. `cargo xtask` picks a unique
Sticky CH343 (or `--port` / `ESPFLASH_PORT`) and refuses a non-QinHeng plug
**before** DTR. Prefer

```text
/dev/serial/by-id/usb-1a86_USB_Single_Serial_<SERIAL>-if00
```

when more than one Sticky is present. Monitor **115200**. Full catalog and
UART lock: [xtask.md](xtask.md).

`sticky-host` talks to the chip through the **`espflash` library** (what
`cargo-espflash` wraps). `cargo xtask` is clap over that crate. Do not run
the `espflash` / `cargo espflash` / `esptool` CLIs against the board when
xtask covers the job. Never `espflash flash` (it installs a default
bootloader and table). Never `erase-flash`.

Three different resets, confirmed on the CH343 UART:

- **Opening the ACM node** does not reprint stock firmware logs, but
  Linux `cdc-acm` asserts DTR+RTS on that open and pulses EN (`POWERON`)
  on embassy / custom `app0`. Default `monitor` / `learn-uart` claim USB
  CDC instead.
- **EN/RTS pulse, IO0 high** (xtask UART sample) boots the app. Stock
  `key=serial_number` appears ~4.5–6.5 s later.
- **ROM download DTR/RTS** (`--probe`, backup, confirm, restore, flash-app)
  enters the stub, then hard-resets. Glass keeps the last frame.

Do not open a port unless a human asked.

### One-time install

```shell
cargo install espup --locked
cargo install espflash --locked
espup install
# then source the script `espup` printed (example: . $HOME/export-esp.sh)
```

`espup` provides the Xtensa compiler. `espflash` is for **host-only**
`save-image` (no port), which `cargo xtask build-fw` invokes. This
repository does not use [`cargo-espflash`](https://crates.io/crates/cargo-espflash)
to write flash. Do not use `probe-rs` on this connector.

The host user needs `dialout` (or equivalent). This repository has no Cargo
`runner`; `cargo run` cannot flash.

### `no_std` (`esp-hal`) — Cargo

Target: `xtensa-esp32s3-none-elf`.

```shell
# after sourcing the script `espup` printed, from the sticky-rs repo root
rustc --print target-list | grep esp32s3   # expect xtensa-esp32s3-none-elf
cargo xtask build-fw simple-debug --features operator
# equivalent:
# cargo +esp build -p simple-debug-fw --profile release-fw --locked \
#   --target xtensa-esp32s3-none-elf -Zbuild-std=core,alloc --features operator
# espflash save-image --chip esp32s3 --flash-size 32mb --skip-update-check \
#   target/xtensa-esp32s3-none-elf/release-fw/simple-debug-fw \
#   target/xtensa-esp32s3-none-elf/release-fw/simple-debug.bin
# after an original exists:
# cargo xtask flash-app --image target/xtensa-esp32s3-none-elf/release-fw/simple-debug.bin --yes
# cargo xtask learn-uart --image target/xtensa-esp32s3-none-elf/release-fw/simple-debug.bin --yes --report FILE
# cargo xtask monitor
```

`save-image` is host-only (no port). It refuses an `esp-hal` ELF without
`esp_bootloader_esp_idf::esp_app_desc!()`. Do not `--merge` (default
bootloader and table). `cargo xtask monitor` at 115200 has shown the factory
2nd-stage jump to `0x90000`. Opening the ACM TTY (`--acm-tty`) produces a
`POWERON` ROM log because `cdc-acm` asserts DTR+RTS on open. Default
monitor claims USB CDC instead and leaves the modem lines off.

Board info: `cargo xtask detect-connected --probe`, not
`cargo espflash board-info`. `--probe` prints `Embedded Flash` and omits
PSRAM; product-class PSRAM / JEDEC are already in
[measure.md](../../seeed-sticky-hardware/references/measure.md). That is
not a Cargo flash flag.

Ship a **32 MB-aware** partition table. Do not inherit `n16r8` 16 MB limits.
Do not add a `.cargo/config.toml` runner that calls `espflash flash`.

### `std` (`esp-idf-hal`) — Cargo

Target: `xtensa-esp32s3-espidf`. ESP-IDF is pulled by `esp-idf-sys` (not
`idf.py` in this path). There is no in-tree `std` image yet. If you build
one, still load it with `save-image` + `cargo xtask flash-app`, not
`cargo espflash flash`.

```shell
cargo install ldproxy --locked
# ESP-IDF version is whatever esp-idf-sys / the template pins (aim 5.4-class)
cargo build --release
espflash save-image --chip esp32s3 --flash-size 32mb --skip-update-check \
  ELF out.bin
# cargo xtask flash-app --image out.bin --yes
```

`ldproxy` is required for the GNU ld wrapper this target uses. First `cargo
build` downloads IDF and can take a long time. sdkconfig still needs octal
PSRAM and 32 MB flash — same board facts as
[cpp-platformio.md](../../seeed-sticky-hardware/references/cpp-platformio.md),
expressed through `esp-idf-sys` (env / `ESP_IDF_SDKCONFIG_DEFAULTS`), not
PlatformIO.

Do not flash this stack with `pio run` or `idf.py`.

## `no_std` (`esp-hal`) crates

- `esp-hal` (`esp32s3`)
- `esp-rtos` with `embassy` (replaces unmaintained `esp-hal-embassy`)
- Embassy executor / time / sync; `embassy-net` + `esp-radio` for Wi-Fi/BLE
  (`esp-wifi` is the old name)
- `embedded-hal` 1.0 / `embedded-hal-async` 1.0
- `esp-println` + `log` on UART0 (not RTT)

Workspace MSRV is Rust 1.100. Cross-build with ESP Rust 1.100.0.0.
Both images use registry `esp-hal` 1.3.0, `esp-alloc` 0.12,
`esp-println` 0.19, `esp-backtrace` 0.21, and `esp-bootloader-esp-idf` 0.7.
Embassy adds `esp-rtos` 0.5 and pins `esp-radio` to 1.0.0-rc.0.
The RTOS claims inter-core interrupts during scheduler startup. Build the
HAL at optimization level 2 in `dev` and `release-fw` for cache-off paths.
Wi-Fi keeps country `01` with 802.11d and explicitly sets the former
5-frame RX queue, 3-frame TX queue, 3-frame burst, and 5 dBm TX cap.
BLE security uses immutable TrouBLE `866ee711` and Embassy crypto
`bd35bd7a`; see [crate verdicts](../../../../docs/CRATES.md).

Pin `Cargo.lock`. PSRAM, LEDC, I2S/PDM, and some sleep APIs have lived behind
`esp-hal` `unstable`. `firmware/simple-debug`
is blocking `esp-hal` only — no Embassy, no RTOS. `firmware/embassy-debug`
is the Embassy image (`esp-rtos` + executor); the panel is always on.
`--features remote-debug` maps in-package octal PSRAM (80 MHz) for
the 96 KiB LAST carve only. DRAW/TX and the BLE / Wi-Fi heap stay
in internal RAM. Do not add the rest of PSRAM to the global
allocator (S3 atomics are wrong there).

SPI: construct the bus with **only** SCLK/MOSI/MISO and the CS pins in the
[pin map](../../seeed-sticky-hardware/references/pin-map.md). Do not attach
GPIO0.

Sleep: GPIO hold + `Ext1WakeupSource` on GPIO4 ANY_LOW. Rails in
[power-and-sleep.md](../../seeed-sticky-hardware/references/power-and-sleep.md).
embassy-debug: a failed Ferris-off paint stays awake (`EPD_EN` on; do
not signal parked). A failed `DeepSleepMode` write holds `EPD_EN`
high and then MCU-sleeps. Page Down 5 s is the named
`Latch::release` path (not sleep). This image does not deinit
Wi-Fi/BLE before `sleep_deep`; active scan still transmits.
Firmware evidence of intent, not an electrical measurement.

Shared SPI: `embedded-hal-bus` or `embassy-embedded-hal` — one mutex, two
`SpiDevice`s.

## `std` (`esp-idf-hal`) crates

Uses ESP-IDF under the hood (same ROM bootloader, partition table, PSRAM
Kconfig story as
[cpp-platformio.md](../../seeed-sticky-hardware/references/cpp-platformio.md)).

- `esp-idf-sys` / `esp-idf-hal` / `esp-idf-svc`
- UART0 logging matches IDF `Serial0` / physical UART0
- SPI2: set unused quad/data pins to **`-1`** (IDF zero-init otherwise takes
  GPIO0 and kills sensor I2C after display init)
- PSRAM: octal, `BOARD_HAS_PSRAM` equivalent in sdkconfig
- Flash: 32 MB; do not inherit `n16r8` 16 MB limits

IDF driver knowledge (GT911 reset dance, SSD1677 busy=1, BQ27220 registers)
transfers from the vendor C++ trees; wrap it in Rust rather than re-deriving
pins.

## First image (either Rust stack)

Firmware, not host tools:

1. GPIO45 then GPIO46 high **before** the executor / `main` work.
2. UART0 through the CH343P.
3. Buttons GPIO4/5/6 active-low.
4. Two I2C masters: sensors at 400 kHz; GT911 at ≤400 kHz (Rev.09
   §6.1). Probe the address the dance selected. GPIO0 and GPIO3 are
   straps; leave GPIO21 (GT911 INT) floating after address select.
5. SPI at 10 MHz; never GPIO0 or GPIO3 on that bus.
6. SSD1677 1-bit full refresh, then gray4 +
   [display.md](../../seeed-sticky-hardware/references/display.md).
7. GT911 from
   [draw-and-touch.md](../../seeed-sticky-hardware/references/draw-and-touch.md)
   (`View::hit_raw` / `View::hit_framebuffer`); sit algebra stays in
   [touch.md](../../seeed-sticky-hardware/references/touch.md).
8. 32 MB partition table; octal PSRAM; then SD arbitration.

Firmware sources under `firmware/` are educational reference code.
Rustdoc and in-line comments (including on private items) follow
[Firmware examples as tutorial code](../../../../firmware/AGENTS.md#firmware-examples-as-tutorial-code).
Peripheral ownership follows the
[Embedded Rust Book's singleton model](https://docs.rust-embedded.org/book/peripherals/singletons.html).
Explain timer waits and bounded work using the
[Embassy executor's cooperative scheduling model](https://embassy.dev/book/#_embassy_executor).
For cross-core drivers, the
[Rust on ESP Book's async guidance](https://docs.espressif.com/projects/rust/book/application-development/async.html)
requires moving a blocking driver before converting it to async on its owning
core, where interrupts are registered. Storage keeps shared SPI2 synchronous
on Core 1 and yields between bounded requests; filesystem formatting can
still delay other work on that core.

Load a custom image only after a factory original exists, with
`cargo xtask flash-app --image FILE --yes` (factory `app0` at `0x90000`).
`cargo xtask build-fw` produces the flash-app payload. In-repo images:
`firmware/simple-debug` (blocking `esp-hal` latch + I2C facts + UART
heartbeat of raw levels; host-tested line format in `crates/simple-debug`)
and `firmware/embassy-debug` (Embassy log task, buttons, GT911 INT-low
`touch n=5`, IMU every 5 s, `gt911 st=` every 10 s, buzzer, panel
cards that follow the in-plane hold, including `scene=targets`
page-space touch validation, host-tested lines and
`IdleListen` in `crates/embassy-debug`).
Default embassy-debug includes `pair` + `wifi` + `storage`. Core 1 owns shared
SPI2, display and filesystems; Core 0 owns radios and inputs. See the
[storage guide](../../../../docs/storage.md) for provisioning, shutdown and
staging contracts. Advertise
`sticky-rs` (DisplayOnly passkey, RAM bond this connection) **only
while the pair card is showing**. UART tokens are `pair pin=`,
`pair ok`, and `pair fail=` — never a MAC or eFuse. Pairing
success is **confirmed on a physical unit** (host BlueZ Connect,
UART `pair pin=` then `pair ok`, pair card showed `Paired`).
Wi-Fi cards (`wifi_survey` / `wifi_ap`) stay idle until a tap.
UART is counts plus the fixed demo SSID/pass; never a neighbor
SSID, BSSID, or station MAC. SoftAP is WPA2 `sticky-rs-AP` /
`sticky26` at `192.168.4.1`. SoftAP join / `GET /` is
**host-verified** (2026-09-04; spare STA, DHCP `192.168.4.50`,
JSON `device` / `scene=wifi_ap` / `wifi` counts; UART
`wifi_ap … clients=1` then `wifi_http req=1 path=/`). Host
disconnect produced no later `wifi_ap` decrement on that
image. Later the same evening, operator glass showed
`clients=0` and `http=2` after a host leave (no UART). Exclusive
sits (`mic` / `radio` / `charge` / `sd`) build with
`--no-default-features`.
`remote-debug` is **not** exclusive of `pair` (insecure desk
snapshot + synthetic tap / key mux + `remote-debug-wire` codec +
`remote-debug-peripheral` `Device` / optional Trouble GATT +
encrypted GATT after pair; not default). After `pair ok` that
image holds the bonded link when walking off the pair card.
A `Reboot` envelope software-resets the **MCU** (not the host);
that image advertises from splash on every boot. UART reprints
`pair pin=` every 5 s on splash or the pair card until `pair ok`.
`cargo xtask remote-debug` is a live BLE ask (UART auto-PIN when
a CH343 is present: QinHeng TTY, or usbfs still sees a unique
`1a86:55d3` after `cdc-acm` was left detached). A ConnectRPC
owner in `remote-debug-broker` holds
the `Session` (`connect` auto-starts a detached serve). CLI
leaves and `--mcp` are clients.
`host/remote-debug-host` wraps Linux `bluer` (Connect, not Pair).
A leftover BlueZ object after `disconnect` still has an LTK; the
next Connect can drop before `PassKeyDisplay` (no UART `pair pin=`).
Connect forgets cached objects named `sticky-rs`, skips a name
match with no RSSI (ghost after `disconnect`), tries each host
adapter, waits for the ACL, and retries once after
`remove_device` (never a MAC).
`wifi` is **not** exclusive of `pair`. `trouble-host` 0.7 still
needs the `central` feature so `GAP_SERVICE_ATTRIBUTE_COUNT`
exists. A phone sit is optional; do not ask for one when the
human already asked for host BlueZ or SoftAP. A host
self-diagnostic is allowed only when the human asked for that
live sit. Connect only — do not call BlueZ `Pair()` /
`bluetoothctl pair` (SMP Security Request race). `btleplug`
cannot enter the passkey.
([embassy-debug AGENTS.md](../../../../firmware/embassy-debug/AGENTS.md#bluetooth-pairing-verification-workflow),
[Wi-Fi workflow](../../../../firmware/embassy-debug/AGENTS.md#wi-fi-survey-and-softap-verification-workflow)).

## Datasheet catalog vs crates

Vendor documents and gaps live in the hardware skill
[datasheet catalog](../../seeed-sticky-hardware/resources/datasheets.md).
That catalog does not name this repo’s crates. Which crate cites which
sheet, and the adoption verdict, live here and in
[`docs/CRATES.md`](../../../../docs/CRATES.md). Prefer crate rustdoc for
the exact literature revision a driver was typed against.

| Catalog id | Crate | Notes |
| --- | --- | --- |
| `ssd1677` | `ssd1677-gray4` | Rev 1.0 Table 7-1 opcodes, 105-byte `Lut`, window ranges, dual planes |
| `bq27220-sluscb7` | `bq27220` | Standard commands, DeviceType; rustdoc cites SLUSCB7 |
| `bq27220-sluubd4` | `bq27220` | CEDV data-memory not yet typed |
| `bq25616` | `bq25616` | Active-low `/CE`; rustdoc cites SLUSDF7 |
| `lsm6ds3tr-c` | `lsm6ds3tr` + `seeed-reterminal-sticky` | Orientation classification in the board crate |
| `gt911` | `gt911` + `seeed-reterminal-sticky` | Addresses and transform in the board crate |
| `sht4x` | `sht4x` 0.2.0 | `Precision::{High,Medium,Low}` → `0xFD` / `0xF6` / `0xE0`; do not print `0x89` serial |
| `pcf8563` | raw `0x02` read in simple-debug; `pcf8563-dd` not in the lockfile (`bisync` 0.3 yanked) | On a physical unit: `rtc` ticks, `vl=0` ([CRATES.md](../../../../docs/CRATES.md)) |
| `esp32-s3-datasheet` / `esp32-s3-trm` | board crate / firmware | Strapping, GPIO21, JTAG pads, `ext1` |

## Crates vs parts

In this repository, prefer the workspace crates and the verdicts in
[`docs/CRATES.md`](../../../../docs/CRATES.md).

| Part | Crate | Notes |
| --- | --- | --- |
| Board pins / latch / rails | `seeed-reterminal-sticky` | This repo. Keep chip drivers MCU-agnostic |
| SSD1677 | `ssd1677-gray4` (this repo) | Dual-plane four-gray; Sticky uses **OTP** (no default MCU LUT). First-time canvas: [draw-and-touch.md](../../seeed-sticky-hardware/references/draw-and-touch.md). 10 MHz SPI. Wait on BUSY with `embedded-hal-async` `Wait`, not a spin loop. Not crates.io `ssd1677` |
| GT911 | board `touch` + embassy-debug `Register` poll | Own EN/RST/INT + Sticky transform. First-time draw / hit-test: [draw-and-touch.md](../../seeed-sticky-hardware/references/draw-and-touch.md) (`View::hit_raw` / `View::hit_framebuffer`; `DigitizerSample` / `FramebufferPoint` / `GlassPoint` / `PagePoint` / `HitRect`). Mux GPIO41/42 off JTAG F0. `Register` / `Command` / `StatusWrite` / `StatusBits` / `StatusHeartbeat`. Crate `init()` writes `Command::ReadCoordinates` — embassy does not call it. On a physical unit: INT=0 → `PairBaBb`, `I2C_MAX_HZ`, `Register::Points` byte 0, **`touch n=5`**. `to_screen` takes the **480×800** sample (not panel 800×480); USB-down ink corners land on 800×480. Wi-Fi START/STOP hit-test uses `to_framebuffer` + `View::hit_framebuffer` (gray4 `set_gray` writes `(W-1-x, H-1-y)`; Landscape0 uses that OTP 180 only; `to_screen` already undoes the panel 180°). `STATUS_HEARTBEAT` is `EverySecs(10)` or `Off`. INT-high + init Status-clear stayed `st=0x00`. INT after reset: floating (`Pull::None`) |
| SHT40 | `sht4x` | Sensor I2C `0x44`. On a physical unit: `sht t=` / `rh=` (~28.9 °C / ~27.9 % RH) |
| PCF8563 | raw `0x02` in simple-debug | Sensor I2C `0x51`. On a physical unit: `rtc` ticks, `vl=0` |
| LSM6DS3TR-C | `lsm6ds3tr` | Mutex the shared sensor I2C. Do not drive GPIO7 |
| BQ27220 | `bq27220` (this repo) | Not `bq27xxx` (wrong family: CEDV vs Impedance Track). Reads by default; gate data-memory writes |
| BQ25616 | `bq25616` (this repo) | GPIO39 low; GPIO9 digital. No I2C |
| Buzzer | LEDC (`esp-hal` or IDF LEDC) | GPIO48 starts low. Chirp vs long tone are `BUZZER_CHIRP_MS` (80) vs `BUZZER_TONE_MS` (400) |
| MicroSD | `embedded-sdmmc` | Init ≤ 400 kHz. CS arbitration is the application’s job |
| PDM mic | I2S PDM RX | GPIO38 enable. GPIO19/20 are USB-Serial-JTAG pads: disable the USB pad after deep-sleep wake before attaching PDM. Working ESPHome recipe (16 kHz, left) in [sensors.md](../../seeed-sticky-hardware/references/sensors.md#pdm-microphone); not a crate |
| Wi-Fi / BLE | `esp-radio` or `esp-idf-svc` | Default embassy-debug `pair` + `wifi`: DisplayOnly advertise `sticky-rs` only on the pair card; idle-until-touch STA survey + WPA2 SoftAP (`sticky-rs-AP` / `sticky26`, `embassy-net` + `edge-dhcp`). UART `pair pin=` / `pair ok` / `wifi_survey` / `wifi_ap` / `wifi_http` (never a MAC / neighbor SSID). On a physical unit: host BlueZ Connect completed SMP. 2026-09-04 walk printed both Wi-Fi scene tokens; START that hit-tested `to_screen` as gray4 canvas produced no radio line; first-time recipe is [draw-and-touch.md](../../seeed-sticky-hardware/references/draw-and-touch.md) (`View::hit_framebuffer`, not UART `p0=`). Both landscape holds use `gray4_touch_framebuffer` OTP 180° only; portrait flips Y (page mirror X); do not OR. Landscape sit (2026-09-04): `wifi tap page=362,53 hit=1` / `p0=362,426` then `wifi_ap state=active`; OR image also toggled the empty opposite side. 2026-09-05 USB-C left: visible SoftAP `page=339,402 hit=1` / `p0=339,77` then `state=active`; ghost `page=341,70 hit=0` / `p0=341,409`. SoftAP join / `GET /` is **host-verified** (spare STA, DHCP `192.168.4.50`, JSON `device` / `scene=wifi_ap` / `wifi` counts; UART `wifi_ap … clients=1` then `wifi_http req=1 path=/`). Host disconnect produced no later `wifi_ap` decrement on that image. Later operator glass `clients=0` `http=2` after a host leave (no UART). `--features radio` remains the exclusive scan sit. Do not BlueZ `Pair()` while `request_security()` is in flight. BLE uses pinned TrouBLE `866ee711` / `bt-hci` 0.11; software crypto at Embassy `bd35bd7a`, seeded from controller `LeRand` before stack construction |
| Graphics | `embedded-graphics` | Host simulator without a physical panel |
