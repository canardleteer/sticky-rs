---
name: sticky-rs
description: >-
  Use when working in the sticky-rs repository: cargo xtask, build-fw, ci,
  flash-app, learn-uart, learn-uart-only, monitor, remote-debug storage,
  backup / confirm / restore, the UART session lock, uhubctl USB power reseat,
  crate layout,
  clap / espflash host CLI rules, or
  this repository's Rust path on the Seeed reTerminal Sticky. Board pins,
  rails, and datasheets live in the sibling seeed-sticky-hardware skill —
  read that first for wiring.
---

# sticky-rs

Host tools and Rust software path for **sticky-rs** (and the sundries-sticky
xtask subset that reuses sticky-host / remote-debug-host). Board wiring,
enclosure, and datasheets are
[`seeed-sticky-hardware`](../seeed-sticky-hardware/SKILL.md). Read that
skill first for pins and rails. Do not mix a stack’s APIs into the pin map.

**sundries-sticky differences:** advertise name `sundries-sticky`; build with
`cargo xtask build-fw --features remote-debug`; flash via sticky-rs
`flash-app`. Never open `/dev/ttyACM*` for app UART — use CDC listen (see
root [AGENTS.md](../../../AGENTS.md#ch343-uart-do-not-break-acm)).

This repository is **host-verified by default**. Landing xtask source is not
permission to open a port. Do not open a UART unless the human **explicitly
asked to run** a live command on a device in that message. The always-on
copy of that gate is the root `AGENTS.md`.

Use the [workspace manifest](../../../Cargo.toml) for the Rust minimum and the
[CI workflow](../../../.github/workflows/ci.yml) for the toolchain pins.
See [crate choices](../../../docs/CRATES.md) for dependency rationale.

Use `cargo xtask ci --release-firmware` to run the gate and validate the
four linked ESP32-S3 app payloads against factory `app0`. For upstream host
and firmware differences awaiting verification, see the
[NYK divergences](../seeed-sticky-hardware/resources/not-yet-confirmed.md#nyk-divergences).

## How to read this skill

1. **xtask** — [references/xtask.md](references/xtask.md). Command catalog,
   monitor flags, UART session lock, `ESPFLASH_PORT`, no Cargo runner.
   stdio MCP (`cargo xtask remote-debug --mcp`):
   [interface and verification](references/mcp-interactions.md).
   Snapshot how-to:
   [firmware-snapshot-management.md](../../../docs/firmware-snapshot-management.md).
   Git consumer (second firmware / host, no crates.io):
   [references/remote-debug-consumer.md](references/remote-debug-consumer.md).
2. **Draw and hit-test** —
   [draw-and-touch.md](../seeed-sticky-hardware/references/draw-and-touch.md)
   (board facts) plus this crate’s
   `DigitizerSample` / `FramebufferPoint` / `GlassPoint` /
   `PagePoint`, `HitRect`, and `View::hit_raw` /
   `View::hit_framebuffer`. Remote-debug inject is
   `FramebufferPoint`, not UART `p0=`.
3. **Rust firmware** — [references/rust.md](references/rust.md). `esp-hal`
   vs `esp-idf-hal`, `build-fw` then `flash-app`, crate verdicts. In-tree
   Xtensa images live under `firmware/`.
4. **Layout** — [references/layout.md](references/layout.md). Workspace
   paths, clap/espflash/MSRV, lockfiles, crate README URLs.

Hardware facts and source precedence:
[`seeed-sticky-hardware`](../seeed-sticky-hardware/SKILL.md#authority).

## Do not connect unless asked

Discovery and flash I/O go through `cargo xtask`, not bare `espflash`,
`esptool`, `idf.py flash`, or PlatformIO upload. Do not run those tools,
`probe-rs`, or `cargo xtask` against hardware unless the human asked to run
that live command:

- Live: `detect-connected --probe`, live `backup-factory-firmware`,
  `confirm-factory-firmware`, `restore-factory-firmware`, `flash-app`,
  `learn-uart`, `learn-uart-only`, `monitor`, `remote-debug`,
  `remote-debug --mcp`
- Host-only (no UART): `detect-connected` without `--probe`,
  `backup-factory-firmware --import`, `diff-learn-uart`, `vet-idle-log`,
  `build-fw`, `ci`

When a live ask is present, the **only** in-repo device I/O is `cargo xtask`
as catalogued in [xtask.md](references/xtask.md). `flash-app` does not
compile; `cargo xtask build-fw` first. Host BLE pairing (BlueZ **Connect**
against advertise name `sticky-rs`, not `bluetoothctl pair`) is a
separate live ask; see
[Bluetooth testing options](../../../AGENTS.md#bluetooth-testing-options).
`remote-debug` / `remote-debug --mcp` is a separate live BLE ask
(and UART when auto-PIN scrapes `pair pin=`); see
[Remote-debug testing options](../../../AGENTS.md#remote-debug-testing-options).
A host SoftAP check (`nmcli` join `sticky-rs-AP` / `curl` on
`192.168.4.1`) is a separate live ask; see
[Wi-Fi SoftAP testing options](../../../AGENTS.md#wi-fi-softap-testing-options).

If a missing or stuck CH343 blocks an explicit live ask, an already-configured
host USB power reseat is recovery for that ask. An explicit request to reset
or reseat the Sticky also permits it. The current documented path is Linux
`uhubctl`; it is the narrow host-side exception to the `cargo xtask` device-I/O
path, not a flash or UART alternative. Use only the exact, previously resolved
hub location and port; never use the default/all ports or `-f`, and never
cycle during a flash, backup, restore, or another write. Stop UART owners
first. The hub must actually cut per-port VBUS, and Linux permissions must be
configured. Validate a new setup with timestamped explicit off/observe/on
steps because an agent may inspect the port only after an atomic cycle has
already completed. Routine recovery, cross-platform extension guidance, and
the prohibition on tracked host topology are in
[USB power reseat](../../../AGENTS.md#usb-power-reseat).

A device may be attached for unrelated reasons; ignore it.

## Crate and firmware map

| Path | Role |
| --- | --- |
| `crates/*` | Default-members. Host-testable, `no_std` / format crates |
| `host/sticky-host/` | Host library (`publish = true`, not crates.io yet). Live methods take the UART lock; callers pass `Layout`. Sticky remote-debug desk (UART PIN, allowlist, PNG); wraps the generic broker |
| `host/remote-debug-host/` | Workspace BLE central. On Linux it uses BlueZ Connect through `bluer`. `sticky-host` owns the UART path |
| `host/remote-debug-broker/` | Workspace ConnectRPC owner for GATT sessions keyed by advertise name. Clients discover the loopback endpoint in `remote-debug.connect`. The host tools provide `SpawnSpec` |
| `protos/` | Shared IDL + `buf lint`. Committed gen; `REGEN_PROTO=1` rewrites |
| `xtask/` | Clap front-end at the repo root (`cargo xtask`, `publish = false`). `remote-debug --mcp` is this subtree only |
| `developer-data/` | Gitignored private / personalized files. Sealed per-unit originals under `developer-data/backups/`; learn-uart YAML under `uart-inspection-records/<serial>/`; confirm reports under `confirm-records/<serial>/`; remote-debug allowlist and snapshot planes under `remote-debug/`. Private scratch notes stay here too. Not in git |
| `firmware/*` | Xtensa images. Workspace members, not default-members. `build-fw` looks them up by package name. [Firmware examples as tutorial code](../../../firmware/AGENTS.md#firmware-examples-as-tutorial-code) |

Chip drivers (`bq25616`, `bq27220`, `ssd1677-gray4`) stay MCU-agnostic.
`panel-view` is the shared canvas trait plus last-compose / tagged-touch
companions (remap only; no `HitRect`). `remote-debug-wire` is the
protobuf codec plus documented GATT UUIDs / ATT reassembly for an
insecure desk snapshot / inject (UART stays plaintext).
`remote-debug-peripheral` is device-side Envelope dispatch
(optional Trouble GATT). `remote-debug-host` is the generic Linux
central. `remote-debug-broker` is the ConnectRPC owner process. Board pins,
latch, rails, and typed spaces
(`DigitizerSample`, `FramebufferPoint`, `GlassPoint`,
`PagePoint`, `HitRect`) belong in `seeed-reterminal-sticky`.

Never `bq27xxx` (wrong gauge family). Never a generic SSD1677 four-gray LUT.
Never commit a MAC, serial number, USB serial string, NVS blob, or flash
image. Never add a Cargo `runner`.

## Persistent storage

Read [storage guide](../../../docs/storage.md) and the storage adoption rows
in [CRATES.md](../../../docs/CRATES.md). Default Embassy enables `storage`
with pair/Wi-Fi. `remote-debug storage` provides correlated completion,
quiescence, explicit provisioning and validated staging; `storage-test` adds
confirmed interruption/timed-sleep controls. Keep all physical trial logs
private. `flash-app --force --yes` requires known-disabled security flags,
a validated live table and a complete valid ESP32-S3 image. It writes only app0.
Use the [storage evidence](../../../docs/storage.md#physical-validation) to
distinguish recovery after resets and SD interruption from true MCU power loss.
