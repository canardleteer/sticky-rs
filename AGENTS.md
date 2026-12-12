# sticky-rs

Board contract, host tools, and safety notes for the Seeed Studio
reTerminal Sticky. Xtensa images live under `firmware/` (workspace
members, not default-members).

## Hardware safety (read before writing code)

1. **Never erase this board's flash.** No `erase-flash`, no full-chip erase.
   Do not write below `0x90000` except a restore of **that same unit's**
   original or `--capture`. The factory NVS holds per-unit Wi-Fi RF
   calibration, device identity, and persisted gauge state; lost `nvs` is
   not regenerable by hobby tools.
2. **No e-paper waveform may be invented.** The Sticky's confirmed path is
   panel **OTP** sequences (no MCU `0x32` write). Do not add a default
   105-byte LUT without recorded provenance and a compatible license.
   Identify the fitted controller before using the SSD1677 path. The
   [SSD2677 qualification](.agents/skills/seeed-sticky-hardware/resources/not-yet-confirmed.md#nyk-ssd2677-panel)
   tracks Seeed's updated module.
3. **Fuel gauge writes stay off.** Reads are safe; unseal, `CFGUPDATE`, and
   Full Charge Capacity writes are not, and the OTP is one-time.
4. **Latch power first, release deliberately.** GPIO45 then GPIO46 high before
   logs or buses.

Full hazard table: [docs/SAFETY.md](docs/SAFETY.md). Board facts and source
precedence:
[seeed-sticky-hardware](.agents/skills/seeed-sticky-hardware/SKILL.md).
`docs/SAFETY.md` and [docs/DATASHEETS.md](docs/DATASHEETS.md) are
symlinks into that skill (`references/safety.md`,
`resources/datasheets.md`). Edit the skill files; rumdl lints those
pages and excludes the symlinks. Host tools:
[sticky-rs](.agents/skills/sticky-rs/SKILL.md)
(`sticky-host` is the library; `cargo xtask` is the clap front-end).

## Layout

| Path | Role |
| --- | --- |
| `crates/*` | Default-members. Host-testable `no_std` |
| `host/*` | Default-members. `host/sticky-host/` is the host library |
| `xtask/` | Default-member at the repo root (`cargo xtask`) |
| `firmware/simple-debug` | Workspace member, not a default-member |
| `firmware/embassy-debug` | Workspace member, not a default-member. Panel is always on |

Host verify uses default-members. rust-analyzer excludes the two firmware
packages via [rust-analyzer.toml](rust-analyzer.toml). Full path table:
[sticky-rs layout.md](.agents/skills/sticky-rs/references/layout.md).
Fresh-start how-to: [docs/getting-started.md](docs/getting-started.md).
Some directories also have a topical `AGENTS.md`; the nearest file wins
on conflict with this one.

## Do not connect to a physical device

This repository is **host-verified by default**. Landing xtask source is not
permission to open a port. Discovery and flash I/O go through `cargo xtask`,
not bare `espflash`, `esptool`, `idf.py flash`, or PlatformIO upload. Do not
run those tools, `probe-rs`, or `cargo xtask` against hardware unless the
human **explicitly asked to run** that live command on a device in that
message (`detect-connected --probe`, live `backup-factory-firmware`,
`confirm-factory-firmware`, `restore-factory-firmware`, `flash-app`,
`learn-uart`, `learn-uart-only`, `monitor`, `remote-debug`, or
`remote-debug --mcp`). Host-only xtask
(`detect-connected` without `--probe`, `backup-factory-firmware --import`,
`diff-learn-uart`, `vet-idle-log`, `build-fw`, `ci`) does not open a
UART. `remote-debug` is live BLE; default `connect` takes the UART lock
only while scraping a new `pair pin=` when a Sticky CH343 is present.
An explicit live ask also permits an already-configured host USB power
reseat when a missing or stuck CH343 blocks that ask. An explicit request
to reset or reseat the Sticky permits the same recovery. Do not power-cycle
a merely attached device outside either case.

When a live ask is present, the **only** in-repo device I/O is `cargo xtask`.
Host USB port power control is recovery infrastructure, not another flash or
UART path; follow [USB power reseat](#usb-power-reseat).
`flash-app` does not compile; `cargo xtask build-fw` first. Flag catalog:
[sticky-rs xtask.md](.agents/skills/sticky-rs/references/xtask.md).
`cargo xtask --help` is the flag source of truth.

A device may be attached for unrelated reasons; ignore it. There is no Cargo
`runner`, so `cargo run` cannot flash. Never commit a MAC address, serial
number, USB serial string, NVS blob, flash image, or a `monitor --output`
capture. Host-check examples use the static names `idle-embassy.log` and
`idle-simple.log` (local only). `developer-data/` is gitignored on
purpose. Put per-unit dumps, learn-uart YAML, and any other
private or personalized files there (`developer-data/backups/` for
sealed snapshots, `developer-data/uart-inspection-records/` for learn-uart,
`developer-data/confirm-records/` for confirm reports,
`developer-data/remote-debug/` for remember-me allowlist and snapshot
planes). Do not use a leftover repo-root `backups/`.

### CH343 UART: do not break ACM

Default `monitor` and remote-debug UART listen claim the CH343 over
USB CDC. Do not open `/dev/ttyACM*` for app UART (`--acm-tty` pulses
EN / `POWERON`).

### USB power reseat

A host-controlled USB power cycle electrically reseats the Sticky's USB-C /
CH343 host connection by removing VBUS. It is not an MCU software reset, and
the ESP32 may remain powered by the battery. Never do this during a flash,
backup, restore, or other write. Stop `monitor`, remote-debug auto-PIN, and
any other UART owner first.

The documented setup is currently Linux
[`uhubctl`](https://github.com/mvp/uhubctl). Other platforms may add an
equivalent subsection after its port-power behavior and recovery procedure
have been verified. Requirements are strict: the hub must implement real
per-port power switching **and cut VBUS**, the exact Sticky port must not be
ganged with another device, and the operator needs permission to control the
hub (root or appropriate udev rules on Linux). Do not use the default hub or
all ports, and do not force an unsupported hub with `-f`. Account for USB 3
dual hubs; `uhubctl` handles their USB 2 / USB 3 pair unless `-e` disables it.

Before relying on a new host/hub arrangement, correlate the Sticky CH343
`1a86:55d3` with an exact `uhubctl` location and port. Validate it once with
explicit `-a off` and `-a on`: record wall-clock timestamps before and after
each command and observation, confirm that the selected port reports `off`
and the CH343 leaves USB enumeration, then restore `on` immediately and
confirm it reconnects. Do not investigate while power is still off. A fast
atomic cycle can finish before an agent's next observation, so a post-cycle
connected device alone does not prove that power was interrupted; timestamp
the test and use the hub's port state rather than only a tty pathname.

After that setup has been validated, routine recovery uses one atomic command
with the previously resolved, explicit values:

```shell
uhubctl -l '<hub-location>' -p '<port>' -a cycle -d 2
```

Confirm that the CH343 re-enumerates before resuming `cargo xtask`. Never put
the host-specific hub location, port, USB serial, or topology in tracked
documentation.

## Bluetooth testing options

When testing Bluetooth pairing on default `embassy-debug-fw` (walk
to `scene=pair` so it advertises), always offer the human the
option to test with their own personal devices (for example a
smartphone). If the host has an available, unblocked
Bluetooth controller, agents may also offer an automated host
self-diagnostic when the human **explicitly asked** for that sit
in that message.

On Linux (BlueZ): listen with `cargo xtask monitor` (not
`--acm-tty`), scan for advertise name `sticky-rs`, **Connect**
(do not call BlueZ `Device1.Pair()` / `bluetoothctl pair` — that
races the image’s SMP Security Request and cancels), wait for a
**new** UART `pair pin=`, submit those six digits through a
KeyboardOnly agent `RequestPasskey` without blocking the D-Bus
loop, then look for `pair ok` and ask the human to confirm the
same PIN and `Paired` on the pair card. Never a MAC. Stop LE
discovery before Connect. There is no portable native Rust crate
that can enter that passkey (`btleplug` is GATT-only). Linux
`cargo xtask remote-debug` wraps BlueZ via `bluer` (Connect, not
`bluetoothctl`). Step-by-step:
[firmware/embassy-debug/AGENTS.md](firmware/embassy-debug/AGENTS.md#bluetooth-pairing-verification-workflow).
Do not run a host BLE central against the unit unless that live
ask is present.

## Remote-debug testing options

When testing `--features remote-debug` (encrypted GATT after the
same DisplayOnly pair), a phone pair is optional. When the human
already asked for a host desk sit, do not pause to ask them to
pair from a phone. The host desk session is a separate live ask
(`cargo xtask remote-debug` or `remote-debug --mcp`).
`connect` starts a detached ConnectRPC owner that holds GATT
and returns `pairing`; poll `status` until `connected` or
`pair failed`. Later leaves are RPC. `serve` is an optional
foreground log. Do not also run `monitor` while auto-PIN
scrapes `pair pin=` (that scrape takes the UART lock, then
releases it).

Advertise on **splash** from every boot of this image (cold
POWERON and `CoreSw`), not only after a software reset. Stay on
Ferris; a desk host can Connect without walking to `scene=pair`.
UART prints `pair pin=` when SMP starts and reprints every 5 s
on splash or the pair card until `pair ok`. After `pair ok`, this
image **holds** the bonded GATT when walking off splash / the
pair card. After a drop it advertises again immediately. Default
image (no `remote-debug`) still advertises only on the pair card
and drops the link on leave. Firmware RAM-bonds this
connection; a drop forgets that LTK so the next Connect is
a new DisplayOnly PIN. Do not write factory NVS.
`--remember` keep the BlueZ bond for
allowlisted factory / CH343 USB serials in gitignored
`developer-data/remote-debug/` (never a MAC, never the PIN).
`reboot` software-resets the **embedded MCU** (not the host);
the GATT session dies and leftover BlueZ LTK must not be reused.
UART auto-PIN re-pairs on the new splash advertise.

Injects are framebuffer pixels and product keys, not UART `p0=` /
raw GT911. Snapshot is the last composed DRAW planes (one frozen
slot; host TX notify must stay FIFO or `get-snapshot` fails
`frame: Version`). Never a MAC. Step-by-step:
[firmware/embassy-debug/AGENTS.md](firmware/embassy-debug/AGENTS.md#remote-debug-verification-workflow).
Do not run the BLE central unless that live ask is present.

## Wi-Fi SoftAP testing options

When testing the default embassy-debug Wi-Fi cards (walk to
`scene=wifi_survey` or `scene=wifi_ap`, then tap START on the
glass), always offer the human the option to join from their own
phone or PC. Survey and SoftAP are mutually exclusive: starting
one stops the other. The radio stays active after leaving the
card. Deep sleep and latch power-off stop it. Use `View::from_hold`
and `map_touch_framebuffer` on `to_framebuffer` for START and STOP.
Both landscape holds apply only the OTP `set_gray` 180° to the
canvas. Portrait flips Y. Check that the visible button hits and
the opposite side misses.

If the host has a spare STA adapter **and** the human
**explicitly asked** for that sit in that message, agents may
also offer a host self-diagnostic: listen with
`cargo xtask monitor` (not `--acm-tty`), watch UART `wifi_ap` /
`wifi_http`, `nmcli` scan/join `sticky-rs-AP` / `sticky26`,
`curl http://192.168.4.1/`, then disconnect. Never a neighbor
SSID, BSSID, or station MAC on UART. The JSON body is
device/scene/wifi counts — no gauge field. WPA3 is not
advertised. Step-by-step:
[firmware/embassy-debug/AGENTS.md](firmware/embassy-debug/AGENTS.md#wi-fi-survey-and-softap-verification-workflow).
Do not run a host STA against the unit unless that live ask is
present. There is no `cargo xtask` SoftAP helper.

## Keep skills updated

Project-local skills must stay aligned with the tree. When you change a
topic below, update the matching skill in the **same change**. State source
conflicts in the hardware skill instead of flattening them.

| When you change | Also update |
| --- | --- |
| Pin, rail, display, touch, sensor, enclosure, measurement backlog, or datasheet catalog | [seeed-sticky-hardware](.agents/skills/seeed-sticky-hardware/SKILL.md) (and a [sources.md](.agents/skills/seeed-sticky-hardware/references/sources.md) conflict row if sources disagree). `docs/DATASHEETS.md` is a symlink of `resources/datasheets.md` |
| `cargo xtask` CLI, `sticky-host` API, UART lock, `flash-app` / backup / restore contract, firmware packages, crate layout | [sticky-rs](.agents/skills/sticky-rs/SKILL.md) (especially [xtask.md](.agents/skills/sticky-rs/references/xtask.md) and [layout.md](.agents/skills/sticky-rs/references/layout.md)) **and** the root [README.md](README.md) xtask list |
| Hardware safety or “never erase” | [safety.md](.agents/skills/seeed-sticky-hardware/references/safety.md) (`docs/SAFETY.md` is a symlink) **and** this file if it restates a row |
| Live-ask set | this file **and** the sticky-rs skill |
| Agent rules that belong to one directory | that directory’s `AGENTS.md` (nearest file wins on conflict) |
| Documentation and how-to guidance | this file |
| Firmware examples as tutorial code | [firmware/AGENTS.md](firmware/AGENTS.md#firmware-examples-as-tutorial-code) (and each package `AGENTS.md`) **and** this file if it restates the bar |
| stdio MCP (`cargo xtask remote-debug --mcp`), rmcp wiring, or `--features remote-debug` firmware that those tools talk to | [mcp-interactions.md](.agents/skills/sticky-rs/references/mcp-interactions.md) for the interface and verification procedure. Keep [xtask.md](.agents/skills/sticky-rs/references/xtask.md) as the CLI catalog |

Do not treat `cargo xtask --help` as a substitute for the sticky-rs catalog
and the README list.

## Storage rules

- The default Embassy image includes storage with pair and Wi-Fi. Read
  [docs/storage.md](docs/storage.md) for layout, flush, staging and recovery.
- Storage provisioning and test faults require explicit confirmation. Mount
  never formats. Only `storage-test` admits fault and timed-sleep controls.
- Core 1 owns shared SPI and filesystems; Core 0 submits bounded requests.
  Quiesce before normal reboot, sleep or latch release, preserving the session
  when refused. Do not substitute global status for a correlated job receipt.
- SD rail sequence evidence is distinct from measured voltage and card FTL
  guarantees. Keep raw trial records and identities in `developer-data/`.

## Documentation

- Write skills, references, how-tos, and source comments as current contracts.
  State the behavior, why a constraint matters, what to do, and how to verify
  it. Keep useful findings as standalone facts or troubleshooting steps.
- Use Git history for development chronology, dependency changes, and prior
  verification runs. Keep raw hardware trials and private records under
  gitignored `developer-data/`. In tracked docs, summarize the conditions,
  observed result, and remaining measurement gap when they affect a decision.
  Include dates or revisions when they identify a source or evidence record.
- Link to `Cargo.toml` for dependency requirements and the workspace MSRV,
  `Cargo.lock` for resolved versions and revisions, and build configuration or
  the CI workflow for toolchain and tool pins. Record the purpose and review
  criteria of a constraint in prose. Leave release or version notes in the
  root README to its human maintainers.

## Working rules

- Follow [docs/API-RULES.md](docs/API-RULES.md) for any new crate: typestate
  for hazardous state, `C-FREE` destructors, no internal bus locking, datasheet
  citations in rustdoc.
- Each published crate's `README.md` is the crates.io landing page. Relative
  markdown links there only resolve to files **inside that crate's package**.
  Do not link `../../docs/...`, a sibling crate, or a skill with a
  repo-relative path from a crate README; use an absolute URL into this
  repository (`https://github.com/canardleteer/sticky-rs/blob/main/...`) or
  name the item in backticks. Relative links remain fine in repo-root docs,
  this file, and `.agents/skills/`.
- **Do not invent registers or opcodes.** If the datasheet has not been read,
  expose a documented raw primitive and record the gap in the hardware skill
  catalog ([docs/DATASHEETS.md](docs/DATASHEETS.md), a symlink of
[datasheets.md](.agents/skills/seeed-sticky-hardware/resources/datasheets.md)).
  Cached PDFs and extracted markdown are gitignored under that skill’s
  `resources/datasheets/`. Ask the user to populate the cache
  (`scripts/fetch_datasheets.py` from the skill directory); do not download
  vendor files unless they asked.
- Prefer a named `enum` or `const` over a magic number. Prefer the vendor
  datasheet’s name when the sheet has one. If it never names the encoding,
  use the on-unit / crate name or a raw primitive. Cite extract **heading
  titles** (see [docs/API-RULES.md](docs/API-RULES.md)), not page numbers.
  Capture safe datasheet rows even if unused; leave hazardous encodings
  commented (`UNCONFIRMED_*` / danger blocks).
- Adopt a crates.io driver only with a recorded verdict in
  [docs/CRATES.md](docs/CRATES.md). Never `bq27xxx` (wrong gauge family);
  never a generic SSD1677 four-gray LUT.
- Host CLI and UART-lock implementation rules live in
  [sticky-rs layout.md](.agents/skills/sticky-rs/references/layout.md).
- Verify with `cargo test --locked`,
  `cargo clippy --locked --all-targets -- -D warnings`, and
  `cargo fmt --check` (the default host trio). `cargo xtask ci` is the
  full gate: that trio, host `--all-features` and
  `ssd1677-gray4 --no-default-features`, firmware `cargo +esp` clippy,
  `rumdl check`, `buf lint` (cwd `protos/`), `cargo machete`, and
  `cargo audit`. Do not advertise
  `cargo test --workspace` (that pulls Xtensa firmware members).
  rust-analyzer excludes those packages via
  [rust-analyzer.toml](rust-analyzer.toml). Owned Markdown is checked
  with `rumdl check` (config [`.rumdl.toml`](.rumdl.toml)). Do not run
  rumdl on vendor PDF extracts under the hardware skill
  `resources/datasheets/md/`.
- One workspace lockfile is committed. Pass `--locked` and keep the claimed
  MSRV. After changing `host/sticky-host/Cargo.toml`, `xtask/Cargo.toml`,
  `firmware/*/Cargo.toml`, or workspace members, refresh it with
  `cargo generate-lockfile`.
- Use [Conventional Commits](https://www.conventionalcommits.org/).
  Tracked git text (commits, rustdoc, README, skills, this file,
  branch names) describes the why. Do not name private review
  scratch, review-phase labels, or finding codes. Gitignored notes
  under `developer-data/` may.
- Keep `cargo clippy --locked --all-targets -- -D warnings` green on
  the CI toolchain. Fix warnings in the code when adopting a newer Clippy.
- Measurement-backlog items in the hardware skill stay open until someone
  measures them. Firmware evidence proves intent and sequencing, never
  electrical fact.
- Operator how-to (firmware README test recipes, getting-started command
  blocks) is for a person at the desk. Numbered steps with human titles;
  what to type, then what they should see, then what to do with their
  hands; pass and fail as observations. Keep live-ask, envelope, and
  backlog ids in this file and the skills. A backlog item may close a
  how-to as a note, not as the voice of the steps. Do not write those
  pages as agent notes.
- After changing xtask, stdio MCP (`cargo xtask remote-debug --mcp`),
  or the `--features remote-debug` image those tools talk to,
  self-test the MCP tools in a **freshly launched subagent**
  (stdio attaches at process launch). Keep
  [mcp-interactions.md](.agents/skills/sticky-rs/references/mcp-interactions.md)
  current. Same live-ask and never-a-MAC rules as
  [Remote-debug testing options](#remote-debug-testing-options).
- Firmware under `firmware/` (`simple-debug-fw` and
  `embassy-debug-fw`) must serve as educational reference code.
  Every function, method, struct, enum, and constant (public or
  private) must have comprehensive rustdoc (nets/buses, expectations,
  error handling) and abundant in-line comments (register sequencing,
  GPIO electrical configuration, bus arbitration, Embassy scheduling,
  stack buffers, reset/wake). Ground descriptions in *The Embedded
  Rust Book*, *The Rust on ESP Book*, and *The Embassy Book*. The
  always-on copy is
  [firmware/AGENTS.md](firmware/AGENTS.md#firmware-examples-as-tutorial-code).

## Agent Documentation Standards

Project-local skills exist under `.agents/skills/` and should remain
discoverable by agents working in this repository. Maintain those skills
according to the [Agent Skills
specification](https://agentskills.io/specification),
and maintain this file according to the
[AGENTS.md standard](https://agents.md/). Some directories have their
own topical `AGENTS.md`; maintain those the same way. Keep both
portable across compatible agent clients, without assumptions about
user-specific paths or session state.

Two skills:

- [seeed-sticky-hardware](.agents/skills/seeed-sticky-hardware/SKILL.md) —
  board contract (pins, rails, datasheets, observed silicon, source
  precedence). The skill user weighs conflicts. Seeed's Git examples and
  archived ESP-IDF demos describe wiring intent and sequencing. Electrical
  behavior requires measurements.
  [Source catalog](.agents/skills/seeed-sticky-hardware/references/catalog.md)
- [sticky-rs](.agents/skills/sticky-rs/SKILL.md) — this repository’s host
  tools (`cargo xtask` / `sticky-host`), crate layout, and Rust firmware
  path.

Vendor datasheets are official for registers of chips confirmed on this
model; observed hardware still outranks a datasheet default. See
[Authority](.agents/skills/seeed-sticky-hardware/SKILL.md#authority).
