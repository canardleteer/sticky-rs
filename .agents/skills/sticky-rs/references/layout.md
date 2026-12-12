# Repository layout and host conventions

## Paths

| Path | Contents |
| --- | --- |
| `crates/*` | Default-members. Host-testable format crates and (when present) `no_std` `embedded-hal` 1.0 drivers |
| `crates/embedded-storage-volume/` | Reusable no_std partition views, littlefs/FAT adapters, commit policy, completion receipts and bounded package validation. Optional SD SPI adapter; caller owns devices and scheduling |
| `host/` | Default-members. Host libraries and future host CLIs (not `xtask`) |
| `host/sticky-host/` | Host library (`publish = true`, not crates.io yet). Detect, factory backup / confirm / restore, `build-fw`, `flash-app`, learn-uart, monitor, remote-debug UART PIN / allowlist / page-space PNG and correlated storage controls. Wraps the generic broker with xtask `remote-debug serve` argv and the Sticky flock dir. Callers pass `Layout`; live methods take the UART lock |
| `host/remote-debug-host/` | Generic BLE central (`publish = false`; git dep). No clap, no UART, no Sticky pins. Linux uses `bluer` (Connect, not Pair) |
| `host/remote-debug-broker/` | ConnectRPC owner (`publish = false`; git dep). Holds 0..N GATT `Session`s keyed by advertise name. Loopback HTTP + `remote-debug.connect` endpoint file. `serve_with` + `SpawnSpec` (exe + argv). No clap, no UART, no Seeed crate |
| `protos/` | Shared IDL (`sticky.remote.shared.v1`, GATT `Envelope`, ConnectRPC control). `buf lint` STANDARD+COMMENTS. Generated trees are committed; `REGEN_PROTO=1` rewrites |
| `xtask/` | Clap front-end at the repo root (`cargo xtask`). Maps flags to `sticky-host`; `repo_root()` is the parent of this package. `remote-debug --mcp` is an rmcp subtree, not the full CLI |
| `developer-data/` | Gitignored private / personalized files. Sealed dumps under `developer-data/backups/` (`original/<serial>/`, `captures/<unit-id>/<slug>/`). Learn-uart YAML under `uart-inspection-records/<serial>/`. Confirm reports under `confirm-records/<serial>/`. Remote-debug allowlist and snapshot planes under `remote-debug/`. Private scratch notes stay here too. Not in git. Leftover repo-root `backups/` is also ignored; do not use it |
| `firmware/*` | Workspace members, not default-members. ELFs in workspace `target/`. [Firmware examples as tutorial code](../../../../firmware/AGENTS.md#firmware-examples-as-tutorial-code) |
| `docs/` | [SAFETY.md](../../../../docs/SAFETY.md) (symlink into the hardware skill), [getting-started.md](../../../../docs/getting-started.md), [firmware-snapshot-management.md](../../../../docs/firmware-snapshot-management.md), [API-RULES.md](../../../../docs/API-RULES.md), [CRATES.md](../../../../docs/CRATES.md), [ssd1677.md](../../../../docs/ssd1677.md), [DATASHEETS.md](../../../../docs/DATASHEETS.md) (symlink into the hardware skill) |
| `rust-analyzer.toml` | Excludes `simple-debug-fw` and `embassy-debug-fw` from host check |
| `.agents/skills/seeed-sticky-hardware/` | Board contract |
| `.agents/skills/sticky-rs/` | This skill |

Chip drivers (`bq25616`, `bq27220`, `ssd1677-gray4`) are MCU-agnostic and
carry no `esp-hal` dependency. `panel-view` is the board-agnostic
logical-canvas trait (draw + touch + landmarks + hold) plus snapshot /
tagged-touch companions (`ExpectedFrame`, `TouchSource`; not methods on
`PanelView`). Do not put `HitRect` or the four point types on
`PanelView` this pass. `remote-debug-wire` is the protobuf codec
(`sticky.remote.v1.Envelope`, u32 LE length, one frozen snapshot
slot) plus documented GATT UUIDs, ATT reassembly, and
`ControlLayout`; it does not own planes.
`remote-debug-peripheral` is device-side dispatch (optional
`gatt`). `remote-debug-host` is the generic Linux central.
`remote-debug-broker` is the ConnectRPC owner process.
Git consumer: [remote-debug-consumer.md](remote-debug-consumer.md). Board specifics —
pins, latch, rails, transforms, and typed spaces
(`DigitizerSample`, `FramebufferPoint`, `GlassPoint`,
`PagePoint`, `HitRect`) — belong in `seeed-reterminal-sticky`
(`View` implements `PanelView`). Keep that split.

## Working rules (this repository)

- Follow [docs/API-RULES.md](../../../../docs/API-RULES.md): typestate for
  hazardous state, `C-FREE` destructors, no internal bus locking, datasheet
  citations in rustdoc.
- Each published crate's `README.md` is the crates.io landing page. Relative
  markdown links there only resolve to files **inside that crate's package**.
  Do not link `../../docs/...`, a sibling crate, or a skill with a
  repo-relative path from a crate README; use an absolute URL into this
  repository
  (`https://github.com/canardleteer/sticky-rs/blob/main/...`)
  or name the item in backticks. Relative links remain fine in repo-root
  docs, `AGENTS.md`,
  and `.agents/skills/`.
- Prefer a named `enum` or `const` over a magic number in code. Prefer the
  vendor datasheet’s name for that number when the sheet has one (for example
  `SlaveAddress::Pair28_29` rather than `0x14` at the call site). If the
  sheet never names the encoding, do not invent a datasheet-looking alias;
  use the documented on-unit / crate name or a raw primitive.
- Adopt a crates.io driver only with a recorded verdict in
  [docs/CRATES.md](../../../../docs/CRATES.md). Never `bq27xxx` (wrong
  gauge family); never a generic SSD1677 four-gray LUT.
- Host CLIs (`xtask` and any future CLI) use [`clap`](https://docs.rs/clap)
  **derive** (`Parser`, `Subcommand`, `Args`). Do not put clap types in
  `sticky-host`. Do not use clap builder, `pico-args`, or hand-rolled
  `std::env::args` dispatch except the `main` peek that routes
  `remote-debug` (including `--mcp`) to that subtree so flash-app /
  restore never become MCP tools. Keep `--help` tidy: one-line `about`,
  paragraph `long_about` (blank lines; clap wraps each), no Cargo.toml
  essay, `hide_env_values` on `ESPFLASH_PORT`. Device I/O lives in
  `sticky-host` via the [`espflash`](https://crates.io/crates/espflash)
  **library** (`default-features = false`, `serialport`);
  [`cargo-espflash`](https://crates.io/crates/cargo-espflash) is a
  binary-only Cargo plugin wrapping that crate. Do not enable
  espflash's `cli` feature. `sticky-host`, `remote-debug-host`,
  `remote-debug-broker`, and xtask inherit workspace MSRV 1.100. Live
  `sticky-host` methods take [`uart_lock::try_acquire`](xtask.md#uart-session-lock-shared)
  internally. New UART-touching in-repo tools reuse that same lock; do not
  invent another. UART-touching subprocesses go through
  `UartSession::status` / `output` so the flock covers the child.
- Verify with `cargo test --locked`,
  `cargo clippy --locked --all-targets -- -D warnings`, and
  `cargo fmt --check` (the default host trio). `cargo xtask ci` is the
  full gate: that trio, host `--all-features` and
  `ssd1677-gray4 --no-default-features`, firmware `cargo +esp` clippy,
  `rumdl check`, `buf lint` (cwd `protos/`), `cargo machete`, and
  `cargo audit`. Add `--release-firmware` to build the release payloads
  and check them against factory `app0`. Host checks use system
  libclang for bindgen. Firmware uses espup's Xtensa Clang settings.
  Do not advertise
  `cargo test --workspace` (that pulls Xtensa firmware members).
  rust-analyzer excludes those packages via
  [rust-analyzer.toml](../../../../rust-analyzer.toml). Owned Markdown
  is checked with `rumdl check` (config
  [`.rumdl.toml`](../../../../.rumdl.toml)). Do not run rumdl on vendor
  PDF extracts under the hardware skill `resources/datasheets/md/`.
  A rustc newer than MSRV can fail that clippy on default-members
  (`too_many_arguments`, `assertions_on_constants`). Keep the trio
  green; do not pin an older clippy. Workspace MSRV is 1.100.
- One workspace lockfile is committed. Pass `--locked` and keep the claimed
  MSRV. After changing `host/sticky-host/Cargo.toml`, `xtask/Cargo.toml`,
  `firmware/*/Cargo.toml`, or workspace members, refresh it with
  `cargo generate-lockfile`.
- Use [Conventional Commits](https://www.conventionalcommits.org/).
  Tracked git text (commits, rustdoc, README, skills, `AGENTS.md`,
  branch names) describes the why. Do not name private review
  scratch, review-phase labels, or finding codes. Gitignored notes
  under `developer-data/` may.
- Silicon discovery and device I/O use `cargo xtask`. Do not add a parallel
  `esptool` / `espflash` CLI recipe when xtask already answers. Host-only
  `cargo xtask build-fw` wraps `cargo +esp` and `espflash save-image` (no
  port) for a `flash-app` payload.
- When the `cargo xtask` CLI changes (new or removed subcommand, renamed
  flag, host-vs-live split, or safety contract), update
  [xtask.md](xtask.md) **and** the xtask command list in
  [README.md](../../../../README.md) in the same change. Touch `AGENTS.md`
  only if the live-ask or safety set changed. `cargo xtask --help` is not a
  substitute for those two lists.

`embedded-storage-volume` is a default-member no_std crate. It owns no board
GPIOs, locks or global buffers. Firmware storage owns SPI on Core 1 and uses
bounded request/reply channels to Core 0. Both `build-fw` and firmware CI set
the linker script once even in nested worktrees, and discover Clang resource
headers without tracked machine paths. See [storage](../../../../docs/storage.md).
