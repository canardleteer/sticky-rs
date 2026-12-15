# embassy-debug-fw

Embassy event-logger image. Workspace member, **not** a default-member:
host `cargo test` must not compile this package. The panel is always on.

Live-ask, never-erase, and flash I/O: root
[AGENTS.md](../../AGENTS.md). Parent contract:
[firmware/AGENTS.md](../AGENTS.md). How-to:
[docs/getting-started.md](../../docs/getting-started.md).

## Envelope

- Latch GPIO45 then GPIO46 before logs or buses.
- Park BQ25616 `/CE` disabled. Default image does not enable
  charging (official `Sticky_dashboard_demo` and Bunny drive
  GPIO39 low at boot; do not copy that). `--features charge` is
  an attended ≤ 2 s `/CE` pulse
  when GPIO9 is high after a cold boot or a 1 s Page Up resume
  hold, then park. A wake that re-sleeps does not pulse `/CE`.
  Do not combine with `mic`, `radio`, `pair`, `wifi`, or `sd`. Do not
  flash that feature unless the operator is present.
- GPIO7 is input-only (IMU INT1 and gauge GPOUT share it). Do not
  drive it.
- MicroSD: default storage owns GPIO8/10/11 and shares SPI2 with the panel
  on Core 1. Mount never formats; explicit provisioning publishes MBR last.
  Quiesce before reboot/sleep/latch release; a failed barrier keeps BLE and MCU
  power available. `storage-test` adds confirmed faults and timed sleep.
  [Storage guide](../../docs/storage.md) describes limits and operator recipes. `--features sd` is
  read-only identify plus a FAT root list and one `ReadOnly` file
  read. No writes, no CID product serial, no file contents on UART.
  Do not combine with `mic`, `radio`, or `wifi` (`compile_error!`).
- Gauge: default image does not use it. `--features charge` reads
  `Current()` for the `ce` lines only. No unseal, no data-memory
  writes.
