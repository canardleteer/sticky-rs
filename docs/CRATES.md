# Crate choices

Record a verdict before adopting a third-party driver. **Pass** means use
as-is. **Pass with wrapper** means the caller retains responsibility for the
board protocol. **Reject** means use a different implementation.

Use the [workspace manifest](../Cargo.toml), package manifests, and
[lockfile](../Cargo.lock) for requirements and resolved dependencies.

## Drivers

| Part | Crate | Verdict | Basis |
| --- | --- | --- | --- |
| GT911 touch | [`gt911`](https://crates.io/crates/gt911) | Pass with wrapper | Blocking and async drivers accept explicit addresses and report up to five contacts. The board owns power, reset, address selection, and coordinate transforms. The Embassy image reads registers through the board API. See [GT911 bring-up](../.agents/skills/seeed-sticky-hardware/references/touch.md). |
| LSM6DS3TR-C IMU | [`lsm6ds3tr`](https://crates.io/crates/lsm6ds3tr) | Pass with wrapper | The driver supports I2C at `0x6A`. The board owns enclosure axis mapping, the placement threshold, and shared GPIO7. |
| SHT40 | [`sht4x`](https://crates.io/crates/sht4x) | Pass | The measurement commands match the Sensirion datasheet. The high-precision command ACKs at `0x44` on the Sticky. Keep the sensor serial out of logs. |
| PCF8563 RTC | [`pcf8563-dd`](https://crates.io/crates/pcf8563-dd) | Register map only | The dependency graph uses yanked `bisync`. The firmware reads the seconds register and its voltage-low bit directly using NXP's map. |
| MicroSD | [`embedded-sdmmc`](https://crates.io/crates/embedded-sdmmc) | Pass with wrapper | Initialize at or below 400 kHz. The application owns power and CS arbitration for the shared panel SPI bus through `embedded-hal-bus`. |

## Storage adoption

| Dependency | License | Contract |
| --- | --- | --- |
| [`littlefs2`](https://github.com/trussed-dev/littlefs2) | MIT OR Apache-2.0 | Build with `alloc` and caller-supplied geometry. Flush every program callback because the binding's sync callback performs no I/O. Close files explicitly before rename. |
| [`littlefs2-sys`](https://github.com/nickray/littlefs2-sys) | BSD-3-Clause | Match Clang's builtin headers and target C ABI. Xtensa uses the `tinyrlibc` and `software-intrinsics` C stubs. Keep local Clang paths in the build environment. |
| [`starry-fatfs`](https://crates.io/crates/starry-fatfs) | MIT | The `fatfs` alias supplies no_std byte streams with long-name support. Flush and unmount explicitly. A poisoned stream blocks cleanup I/O on drop. Review the preview API and rerun fault tests before upgrading. |
| [`hadris-storage` and `hadris-io`](https://github.com/hxyulin/hadris) | MIT OR Apache-2.0 | Use the synchronous managed-media contracts. The caller owns hardware resources and synchronization. |
| [`gpt_disk_types` and `gpt_disk_io`](https://github.com/google/gpt-disk-rs) | MIT OR Apache-2.0 | Use codecs for GPT CRCs and validate partition bounds, table placement, and unique nonzero GUIDs in the wrapper. The caller supplies the 16 KiB entry buffer. |

Retain upstream license notices when distributing the C backend.
Use `embedded-sdmmc`'s FAT manager for the read-only diagnostic. Managed
storage uses the FAT byte-stream adapter so both filesystems share the same
partition and media contracts. See the [storage guide](storage.md) for
durability, validation, and staging requirements.

## Rejected

| Crate | Reason |
| --- | --- |
| [`bq27xxx`](https://crates.io/crates/bq27xxx) | Targets Impedance Track gauges. The Sticky's BQ27220 uses CEDV and a different data-memory interface. |
| [`ssd1677`](https://crates.io/crates/ssd1677) and [`ssd1677-driver`](https://crates.io/crates/ssd1677-driver) | The Sticky requires dual-plane four-gray writes using the panel OTP waveform. |
| [`epd-waveshare`](https://crates.io/crates/epd-waveshare) and [`ssd1675`](https://crates.io/crates/ssd1675) | Their controllers, address units, or waveform assumptions differ from this panel. |
| [`lsm6ds3trc`](https://crates.io/crates/lsm6ds3trc) | The adopted IMU driver already supports the board's I2C interface. |
| [`btleplug`](https://crates.io/crates/btleplug) | Its GATT central API lacks the host pairing-agent callbacks for entering the Sticky's displayed passkey. |

## In-tree drivers and adapters

- `bq27220` separates safe gauge reads from hazardous maintenance operations.
  `bq25616` controls the charger's active-low `/CE` with VBUS interlock and
  explicit disabled parking.
- `ssd1677-gray4` implements dual-plane grayscale with the panel's OTP
  waveform. Keep LUT provenance requirements in the [safety guide](SAFETY.md).
- `panel-view` shares draw and touch remaps, enclosure landmarks, and hold
  state. `seeed-reterminal-sticky` owns the board pins and typed coordinate
  spaces used for hit testing.
- `simple-debug` and `embassy-debug` provide host-testable UART line formats
  and idle-log validation. The Xtensa packages own hardware I/O.
- `embedded-storage-volume` wraps filesystem engines with partition bounds,
  explicit shutdown, failure poisoning, and bounded package verification.
- `remote-debug-wire` owns the codec, UUIDs, framing, and snapshot protocol.
  `remote-debug-peripheral` dispatches requests. `remote-debug-host` owns BLE
  transport and `remote-debug-broker` owns the ConnectRPC session map.

## Infrastructure

- The firmware images share a compatible ESP HAL family to avoid
  `links` conflicts. HAL code that runs while caches are suspended needs the
  optimization configured in the workspace manifest. The application
  descriptor comes from `esp-bootloader-esp-idf`.
- The firmware pins compatible TrouBLE and Embassy crypto revisions together.
  Review the pairing API and crypto dependency graph when changing either. Seed
  the software crypto provider with controller `LeRand` before building the
  stack. Entropy failure stops pairing. Bonds live in RAM.
- The host wraps `bluer` with its own BlueZ KeyboardOnly agent. Use D-Bus
  Connect and a fresh UART `pair pin=` for `RequestPasskey`.
  [Pairing workflow](../firmware/embassy-debug/AGENTS.md#bluetooth-pairing-verification-workflow)
- `sticky-host` uses the `espflash` library's serial backend with defaults
  off. Keep its CLI feature disabled. `xtask` parses commands with clap and
  exposes the remote-debug leaves through the [stdio MCP interface](../.agents/skills/sticky-rs/references/mcp-interactions.md).
- The protobuf bindings are committed for host and firmware builds. Use
  `REGEN_PROTO=1` to regenerate them with the plugins defined in
  [build_support.rs](../protos/build_support.rs).
- Use `cargo xtask ci` for advisory checks and keep audit warnings visible.
