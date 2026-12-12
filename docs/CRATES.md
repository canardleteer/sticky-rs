# Crate audit

Every third-party driver needs a recorded verdict before adoption. Catalog
presence is not a verdict: both
[drive-rs](https://tweedegolf.github.io/drive-rs/)
and
[awesome-embedded-rust](https://github.com/rust-embedded/awesome-embedded-rust)
mostly miss this board's parts, and the ones they do list are not all correct
for it.

Verdicts are **pass** (use as-is), pass-with-wrapper (use, but board
specifics stay in `seeed-reterminal-sticky`), or **fail** (write our own).

## Adopted

| Part | Crate | Version audited | Verdict | Basis |
| --- | --- | --- | --- | --- |
| GT911 touch | [`gt911`](https://crates.io/crates/gt911) | 0.3.0 | pass-with-wrapper | `Gt911Blocking::new(i2c_addr: u8)` and the async `Gt911` take an explicit address, so `0x14` is constructible — the open question from planning. Blocking and async surfaces both exist; multi-touch returns a `heapless::Vec` of up to 5 points (matches Rev.09 §1 silicon max). `init()` writes command `0` at `0x8040` and clears status `0x814E`; it does not write config RAM. `Error::NotReady` means buffer bit `0x80` is clear (idle). **Rev.09 deleted the register map** (Rev.07), so command-`0` and bit `0x80` are crate / on-unit encodings, not a Rev.09 table; Espressif `ENTER_SLEEP` is not a claim of this PDF. Power enable, the INT-during-reset address dance, and the Sticky coordinate transform stay in the board crate (`to_screen` takes the GT911 **480×800** sample). After that dance, leave GPIO21 floating (`Pull::None`; ESP32-S3 v2.2 Table 2-1 has no default pull on that pad). simple-debug writes `StatusWrite::Clear` at `Register::Status` only (no `Register::Command`); 100 kHz. embassy-debug poll is board `Register` I2C at `I2C_MAX_HZ` (crate `init()` not used); INT-low (Rev.09 §6.1) delivered `touch n=5`. Read-only `gt911 st=` cadence is board `touch::STATUS_HEARTBEAT` (`EverySecs(10)` or `Off`). 100 kHz is inside the datasheet 400 kbps cap. |
| LSM6DS3TR-C IMU | [`lsm6ds3tr`](https://crates.io/crates/lsm6ds3tr) | 0.2.2 | pass-with-wrapper | `interface` module provides **both** `i2c` and `spi` back ends, so the SPI-only examples were misleading; I2C at `0x6A` is supported. Enclosure axis mapping and the 0.70 g placement threshold stay in the board crate. Do not touch GPIO7. |
| SHT40 | [`sht4x`](https://crates.io/crates/sht4x) | 0.2.0 | **pass** | `embedded-hal` 1.0, address `0x44`. Command bytes match the Sensirion SHT4x datasheet (`Precision::High` → `0xFD` high-precision measure, `0xF6` / `0xE0` medium/low, `0x94` soft reset, `0x89` serial number). Used on silicon: a high-precision measure ACKed at `0x44` where a 1-byte read NAKed. Do not print `serial_number` from this crate. |
| PCF8563 RTC | [`pcf8563-dd`](https://crates.io/crates/pcf8563-dd) | 0.3.0 | **pass** for the register map; **do not take the crate in this workspace** (`bisync` 0.3 is yanked) | NXP Rev 11: seconds bit 7 is VL. simple-debug reads `0x02` raw. On a physical unit: seconds tick and **`vl=0`**. |
| MicroSD | [`embedded-sdmmc`](https://crates.io/crates/embedded-sdmmc) | 0.10.0 | pass-with-wrapper | Init at <= 400 kHz then raise. Shares one SPI controller with the panel, so CS arbitration is the application's job via `embedded-hal-bus`. |

The two rows that were “pending register spot-check” are closed on
silicon: `sht4x` `0xFD` printed live milli °C / milli % RH; PCF8563
VL is seconds bit 7 and read **`vl=0`** from `0x02` (no `pcf8563-dd`
in the lockfile).

## Storage adoption (2026-10-08)

The pinned versions below were checked against their crates.io release records,
packaged Cargo manifests, license files, and upstream source. All are unyanked;
the stable versions are current when checked.
The workspace requires Rust 1.100. Firmware uses ESP Rust 1.100.0.0
with the ESP HAL 1.3.0 family.

| Dependency | License / declared Rust | Verdict and required features | Maintenance evidence |
| --- | --- | --- | --- |
| [`embedded-sdmmc` 0.10.0](https://github.com/rust-embedded-community/embedded-sdmmc-rs) | MIT OR Apache-2.0 / 1.87 | pass-with-wrapper for SPI transport, optional `sd`, defaults off. Application owns CS, clocks, power and recovery; its FAT volume manager is not used. | Stable release 2026-08-10. |
| [`littlefs2` 0.8.1](https://github.com/trussed-dev/littlefs2) | MIT OR Apache-2.0 / 1.87 | pass-with-wrapper, defaults off, `alloc`. Compile-time geometry; caller chooses profile. Flush every program callback because the binding's C sync callback performs no I/O. Close files explicitly before rename. | Stable release 2026-08-08. |
| [`littlefs2-sys` 0.4.0](https://github.com/nickray/littlefs2-sys) | BSD-3-Clause / unspecified | pass-with-wrapper as littlefs2's C backend. Clang builtin headers and target C ABI must match. Xtensa enables C stubs with `tinyrlibc` and `software-intrinsics`; no tracked host header paths. | Stable release 2026-06-22. |
| [`starry-fatfs` 0.4.1-preview.2](https://crates.io/crates/starry-fatfs/0.4.1-preview.2) | MIT / 1.65 | pass-with-wrapper, imported as `fatfs`, defaults off, `alloc`, `lfn`, `unicode`. Supports no_std byte streams. Explicit file flush and filesystem unmount required; upstream Drop attempts unmount. Our poisoned stream suppresses cleanup device I/O after failure. FAT bulk data is replaceable. | Preview released 2026-02-06; no stable release published. Pin exactly and retain fault tests before changing it. |
| [`hadris-storage` / `hadris-io` 2.5.0](https://github.com/hxyulin/hadris) | MIT / 1.88 | pass-with-wrapper, defaults off; storage enables `sync`. Supplies synchronous managed-media traits without board resources or implicit bus locks. | Stable releases 2026-10-03. |
| [`gpt_disk_types` 0.16.1 / `gpt_disk_io` 0.17.0](https://github.com/google/gpt-disk-rs) | MIT OR Apache-2.0 / 1.81 and 1.85 | pass-with-wrapper, defaults off. Codecs validate CRCs; our wrapper additionally checks bounds, primary/backup placement, usable ranges and unique nonzero GUIDs. Caller supplies the 16 KiB entry-array buffer. | Stable releases 2025-04-01 / 2026-10-01. Upstream explicitly disclaims official Google product support. |

These permissive licenses are compatible with this workspace's MIT
license; retain upstream notices when distributing the C backend.
The FAT preview requires review and renewed failure tests before upgrades.
The original [`fatfs` 0.3.6](https://github.com/rafalh/rust-fatfs) release
(2023-01-17) lacks this fork's no_std feature surface. `embedded-sdmmc`'s FAT
manager remains useful for the read-only diagnostic; the byte-stream adapter
lets the storage library use the same device and partition contracts for both
filesystems. Raw `littlefs2` callbacks are insufficient here because sync is a
no-op. No filesystem engine can guarantee the consumer card controller's
undocumented power-loss behavior.

Supporting storage dependencies use embedded-hal, embedded-io 0.7, SHA-256,
serde with `derive`/`alloc`, and serde-json-core 0.7.0. Defaults are disabled where
needed for no_std; JSON and hashing buffers have explicit bounds. SHA-256
detects corruption; publisher authentication requires a separate policy.

## Rejected

| Crate | Version | Why |
| --- | --- | --- |
| [`bq27xxx`](https://crates.io/crates/bq27xxx) | 0.0.2 | Targets BQ27426/427, which are **Impedance Track** gauges. The Sticky carries a BQ27220, a **CEDV** gauge — different data memory and different maintenance model. Wrong family, not merely incomplete. |
| [`ssd1677`](https://crates.io/crates/ssd1677) | 0.1.0 | Black/white(/red) skeleton with no four-gray path. This panel needs dual-plane writes plus OTP (or an optional panel-specific 105-byte LUT). Also occupies the obvious crate name, hence `ssd1677-gray4`. |
| [`ssd1677-driver`](https://crates.io/crates/ssd1677-driver) | 0.1.0 | Same gap as above. |
| [`epd-waveshare`](https://crates.io/crates/epd-waveshare) | — | Different controller and panel families; its waveform assumptions do not transfer. |
| [`ssd1675`](https://crates.io/crates/ssd1675) | — | Different controller. Byte-addressed windowing assumptions do not hold for SSD1677's 10-bit address units. |
| [`lsm6ds3trc`](https://crates.io/crates/lsm6ds3trc) | 0.1.0 | Not needed: `lsm6ds3tr` already supports I2C. Fewer dependencies beats a second candidate at 0.1.0. |
| [`btleplug`](https://crates.io/crates/btleplug) | — | Cross-platform BLE **GATT** central only. No pairing-agent / DisplayOnly passkey API. Cannot complete the embassy-debug pair sit. |

## Written here

| Crate | Why not off the shelf |
| --- | --- |
| [`bq27220`](../crates/bq27220) | No correct crate exists for this CEDV part. Reads are safe, writes are hazardous, so the split matters more than convenience. |
| [`ssd1677-gray4`](../crates/ssd1677-gray4) | Four-gray on mono film via dual planes plus OTP (optional MCU LUT) is the whole point, and no existing crate does it. |
| [`bq25616`](../crates/bq25616) | A GPIO-only charger has no I2C driver to adopt; the value is making active-low `/CE` impossible to get wrong (`Drop` parks, VBUS interlock, `hold_disabled`). |
| [`panel-view`](../crates/panel-view) | No crates.io trait pairs draw remap, touch remap, enclosure landmarks, and in-plane hold. Board crates implement it; UI talks to the trait. Last-compose (`ExpectedFrame` / `PanelCapture`) and tagged taps (`TouchSource` / `PanelTouchAlign`) are companions, not methods on `PanelView`. Typed spaces and `HitRect` stay on the board crate. |
| [`seeed-reterminal-sticky`](../crates/seeed-reterminal-sticky) | No board crate exists for this product. Owns `DigitizerSample` / `FramebufferPoint` / `GlassPoint` / `PagePoint` / `HitRect` so UART `p0=` cannot compile as a gray4 hit-test. |
| [`simple-debug`](../crates/simple-debug) | UART heartbeat, GPIO edges, and [`IdleListen`](../crates/simple-debug/src/idle.rs) for unattended `vet-idle-log`. Host-tested because the Xtensa image cannot run `cargo test` on the host compiler. |
| [`embassy-debug`](../crates/embassy-debug) | Timestamped button / touch / IMU / mic / radio / BLE pair-card / Wi-Fi survey + SoftAP / touch-validation (`target show` / `hit` / `miss` / `loop`) / read-only SD identify / charge-sit lines and [`IdleListen`](../crates/embassy-debug/src/idle.rs) for unattended `vet-idle-log`. `--features remote-debug` appends `src=phys` / `src=syn` on `touch` lines, `src=syn` on synthetic `btn` edges, and `snap` / `touch drop` lines; default image omits those tokens. Host-tested because the Xtensa image cannot run `cargo test` on the host compiler. |
| [`embedded-storage-volume`](../crates/embedded-storage-volume) | Reuses upstream engines with partition bounds, failure poisoning, explicit shutdown, commit policy, correlated receipts and bounded package verification. Devices, buffers and synchronization belong to the caller. |
| [`remote-debug-wire`](../crates/remote-debug-wire) | Transport-agnostic protobuf codec (`Envelope`, inject, one frozen snapshot slot, `ControlLayout`) plus documented GATT UUIDs and ATT reassembly. UART stays plaintext. Generated `buffa` types are committed so host and firmware clippy stay offline. Git dep (`publish = false`). |
| [`remote-debug-peripheral`](../crates/remote-debug-peripheral) | Device-side Envelope dispatch (`Device`) and optional Trouble `RemoteDebugService` (`gatt`). No esp-hal. The image owns LAST planes and the radio. Git dep (`publish = false`). |
| [`remote-debug-host`](../host/remote-debug-host) | Generic Linux BLE central for those framed envelopes. No clap, no UART, no Sticky pins. Other codebases implement the same GATT UUIDs after their own pairing policy. Git dep (`publish = false`). |
| [`remote-debug-broker`](../host/remote-debug-broker) | ConnectRPC owner that holds 0..N `Session`s keyed by advertise name (never a MAC). Loopback HTTP + endpoint file. No clap, no UART, no Sticky pins. Callers pass a `SpawnSpec` (exe + argv) and an opener; they do not take `xtask`. Git dep (`publish = false`). |

## Infrastructure

`remote-debug-wire` uses [`buffa`](https://crates.io/crates/buffa) 0.9.2
(`default-features = false` → `no_std` + `alloc`) and locates official
`buf` via [`buf-tools`](https://crates.io/crates/buf-tools)
`1.75.0` when `REGEN_PROTO=1`. That is infrastructure for the
codec, not a chip-driver verdict. Do not add `buffa` to `panel-view`.

The host broker uses ConnectRPC 0.10.0 and `connectrpc-codegen` 0.10.0.
That runtime includes the fix for
[RUSTSEC-2026-0304](https://github.com/connectrpc/connect-rust/pull/313).
`REGEN_PROTO=1` selects plugins from versioned directories under
`target/proto-plugins/`.

`sticky-host` uses [`espflash`](https://crates.io/crates/espflash) 4.7 as a
library (`default-features = false`, feature `serialport`).
[`cargo-espflash`](https://crates.io/crates/cargo-espflash) is the Cargo
plugin binary wrapping that crate; it has no library target. Do not enable
espflash's `cli` feature (no SemVer). Never call the full-chip erase APIs.
`cargo xtask` is clap over `sticky-host`.

Both firmware images use `esp-hal` 1.3.0, `esp-println` 0.19.0,
`esp-backtrace` 0.21.0, `esp-bootloader-esp-idf` 0.7.0, and
`esp-alloc` 0.12.0. `embassy-debug` adds `esp-rtos` 0.5.0 and pins
`esp-radio` to 1.0.0-rc.0. The shared registry sources avoid `links` conflicts.
The `dev` and `release-fw` profiles optimize the HAL at level 2 for
code that runs while caches are suspended.
`esp-bootloader-esp-idf` supplies `esp_app_desc!()` for the factory
ESP-IDF second-stage bootloader and host-only `save-image`. Do not
`--merge`. `esp-alloc` supports `lsm6ds3tr`'s `alloc` dependency.

BLE uses [`TrouBLE revision 866ee711`](https://github.com/embassy-rs/trouble/tree/866ee711c14f9d4011ca7079c5c4af0f64a1f1bb)
with matching macros and `bt-hci` 0.11. Released TrouBLE 0.8.0 retains
an older vulnerable crypto chain. The pinned revision uses
[`Embassy crypto revision bd35bd7a`](https://github.com/embassy-rs/embassy/tree/bd35bd7a7d19147c8bcae9c2eda99b25e597294c).
The software AES/CMAC/P-256 backend follows its ESP example. An explicit
ChaCha12 RNG provider is seeded with four controller `LeRand` replies
before stack construction. Entropy errors stop pairing; there is no
fixed seed fallback. DisplayOnly passkeys and connection-local RAM
bonds stay unchanged. No factory NVS writes.

Default `pair` advertises only on the pair card; `remote-debug` also
advertises from splash and holds the paired GATT after leaving.
Default `wifi` uses `embassy-net` 0.9.1, `edge-dhcp` 0.8.1,
`edge-nal` 0.7, and `edge-nal-embassy` 0.9.1 for SoftAP DHCP and
`GET /` JSON. Wi-Fi uses the radio's world-safe country default (`01`)
with 802.11d. Firmware sets the previous queue limits (5 RX, 3 TX),
three-frame burst, and 5 dBm TX cap explicitly. The exclusive `radio` sit
remains scan-only.

The lockfile selects the newest compatible releases within these
upstream constraints and Rust 1.100, including `az` 1.2.1, `fixed` 1.29.0,
and `generic-array` 0.14.7. Audit reports zero vulnerabilities. It reports
maintenance warnings for transitive `paste` (RUSTSEC-2024-0436) and
`unsafe-libyaml` (RUSTSEC-2024-0449) and soundness warnings for transitive
`heapless` 0.8.0. Keep those warnings visible in `cargo xtask ci`.

A host pair sit on a physical unit used BlueZ D-Bus **Connect** plus
a KeyboardOnly `RequestPasskey` (UART `pair pin=` then `pair ok`).
Do not call BlueZ `Pair()` while the image’s `request_security()` is
in flight. [`bluer`](https://crates.io/crates/bluer) 0.17.4
(`bluetoothd`) wraps that on Linux in `remote-debug-host` (in the
lockfile). Do not wrap `bluetoothctl`.
`cargo xtask remote-debug --mcp` uses
[`rmcp`](https://crates.io/crates/rmcp) 3.13.0
(`server`, `macros`, `schemars`, `transport-io`) on that subtree
only — never the full xtask CLI (flash-app / restore stay out of
MCP). clap still parses argv (`--mcp` is a clap flag). This is an
intentional override of the rust-cli skill’s clap-mcp default:
MCP is a subset surface, not the whole CLI tree. Always-on in
xtask (`publish = false`). That is infrastructure, not a
chip-driver verdict. This release includes the fix for
[RUSTSEC-2026-0462](https://rustsec.org/advisories/RUSTSEC-2026-0462).
`sticky-host` serializes backup and learn-UART YAML with
[`noyalib`](https://crates.io/crates/noyalib) 0.0.65 and Serde 1.0.230.
Operator prompts use [`anstyle`](https://crates.io/crates/anstyle)
1.0.15 and [`anstream`](https://crates.io/crates/anstream) 1.0.1 (`anstream`
honors TTY, `NO_COLOR`, and `CLICOLOR`).
[`rustix`](https://crates.io/crates/rustix) 1.1.6 (`termios`) puts the
operator TTY in cbreak so `learn-uart` can skip a wait on `s` without Enter
(no `unsafe` in sticky-host).

`embedded-hal` 1.0, `embedded-hal-async`, `embedded-hal-bus`,
`embedded-graphics-core`, and dev-only `embedded-hal-mock` (with
`default-features = false, features = ["eh1", "embedded-hal-async"]` so the
0.2 and `embedded-time` shims stay out of the graph).

## Counts

5 adopted from crates.io, 7 explicitly rejected, 9 written here.