- Touch: rail on, then Rev.09 §6.1 INT-during-reset address select
  (400 kHz cap, INT=low then INT=high, INT driven after RST rises).
  No config-RAM write. No init `StatusWrite::Clear`. No
  `Register::Command`. Poll `Register::Points` (coords at byte 0);
  clear Status only after a ready frame. Read-only `gt911 st=` follows
  board [`STATUS_HEARTBEAT`](../../crates/seeed-reterminal-sticky)
  (`EverySecs(10)` or `Off`). On this
  unit: INT=0 → `0x5d` ACK, `touch n=5`, `st=0x85`
  ([touch.md](../../.agents/skills/seeed-sticky-hardware/references/touch.md#on-a-physical-unit-embassy-debug)).
  `to_screen` takes the 480×800 sample; USB-down ink corners land on
  800×480. INT-high + init Status-clear stayed at `st=0x00`.
- Panel: splash, shapes, legend, tones, pair, Wi-Fi survey /
  SoftAP, targets, and the Ferris off-screen follow the four
  in-plane IMU holds (portrait 480×800 and landscape 800×480).
  FaceUp / FaceDown keep the last of those. Targets is five
  page-space dots then two midline slides; `target loop`
  restarts the walk (no white end card).
  Pair idle is a framed how-to with empty PIN boxes; digits appear
  only after `pair pin=`. Advertise only on that card (remote-debug
  also advertises on splash from every boot). Wi-Fi cards
  stay idle until a tap on `[ START SURVEY ]` / `[ START HOTSPOT ]`.
  Landscape0 START uses only the OTP `set_gray` 180° of the
  canvas. Landscape180 uses that same OTP 180°. Portrait
  flips Y (page mirror X).
  Do not OR both.
  Legend is a document (keys, sleep / standby / power, OTP), not
  72×72 nub boxes.
  Splash, legend, tones, pair, Wi-Fi, and Ferris-off use OTP gray4.
  Shapes use monochrome full. Touch Validation uses monochrome full on
  entry, hold changes, resume, and recovery. Partial updates send the
  previous and next complete frames. Embassy debug sets the display's
  `full_refresh_after_partials` to 20 in [src/main.rs](src/main.rs).
  The next changed mark after that many completed partial updates uses
  a full refresh. `None` disables the periodic full refresh.
  The SSD1677 uses the archived Seeed OTP sequences.
  Default clock is board `SPI_MAX_HZ` (10 MHz). `--features spi20`
  clocks the panel at 20 MHz; UART prints `spi=20000000`.
  Do not combine `spi20` with `mic` or `radio` (`compile_error!`).
- Microphone: default image leaves `MicRail` disabled. `--features mic`
  enables the rail and I2S PDM RX (16 kHz mono left; energy is live
  on a physical unit and does not close nyc-mic-pdm). AI Voice dumps
  two PCM windows and leaves the buzzer off; it does not change
  the page. How-to:
  [README.md](README.md#microphone-test-instructions).
- Radio: `--features radio` is the exclusive scan sit (Wi-Fi + BLE
  together on ANT1; on a physical unit: `wifi n=` and `ble n=` in
  one listen). Scan only; no NVS writes; no MAC / BSSID. Active
  scan still transmits probe / scan requests. Do not combine with
  `pair` or `wifi`. The radios stay up until reset; this sit does
  not deinit them before deep sleep. How-to:
  [README.md](README.md#radio-test-instructions).
- Pair: default image includes BLE. Advertise `sticky-rs`
  (DisplayOnly passkey) **only while `scene=pair` is showing**.
  Walking away stops advertising. Without `--features remote-debug`
  it also drops the GATT connection; with remote-debug a paired
  link is **held** after leave. RAM bonds last
  for this connection; a drop forgets that LTK so the next
  Connect is a new DisplayOnly PIN. No factory NVS; no MAC on UART. Packs with
  `wifi`. Do not combine with `mic`, `radio`, `charge`, or `sd`
  (`build-fw` / `ci` pass `--no-default-features` for those sits).
  Pairing success is confirmed on a physical unit (host BlueZ
  Connect, UART `pair pin=` then `pair ok`, pair card showed
  `Paired`). Walkthrough (rustdoc on private items too):
  [src/pair.rs](src/pair.rs). How-to:
  [README.md](README.md#pair-test-instructions).
- Wi-Fi: the default image provides passive survey and WPA2 SoftAP cards
  (`scene=wifi_survey` / `scene=wifi_ap`). A tap starts the mode and stops
  the other radio mode. Leaving a card keeps Wi-Fi active. Deep sleep and
  latch power-off stop it. Survey UART reports counts and the SoftAP may
  print its fixed demo credentials. Keep neighbor SSIDs and unit identifiers
  off UART. The radio uses no factory NVS. The same event subscriber handles
  station joins and leaves throughout a SoftAP session.
  [Code](src/wifi.rs) and [operator procedure](README.md#wifi-test-instructions).
- Remote desk debug: `--features remote-debug` is **not default**
  and is **insecure**. It packs with default `pair` + `wifi` + `storage` (not
  an exclusive sit). Snapshot is the last composed **DRAW** planes
  (pre-rotation 800×480) plus hold — not a panel readout and not
  the 1-bit `TX` 180° copy. Capacity is **one frozen slot**: a
  host `GetSnapshot` nonce freezes LAST until matching
  `SnapshotAck` or `SnapshotClear`; later paints do not overwrite.
  Physical GT911 and a Synthetic inject share the same framebuffer
  hit-test ([`dispatch_first_contact`](src/main.rs)). Synthetic
  keys walk the same short-press path (GPIO 4/5/6); hold-to-standby
  / sleep stays on the physical pads. UART `touch` lines append
  `src=phys` / `src=syn`; synthetic `btn` adds `src=syn`;
  snapshot ops print `snap get|retry|busy|empty|ack|clear`. The
  default image omits those tokens. `p0=` stays glass
  (`to_screen`); a synthetic tap converts framebuffer → glass with
  the 180° involution (`screen_to_framebuffer`). Codec is
  [`remote-debug-wire`](../../crates/remote-debug-wire) (u32 LE
  length + `Envelope`) plus
  [`remote-debug-peripheral`](../../crates/remote-debug-peripheral)
  (`Device` / `StickyLayout` / Trouble `RemoteDebugService`).
  Encrypted GATT RX/TX (local UUIDs, not the
  pair-card token) after DisplayOnly pair. ATT chunks reassemble
  one frame; Snapshot streams LAST in ATT-sized notifies. No UART
  RX parser and no SoftAP framebuffer protocol. Walkthrough:
  [src/remote_debug.rs](src/remote_debug.rs) and
  [src/pair.rs](src/pair.rs). How-to:
  [README.md](README.md#remote-debug-test-instructions).
- Panel standby: hold Page Up 2 s. `UpdateSequence::STANDBY` then
  `MasterActivation`. The sit stays until Page Up 1 s (resume) or
  Page Up 5 s (MCU sleep). Stock `RESUME` (`0xC0`) and
  `ENABLE_CLOCK` (`0x80`) left BUSY high on this unit. Firmware
  pulses RST, OTP `init`, UART `epd resume rst` / `resume` /
  same `scene=`. `EPD_EN` stays high. Not MCU deep sleep. Not
  RAM-keep resume.
- Deep sleep: hold Page Up 5 s (the same hold can enter standby
  at 2 s first). The image paints Ferris (splash), sends SSD1677
  `DeepSleepMode` / `DeepSleep::Enter`, cuts `EPD_EN`, keeps the
  latch high, and wakes on GPIO5 `ext1` ANY_LOW. A failed Ferris
  paint stays awake (`EPD_EN` on). A failed `DeepSleepMode` write
  holds `EPD_EN` high (does not cut the rail) and then MCU-sleeps.
  Hold Page Up 1 s after wake to restore Ferris. Early release
  re-sleeps without painting. GPIO4 is still the stock/docs wake
  pin; this image uses GPIO5 because the gesture is Page Up.
- Power off: hold Page Down 5 s. Ferris, panel `DeepSleepMode`,
  cut `EPD_EN`, then `Latch::release`. Confirm actual MCU supply removal
  on the unit; the GPIO request alone cannot establish a power cut.
  Power-on is USB-C plug (firmware latches at boot) or the stock
  ~3 s AI Voice hold. Recessed Reset or a USB unplug/replug is a
  POWERON (splash) when a rail is already present.
  Sit sleep with `cargo xtask monitor` **without** `--acm-tty`
  (`--acm-tty` pulses EN and is a POWERON). No writes
  below `0x90000`. No Cargo `runner`.

## Flash and UART

`flash-app` does not compile. From the repo root, after a matching
snapshot:

```shell
cargo xtask build-fw embassy-debug
cargo xtask flash-app --image target/xtensa-esp32s3-none-elf/release-fw/embassy-debug.bin --yes
cargo xtask monitor
```

Right-edge keys change the page (`scene=…`): splash (Ferris +
`sticky-rs`) → shapes → legend → tones → pair → wifi_survey →
wifi_ap → targets. Default BLE advertises only on `scene=pair`
(`--features remote-debug` also on splash). Wi-Fi stays idle
until a tap on those cards. This is not the `learn-uart`
operator format.

Host-tested lines live in `crates/embassy-debug`:

```shell
cargo test -p embassy-debug --locked
```

## Bluetooth pairing verification workflow

When testing the default pair card, two verification pathways are
supported. Always offer the human the option to test with their
own devices. Pairing success is **confirmed on a physical unit**.
Do not print or store a MAC.

1. **Manual external device pairing.** The human walks Page Down
   to `scene=pair`, searches for `sticky-rs` from their phone or
   other central, starts pairing, reads the six-digit passkey on
   the pair card, types it on the phone, and watches for `Paired`
   or `Pair failed`. UART should print `pair pin=` then `pair ok`
   or `pair fail=`. Human how-to:
   [README.md](README.md#pair-test-instructions).
2. **Host-agent self-diagnostic pairing (faster for agents).** If
   the host has an available, unblocked Bluetooth controller
   (BlueZ) **and** the human explicitly asked for this sit, the
   agent may:
   - Listen with `cargo xtask monitor` (not `--acm-tty`) so Drop
     reattaches `cdc-acm`. Default CDC listen needs write access
     on the usbfs node: a udev rule in `/etc/udev/rules.d/` (not
     `/etc/udev/`) for `1a86:55d3`, then reload and a USB replug.
   - Scan LE for advertise name `sticky-rs`. Do not read or print
     the eFuse MAC. Stop discovery before Connect.
   - **Connect only.** Do not call BlueZ `Device1.Pair()` or
     `bluetoothctl pair`. The image’s `request_security()` already
     sends SMP Security Request (`0x0B`) after accept (retries if
     the ACL is not Connected yet; UART `pair fail=pairing` if it
     never starts). A concurrent `Pair()`
     makes Linux log `unexpected SMP command 0x0b` and return
     `AuthenticationCanceled`. A drop forgets the RAM LTK.
   - Wait for a **new** UART `pair pin=` after that Connect (do
     not reuse digits from an earlier attempt).
   - Submit those six digits through a KeyboardOnly agent
     `RequestPasskey`. Do not block the D-Bus / GLib loop while
     waiting for UART (that yields `NoReply` or a cancel).
   - Look for `pair ok` (or `pair fail=` plus a why token) and
     host `Paired`. Ask the human to confirm the same PIN and
     `Paired` / `Pair failed` on the pair card.

On a physical unit the host path completed: UART `pair pin=` then
`pair ok`, host `Paired` / `Connected`, pair card showed `Paired`.
`btleplug` cannot enter a DisplayOnly passkey (GATT only). Linux
`cargo xtask remote-debug` wraps BlueZ via `bluer`, not
`bluetoothctl`. Bonds are RAM this connection; a drop
forgets that LTK. Do not write
factory NVS. Do not combine `pair` with `mic`, `radio`, `charge`,
or `sd`.

## Remote-debug verification workflow

`--features remote-debug` is **not default**. Build with
`cargo xtask build-fw embassy-debug --features remote-debug`, then
`flash-app` only when the human asked to flash. LAST planes are a
96 KiB octal PSRAM carve (two `.bss` copies overflow `dram_seg`).
UART `remote psram last=96000` after latch means the carve is
live. A phone pair is optional; do not treat it as a sit step when
the human asked for host `connect`. Host desk I/O is a
separate live ask. stdio MCP how-to:
[mcp-interactions.md](../../.agents/skills/sticky-rs/references/mcp-interactions.md).

1. Stay on splash (`pair advertise sticky-rs` from boot). Walking
   to `scene=pair` is optional (phone how-to card). After a drop
   this image advertises again without a walk.
2. Do **not** also run `monitor` during auto-PIN. Default
   `connect` takes the UART lock only while scraping a **new**
   `pair pin=`. The image reprints that line every 5 s on splash
   or the pair card until `pair ok`. `--pin` skips UART.
3. `cargo xtask remote-debug connect` (optional `--remember`).
   BlueZ **Connect**, not `Pair()`. `connect` starts a detached
   broker if needed and returns `pairing`. Poll `status` until
   `connected` or `pair failed`. Later inject / snapshot
   leaves are RPC from any terminal or `--mcp`. `serve` is an
   optional foreground log. After `pair ok` the image **holds**
   GATT when walking off the pair card. `reboot` resets the
   **embedded MCU** (not the host) and re-pairs unless
   `--no-reconnect`. `disconnect` (or serve Ctrl-C) is the only
   host-side GATT close.
4. Injects are framebuffer (`inject-touch --x --y`) or page
   (`--page`) via the gray4 hit-test inverse, not UART `p0=` /
   raw GT911. `--phase` `down` / `move` / `up` (unset = tap)
   so slides can span both insets. Product keys are `ok` /
   `page-up` / `page-down` (short press; CLI `--release` is
   the up edge; MCP `down` true = short press). Wait for
   compose before the next inject or snapshot.
5. `get-snapshot` freezes LAST DRAW plus `scene` / `hold` /
   `target_step` / expect page (`snap-<hex>.bw` / `.red` /
   page-space `.png`). Host JSON adds `pageWidth` / `pageHeight`
   from `hold` (`0`/`1` 480×800, `2`/`3` 800×480). Tap `--page`
   at that expect (PNG origin matches the page).
   CLI prints `scene=7(targets)`.
   `status` repeats last-known scene / hold / expect from the
   last snapshot (stale after inject). `logs` drains the
   Target / Scene ring. `status` `last_log` is the newest
   Target / Scene UART line (never a PIN); `target loop` is
   overwritten by the following `target show id=0`. `snapshot-ack` or
   `snapshot-clear` releases the slot. A failed get can leave
   the slot armed (`SnapshotBusy` until clear). Planes land
   under gitignored `developer-data/remote-debug/snapshots/`
   (nonce in the filename; no serial).
6. `--remember` writes factory / CH343 USB serial into
   `developer-data/remote-debug/allowlist.yaml`. Never a MAC.
   Never store the PIN. Unknown units lose the BlueZ bond on
   disconnect. After `reboot` / a device reset, UART auto-PIN
   re-pairs (leftover BlueZ LTK is stale).

Human how-to:
[README.md](README.md#remote-debug-test-instructions).

## Wi-Fi survey and SoftAP verification workflow

Survey and SoftAP are mutually exclusive: starting one stops the
other. One Wi-Fi manager task owns the mode machine (`Idle` /
`SurveyScanning` / `SurveyComplete` / `Hotspot`). Stack under
`wifi`: `esp-radio` (STA scan + SoftAP), `embassy-net`,
`edge-dhcp`, `edge-nal` / `edge-nal-embassy` (DHCP + HTTP).
Packs with `pair` (BLE stays in `pair.rs`; this path owns
`WIFI` only).

| Constant | Value |
| --- | --- |
| SSID | `sticky-rs-AP` |
| Auth | WPA2-Personal only (`sticky26`) |
| Gateway | `192.168.4.1/24` |
| HTTP | `GET /` JSON on port 80 (`device`, `scene`, `wifi.{hotspot,ssid,clients,requests}`) |
| Survey | Scan the radio's allowed channels and show the four strongest APs on glass. UART reports counts. |

WPA3/SAE is unavailable in the precompiled `esp-radio` ESP32-S3
wireless blob — do not advertise WPA3 on glass. No foreign
MAC/BSSID/IRK on UART. SoftAP UART may print the fixed demo
SSID/password. Survey glass may show truncated nearby SSIDs;
do not echo those on the wire. JSON is Sticky-shaped: no
PaperMono sku/lamp/battery and do not turn on `--features charge`
to fill a gauge field.

Walking away from SoftAP/survey does **not** auto-stop. Deep
sleep and latch power-off stop the hotspot (`sleep::is_requested`
tears it down before `Latch::release`).

Use `to_framebuffer` for tap input and the page map for the current hold.
Portrait flips framebuffer Y before the inverse map. Both landscape holds
use one OTP 180° transform. Check the visible control and the opposite
edge to catch a second active region.

Always offer the human the option to join from their own phone or PC.
Use a host STA only when the human explicitly requests that live test.

1. **Channel survey.** Walk to `scene=wifi_survey` and tap
   `[ START SURVEY ]`. Expect `wifi tap page=… hit=1` and
   `wifi_survey count=… ch1=… ch6=… ch11=… other=…`. Both START and
   the result refresh the whole panel. The card shows channel occupancy
   and the strongest APs.
2. **SoftAP and HTTP.** Walk to `scene=wifi_ap` and tap
   `[ START HOTSPOT ]`. Expect `wifi_ap state=active` on UART and
   credentials, URL, and counts on the card.
3. **Host STA check with an explicit live ask.** Use a spare adapter and
   listen with `cargo xtask monitor` via USB CDC.
   - Scan with `nmcli dev wifi list ifname IFACE` and join with
     `nmcli dev wifi connect sticky-rs-AP password sticky26 ifname IFACE`.
   - Fetch `curl -s http://192.168.4.1/`. Expect `device`, `scene`,
     and `wifi` in the JSON and `wifi_http` on UART.
   - Disconnect the adapter and check for `wifi_ap … clients=0` and a
     display refresh. Allow the SoftAP idle timeout for stations that
     leave without deauthenticating. Keep the station MAC out of logs.

Keys still walk pages. AI Voice is not a start/stop. Touch
START/STOP uses composed page coords
([`draw::wifi_action_hit`](src/draw.rs) through
[`PanelView`](../../crates/panel-view/src/lib.rs) on
[`View::from_hold`](../../crates/seeed-reterminal-sticky/src/view.rs)
then `map_touch_framebuffer` from raw
[`to_framebuffer`](../../crates/seeed-reterminal-sticky/src/touch.rs)
(Landscape0: OTP 180° only). This image opts into enclosure
holds; crate default is Native. UART prints `wifi tap page=… hit=`;
`p0=` stays `to_screen`).
Human how-to:
[README.md](README.md#wifi-test-instructions).

## Firmware examples as tutorial code

Firmware under `embassy-debug/` serves as an educational reference
and walkthrough for async Embassy on ESP32-S3. Every function,
method, struct, enum, and constant (public or private) must have
comprehensive rustdoc explaining what it does, hardware nets/buses
involved, expectations, and error handling. Include abundant in-line
comments explaining hardware register sequencing, GPIO electrical
configurations (pull-ups, input modes), bus arbitration, Embassy task
scheduling, stack buffer usage, and reset/wake-up cycles. Ground
descriptions in authoritative terminology from *The Embedded Rust Book*,
*The Rust on ESP Book*, and *The Embassy Book*.

The pair walkthrough is [src/pair.rs](src/pair.rs) (default image).
The Wi-Fi walkthrough is [src/wifi.rs](src/wifi.rs) (default image).
The remote-debug walkthrough is [src/remote_debug.rs](src/remote_debug.rs)
(`--features remote-debug` only).
Card layouts (IMU page, Koch, document legend, boxed PIN, Wi-Fi
START/STOP) are [src/draw.rs](src/draw.rs).

## Agent Documentation Standards

Maintain this file according to the [AGENTS.md standard](https://agents.md/),
and keep it portable across compatible agent clients, without assumptions
about user-specific paths or session state.
