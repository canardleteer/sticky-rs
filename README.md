# `sticky-rs`

> **Embedded Rust Tooling & Crates for the [Sticky](https://www.seeedstudio.com/sticky/docs/)**

> [!IMPORTANT]
> This repository is not currently stable. It is being built as we
> confirm hardware capabilities and code.

## Seeed Studio reTerminal Sticky in Rust

- Host tools are: `cargo xtask` over `host/sticky-host`.
  - The goal here is that we can create a `sticky-cli`, but for now,
    `cargo xtask` is more efficient for development.
- **Read [docs/SAFETY.md](docs/SAFETY.md) before flashing or probing a unit.**
  - A mistake can destroy factory NVS (per-unit RF calibration), the
    fuel-gauge OTP, or the panel.
- [Getting started](docs/getting-started.md) (host verify, Xtensa, firmware
  install & run).
- [Snapshot HOWTO](docs/firmware-snapshot-management.md).
  - I highly recommend snapshotting the original firmware, before first use.
- [Hardware details](.agents/skills/seeed-sticky-hardware/SKILL.md).
  - The pin map, rails, vendoring of datasheets, etc.
- All other relevant and useful docs, should live in [`docs/`](./docs)

> [!IMPORTANT]
>
> Anything we haven't written a test for to confirm behavior is likely
> still misaligned. We keep a list of ["Not yet confirmed"](https://github.com/canardleteer/sticky-rs/blob/main/.agents/skills/seeed-sticky-hardware/resources/not-yet-confirmed.md#not-yet-confirmed)
> measurements, so we can continue building tests.

## Firmware Examples

Both debug images are examples for testing board features on the Sticky.

<div align="center">
  <img src="docs/assets/first-ferris.png"
       alt="embassy-debug splash on a physical unit, USB-C down"
       width="360">
</div>

- [plain](./firmware/simple-debug)
  - [quick install](./docs/getting-started.md#path-a--without-embassy-simple-debug)
- [embassy-rs](./firmware/embassy-debug)
  - [quick install](./docs/getting-started.md#path-b--with-embassy-embassy-debug)

## cargo xtask

Run `cargo xtask <subcommand>` from the repo root. `cargo xtask --help`
lists flags. See [Getting started](docs/getting-started.md) for toolchain
setup and [Crate choices](docs/CRATES.md) for dependency rationale.

Live commands take `--port` or `ESPFLASH_PORT`; if unset they need
exactly one QinHeng CH343 (`1a86:55d3`).

| Command | UART? | Summary |
| --- | --- | --- |
| `detect-connected` | no, unless `--probe` | List Sticky CH343 nodes. `--probe` opens the UART |
| `backup-factory-firmware` | live dump yes; `--import` no | Classify then store: known factory → `developer-data/backups/original/<serial>/` (write-once, then sealed read-only); else `--name` capture under `developer-data/backups/captures/<unit-id>/<slug>/`. Alias `backup-firmware`. `--as-original` for uncertain stock under `original/`. `--import` refuses `--port` |
| `confirm-factory-firmware` | yes | Compare live flash to that unit's original, or `--capture SLUG` |
| `restore-factory-firmware` | yes | write-bin that unit's original or `--capture` (`--yes`). Never a full-chip erase |
| `flash-app` | yes | write-bin `--image FILE` into factory `app0` only. Requires a matching original/capture, or `--force --yes` for an externally held backup with known-disabled security and a validated live table/image. Does not compile |
| `learn-uart` | yes | UART heartbeat vet plus skippable human steps |
| `learn-uart-only` | yes | Same session, only named groups |
| `diff-learn-uart` | no | Host-only compare of two reports or factory serials |
| `vet-idle-log` | no | Host-only. Check a `monitor` capture for unattended embassy-debug or simple-debug tokens |
| `build-fw` | no | Host-only. `cargo +esp` + `save-image` for `simple-debug` or `embassy-debug`. Default embassy-debug includes `pair` + `wifi` + `storage`. `--features operator` / `mic` / `radio` / `pair` / `wifi` / `spi20` / `sd` / `charge` / `remote-debug` / `storage-test` |
| `ci` | no | Host tests and lints, Xtensa Clippy, Markdown and protobuf lint, dependency checks and audit. `--release-firmware` also builds and validates four ESP32-S3 app payloads against factory `app0` |
| `monitor` | yes | UART0 at 115200 |
| `remote-debug` | live BLE; UART on auto-PIN | Encrypted GATT after DisplayOnly pair. `connect` starts a detached ConnectRPC owner and returns `pairing`; poll `status` until `connected` (CLI `--wait` polls). Inject / snapshot / `logs` / `list-targets` are RPC. `get-snapshot` JSON includes the page PNG path and `pageWidth` / `pageHeight` from `hold`. `disconnect` drops one GATT session (empty map also shuts the owner down). `serve` is an optional foreground log. `storage` controls status, provisioning, verification, stress, rail recovery, quiescence and package staging; commands report their own completion. `reboot` drains storage before resetting the embedded MCU; `--force` bypasses that barrier. `--mcp` is the same client, this subtree only |

## License

Sources in this repository are licensed under the MIT license. See
[LICENSE](LICENSE).

Seeed, reTerminal, Sticky, Espressif, and other product or company names are
trademarks of their respective owners. This project does not claim those
marks or their copyrights, and is not affiliated with or endorsed by those
owners.

Persistent SD storage and recovery recipes: [storage guide](docs/storage.md).
The default Embassy image uses littlefs state/update volumes and FAT32 bulk
data on a shared Core 1 SPI owner. Formatting is explicit; mount never formats.
