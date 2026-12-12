# stdio MCP (`cargo xtask remote-debug --mcp`)

How-to and sit notes for the **remote-debug subtree only**.
CLI flags stay in [xtask.md](xtask.md). Pair / inject / snapshot
contract: [firmware/embassy-debug/AGENTS.md](../../../../firmware/embassy-debug/AGENTS.md#remote-debug-verification-workflow).
A phone pair is optional for the human; do not ask them to
pair when they already asked for a host desk sit.

Git-owned text names the argv (`cargo xtask remote-debug --mcp`)
and **stdio MCP**. Do not name a desktop client or a local config
path in this file.

## Attach

`--mcp` is rmcp 3.13 on this subtree (`xtask/src/remote_debug_mcp.rs`).
clap still parses argv (`--mcp` is a clap flag). It is **not** the
full xtask CLI: `flash-app`, restore, backup, and `serve` are
never tools. Parent names `xtask` / `remote-debug` are not tools.

The server is a **client** of the ConnectRPC owner. GATT, the
notify assembler, and `last_nonce` live in that owner
(`connect` auto-starts a detached `serve`), not in the stdio
process. A new stdio session with no owner reports
`no broker; run connect or serve` plus the endpoint path
(`$XDG_RUNTIME_DIR/sticky-rs/remote-debug.connect`).

stdio attaches at **process launch**. After you change xtask,
rmcp wiring, instructions / prompts / resources, or the
`--features remote-debug` image, start a **new** agent process
before the next sit. An already-running session keeps the old
binary and the old tool table.

Do not also run `monitor` during auto-PIN. Default `connect` takes
the UART lock only while scraping a new `pair pin=`. `--pin` skips
UART.

Never a MAC. `--remember` allowlists factory / CH343 USB serial
only, under gitignored `developer-data/remote-debug/`. Snapshot
planes land in `developer-data/remote-debug/snapshots/` (nonce in
the filename; no serial).

## Pickup (next sit)

Stay on splash for pair (Ferris never shows the PIN). Do not ask
the operator to pair from a phone. Tools are `connect`, `status`,
`list-targets`, `inject-touch`, `inject-button`, `get-snapshot`,
`snapshot-ack`, `snapshot-clear`, `reboot`, `disconnect`, `logs`, `storage` (not
`remote-debug_*`). Do not run `monitor` during auto-PIN. No
`--remember` unless the human asked. New MCP tools need a new
agent. A host notify / owner change is enough with
`cargo build -p xtask`, then `disconnect` / `connect` (the
detached owner is on-disk `target/debug/xtask`).

1. Stay on splash. `status` — `no broker` until `connect`.
2. `connect` → `pairing`. Poll `status` until `connected`
   (or `pair failed`). CLI `connect --wait` polls in that
   process; MCP `connect` has no `--wait`. After a fresh flash,
   retry `connect` if the first sit is
   `le-connection-abort-by-local` or CDC busy.
3. `inject-button` `page-down` / `page-up` (short press; CLI
   `--release` for the up edge; MCP `down` is a JSON bool)
   or `inject-touch`. `--page` is page pixels for the
   last compose hold (hit-test inverse, not raw
   `page_to_framebuffer`). `--phase` `down` / `move` / `up`
   (unset = tap). Wait ~2–3 s for compose. Do not tap START
   on the Wi-Fi cards unless asked.
4. `get-snapshot` — LAST DRAW plus `scene` / `hold` /
   `pageWidth` / `pageHeight` / `target_step` / expect page.
   hold `0`/`1` → 480×800; `2`/`3` → 800×480. Embassy-debug
   identity: splash Ferris, shapes Koch, legend, tones four
   bars, `last_log` `embassy-debug`. Open the JSON `png` field
   (page-space under
   `developer-data/remote-debug/snapshots/`). Sibling `.bw` /
   `.red` are packed SSD1677 planes (`.red` is the second
   gray4 plane, not pigment) and are omitted from JSON.
   CLI prints `png=` on the same line (`scene=7(targets)`).
   `status` repeats last-known `scene` / `hold` / expect from
   the last snapshot (stale after inject). `logs` drains the
   Target / Scene ring (oldest first). `status` `last_log`
   is the newest Target / Scene UART copy. A leftover arm is
   `SnapshotBusy`; `snapshot-clear` then retry. Ack when
   done. Read `sticky-rs://remote-debug/pickup`.
5. Targets walk (no `monitor`): seven Page Downs to
   `scene=targets` (persist `7`). Tap `--page` at snapshot
   `expect` (same origin as the page PNG). Dot: one
   tap. Slide: `--phase down` at one **page-end** inset
   (`TARGET_SLIDE_END_INSET` 80), `move` at mid and the
   other inset (`page_len − 80`), then `up`. Painted `r=`
   is the mark, not the span. After id 6 the snapshot
   `target_step` is 0. `last_log` is the newest line: `target
   loop` is emitted, then `target show id=0` overwrites it on
   the same refresh. `logs` still has both lines in the ring.
6. `list-targets` shows advertise names the owner holds.
   `disconnect` when the sit is over (empty map also shuts
   the owner down).

Never a MAC.

## Tools

Live `tools/list` names are the clap leaves (`connect`, `status`,
`inject-touch`, …). They are **not** `remote-debug_*`, and they
are not parent `xtask` / `remote-debug` / `serve`. Leaves match
the CLI:

| Tool | Role |
| --- | --- |
| `connect` | Starts a detached owner if needed; returns `pairing`. BlueZ **Connect** (not `Pair()`). UART auto-PIN unless `pin`. `--name` is advertise `target`. CLI `--wait` polls; MCP has no `--wait` |
| `status` | `pairing` / `connected` / `disconnected` / `pair failed`. Last snapshot `scene` / `hold` / expect is a host cache (stale after inject) |
| `logs` | Drain the Target / Scene ring (oldest first). Optional `limit` (default 16). Never a PIN or MAC |
| `list-targets` | Advertise names the owner currently tracks (never a MAC) |
| `inject-touch` | Framebuffer tap, or `--page` page pixels; `--phase` for slides. Not UART `p0=` |
| `inject-button` | `ok` / `page-up` / `page-down` short-press. CLI `--release` is the up edge; MCP `down` is a JSON bool. Wait for compose |
| `get-snapshot` | Arm LAST DRAW. JSON `png` is the page image to open. Host-only `pageWidth` / `pageHeight` follow `hold` (`0`/`1` 480×800, `2`/`3` 800×480). `.bw` / `.red` are SSD1677 planes (`.red` = gray4 plane 1, not pigment) and are omitted from JSON. scene / hold / expect |
| `snapshot-ack` | Release the armed nonce |
| `snapshot-clear` | Operator abort (no nonce); use after a failed get |
| `reboot` | Software-reset the **embedded MCU**, then re-pair unless `no_reconnect` |
| `disconnect` | Drop one GATT session; empty map also shuts the owner down. Unknown units lose the BlueZ bond |
| `storage` | Typed status/provision/verify/stress/power-cycle/quiesce/stage/fault/sleep operations. Confirm destructive jobs; wait for their correlated receipt |

stdio also advertises initialize **instructions**, prompts
`desk-sit` / `targets-walk` / `after-failed-snapshot`, and
resources `sticky-rs://remote-debug/pickup` /
`tools` / `snapshot`. A new agent process is required after
those rmcp serve options change.

Structured output is the generated ConnectRPC `*Response` JSON.
`get-snapshot` also adds host-only `png` (absolute page-image
path) and `pageWidth` / `pageHeight` after the write.
`message` must not include a MAC.

## Storage tool

The interface has twelve tools, including typed `storage`. Its `action` is a
structured operation: status, provision, verify, stress, power-cycle, quiesce,
stage, fault or sleep. Destructive operations require `yes=true`; test controls
also require `storage-test`. Input bounds match clap. Completion refers to the
submitted job ID, retained for four jobs; reboot/eviction/timeout fails instead
of reporting an older ready package or another operation's success. CLI and
MCP use the same host staging and receipt-polling logic. Chunk size is at most
512 bytes, metadata at most 1024 bytes, and app0 at most 6 MiB. Publisher
authentication and update activation remain future work.

A normal `reboot` waits for storage; refusal keeps the GATT session. `force`
explicitly bypasses that barrier. `quiesce` parks SD; `power-cycle` resumes it.
See [storage guide](../../../../docs/storage.md) for desk recipes and measured
acceptance outcomes.

## Self-test

On Linux, `cargo test --locked -p xtask --test remote_debug_stdio` launches
an xtask stdio server with an isolated runtime directory. The test discovers
its tools and checks the missing-broker error, then reads typed status and
targets from a loopback ConnectRPC owner with a fake transport. `cargo xtask ci`
runs this test with the host suite.

After rmcp wiring or new tool names, self-test in a
**freshly launched subagent** (stdio attaches at process
launch). After a host notify / broker change, rebuild
`target/debug/xtask` and `disconnect` / `connect` so the
detached broker is the new binary; the stdio client can stay.
Same live-ask rules as the root
[AGENTS.md](../../../../AGENTS.md):

1. Stay on splash (remote-debug advertises from boot). Do not
   ask the operator to pair from a phone. `scene=pair` is
   optional.
2. `connect` without `--remember` unless the human asked. Do not
   run `monitor` in parallel. Expect `pairing`. CLI may use
   `--wait`; MCP still polls `status`.
3. Poll `status` until `connected` (or `pair failed`). Optional
   `logs` for the Target / Scene ring.
4. `inject-touch` / `inject-button` on known ink. `--page` and
   `--phase` for the targets walk. Wait ~2–3 s for compose.
5. `get-snapshot`, then ack; a second get while armed is
   `SnapshotBusy`. After `frame: Version` or a failed get,
   `snapshot-clear` then retry (host notify must be FIFO).
   Optional: walk `scene=targets` (seven Page Downs) and score
   all seven marks from snapshot `expect`; wrap is
   `target_step=0` (`last_log` may be `target show id=0`).
6. Optional `reboot` (MCU reset; leftover BlueZ LTK is stale;
   UART reprints `pair pin=`).
7. `disconnect`.

Record new facts under [Discoveries](#discoveries) and awkward
edges under [Difficult / crude](#difficult--crude).

## Discoveries

- Dependency refresh (2026-12-11), fresh subagent with rmcp 3.13.0 and
  ConnectRPC 0.10.0. An isolated runtime directory verified all twelve
  tool schemas, three prompts, three resources, and the missing-owner
  response. A loopback protobuf fixture handled eight broker calls for
  status, target discovery, ordered logs, and storage. The test covered
  successful and rejected correlated receipts, input bounds, and
  `externalPower=false`. The stdio server exited cleanly at EOF.
- Storage after dependency refresh (2026-11-01), fresh subagent:
  116 host-only checks and 41 loopback mock ConnectRPC calls passed
  with rmcp 3.8. All twelve schemas, nine storage operations, three
  prompts/resources, bounds, confirmations, correlated receipt success
  and failure, synthetic staging, and reboot defaults passed. The
  mock covered externalPower true/false/absent, exact staged bytes,
  chunk order and 512-byte bounds, bad/oversized images, and
  `force=false` / explicit `force=true`. Hazardous flash tools remain
  absent. Clean EOF; no UART, BLE, or device I/O. Firmware refusals
  were simulated; the real five-minute timeout was not waited.
- Dependency refresh (2026-11-01), fresh-process host-only smoke:
  rmcp 3.8 `ServerConfig` initializes with instructions and the same
  eleven leaves. Every input/output schema is an object; output allows
  additional properties. All three prompts and resources were read.
  With an isolated runtime directory, `status` and `list-targets`
  report no broker, create no endpoint, and exit cleanly. Hazardous
  flash/restore/backup operations and `serve` remain absent. No UART,
  BLE, or physical-unit verification.
- Storage MCP revalidation (2026-10-08): a fresh subagent launched the rebuilt
  stdio server with an isolated runtime directory and passed 121 checks using
  a loopback mock ConnectRPC owner. All twelve tools, three prompts/resources,
  and nine typed storage operations passed. Checks covered confirmations,
  field bounds, malformed inputs, receipt correlation and failure, reboot's
  default `force=false`, and `externalPower` true, false, and absent. EOF exited
  cleanly. This probe used ConnectRPC 0.9.1 and performed no hardware access;
  firmware refusals were simulated and the real five-minute timeout was not
  waited. Earlier probes passed 48 isolated checks and 24 live read-only checks.
- Host-only MCP attach (2026-10-07): a rebuilt binary with an
  isolated runtime directory verified initialize, discovery
  of all eleven leaves with object output schemas, all three
  prompts, and all three resources. Snapshot tool description,
  initialize instructions, and pickup / tools cards advertise
  `pageWidth` / `pageHeight` and portrait / landscape sizes.
  `status` returned the expected `no broker`; the process
  exited cleanly. No UART, BLE, or physical-unit test.
- Desk leaves sit (2026-09-12): after `flash-app` of `--features
  remote-debug` (new log ring), CLI `connect --wait` printed
  `connected` on the first sit (no `--remember`). Snapshot
  Ferris `scene=0(splash) hold=0`; `status` repeated that
  cache. Default `inject-button` `page-down` (no `--release`)
  then snapshot `scene=1(shapes)`. Two more shorts reached
  `scene=3(tones)`. `logs n=3` oldest-first
  (`shapes` / `legend` / `tones`); `last_log` was the newest
  tones line. `list-targets` `sticky-rs`. `disconnect`
  emptied the map (`no broker`).
- Targets walk sit (2026-09-12): reconnect from shapes after the
  earlier `disconnect` (no walk back to Ferris, no `--remember`).
  `connect` → `pairing` → `connected`. Splash was already behind
  us: snapshot `scene=1 hold=0` (Koch). Six `page-down` shorts
  reached `scene=7`. Portrait expect table: dots `240,400` /
  `80,80` / `400,80` / `80,720` / `400,720`; `slide_x` insets
  `80` / `400` at `y=400`; `slide_y` insets `80` / `720` at
  `x=240`. After id 6, `target_step=0` and `last_log`
  `target show id=0`. `list-targets` `sticky-rs`. `disconnect`
  emptied the map (`no broker`). Glass left on the wrapped
  centre disk.
- rmcp attach sit (2026-09-12): CLI `connect` → `pairing` → `connected`
  after a fresh `flash-app` of `--features remote-debug`. Splash
  PNG was Ferris only (`scene=0 hold=0`, no PIN boxes). stdio
  `initialize` advertised tools / prompts / resources;
  `tools/list` was exactly the ten leaves (no `serve` /
  `xtask` / `remote-debug`). MCP `status` / `list-targets`
  saw the CLI-started owner (`targets=sticky-rs`).
  `inject-button` `page-down` then `get-snapshot` was
  shapes Koch (`scene=1`). `disconnect` emptied the map
  (`no broker`).
- `--features remote-debug` packs with default `pair` + `wifi`.
  Two extra `PLANE_BYTES` copies in `.bss` (96 KiB LAST) overflow
  ESP32-S3 `dram_seg`
  (`stack.x`: *cannot move location counter backwards*). LAST is
  a 96 KiB **octal PSRAM carve** (`map_last_planes`). DRAW/TX stay
  in DRAM. UART `remote psram last=96000` means the carve is live;
  `remote psram map failed` means snapshots stay empty. Firmware
  intent, not a new electrical measurement (8 MB octal `AP_3v3`
  is already in the hardware skill).
- stdio MCP is process-lifetime. Rebuild xtask or the image, then
  start a new agent process; do not expect an already-open session
  to pick up the new binary.
- A new agent plus an approved project server is **not** enough
  if the stdio command never handshakes. This sit: `cargo xtask
  remote-debug --mcp` left no tool namespace. Launch
  **`target/debug/xtask remote-debug --mcp`** (the leaf is now
  optional so clap can accept `--mcp` without `status`).
  `cursor-agent` / `agent` did **not** expand
  `${workspaceFolder}` in the local stdio table (`spawn … ENOENT`).
  Use an absolute `command` path to this repo’s
  `target/debug/xtask`.
- CLI broker sit (2026-09-08): `connect` printed
  `connected (ephemeral BlueZ bond)` in ~11 s; later `status` /
  `inject-touch` from new processes hit the same socket.
  `get-snapshot` failed `frame: Version` on both CLI and stdio
  MCP until the BlueZ notify queue was a FIFO. MCP `status` saw
  `connected: true` from the CLI-started broker; MCP `disconnect`
  dropped GATT (`status` then `no broker`). Tool names were
  `status` / `inject-touch`, not `remote-debug_*`.
- Host walk sit (2026-09-08, after FIFO): `status` `connected`,
  two `inject-button` `page-down` shorts, `inject-touch` 400,240.
  Immediate `get-snapshot` on the old LIFO broker was still
  `frame: Version`. `disconnect`, rebuild `target/debug/xtask`,
  `connect` (first try `connected`). First get after reconnect
  was `SnapshotBusy` (firmware still armed from the Version
  fail) until `snapshot-clear`. Then three gray4 snapshots
  wrote `snap-<hex>.bw` / `.red` (800×480): splash (Ferris),
  shapes (four bars), pair (`Paired`). A second get while
  armed is `SnapshotBusy`. Planes are pre-rotation framebuffer
  (MSB-first PNG can look 180° or page-rotated vs glass).
  LAST lags glass if you stack shorts before compose finishes.
- Targets walk sit (2026-09-08, after `flash-app` of
  `--features remote-debug`): splash snapshot was Ferris only
  (no six-digit boxes; UART still reprints `pair pin=`). Seven
  `page-down` shorts reached `scene=7`. This attach's
  `inject-touch` tools/list had no `--page` / `--phase`; desk
  CLI / broker RPC with `page: true` worked. First tap at
  landscape centre `400,240` missed: `expect=240,400` (hold 0,
  portrait). Framebuffer PNG still looks landscape. Remaining
  marks used snapshot expect (dots `80,80` / `400,80` /
  `80,720` / `400,720`; slides `--phase` along the portrait
  midlines). After id 6, snapshot `target_step=0` and
  `last_log` `target show id=0` (`target loop` was the previous
  line). CLI `get-snapshot` now prints `scene=` / `step=` /
  `expect=` / `last_log=` on the same line.
- Page PNG (2026-09-08): `.png` is rematerialized from
  `Snapshot.hold` via `page_to_framebuffer` (portrait
  480×800, landscape 800×480). `.bw` / `.red` stay the
  800×480 planes. stdio initialize carries sit
  instructions; prompts `desk-sit` / `targets-walk` /
  `after-failed-snapshot`; resources
  `sticky-rs://remote-debug/pickup` / `tools` /
  `snapshot`.
- ConnectRPC owner sit (2026-09-08): CLI of the new binary
  (`target/debug/xtask remote-debug`) revalidated the prior
  loops. `status` with no owner is `no broker`. `connect` →
  `pairing` → `connected`. A later process `status` /
  `list-targets` still saw GATT (`targets=sticky-rs`; empty
  `message` used to print `ok`). `reboot` → `pairing` →
  `connected`; splash PNG was Ferris, no PIN boxes
  (`scene=0 hold=0`, page 480×800). Second `get-snapshot`
  while armed is Connect `FailedPrecondition` (`snapshot
  busy`); `snapshot-clear` then retry. Seven `page-down`
  reached `scene=7`. Dots at snapshot `expect`. Slides that
  used painted `r=` did not advance; page-end insets 80 /
  `page_len−80` did. After id 6, `target_step=0` and
  `last_log` `target show id=0`. `disconnect` emptied the
  map and stopped the owner. stdio on the new binary lists
  `list-targets` and ConnectRPC instructions. A later
  attach kept those initialize / pickup cards but had an
  empty tool table; the same sit used CLI `run()` (same
  leaf map as MCP). `tools/list` was rejected when
  `outputSchema` was schemars `AnyValue` (`serde_json::Value`):
  `outputSchema.type` was not the literal `"object"`. Leaves
  now advertise a JSON object (`additionalProperties` true)
  so the table can bind. Rebuild `target/debug/xtask` and
  start a new agent so stdio re-reads `tools/list`.
- MCP `connect` (2026-09-09): clap-mcp runs `run` on a Tokio
  worker. `ControlClient` used `Builder::block_on` on that
  worker, panicked (`Cannot start a runtime from within a
  runtime`), and poisoned the stdio mutex so later leaves
  printed `session lock`. The client now `block_on`s on a
  thread with no Tokio context. Rebuild `target/debug/xtask`
  and reload the stdio server.
- MCP revalidation (2026-09-09): same attach, no reload.
  `connect` → `reboot` → splash Ferris (`scene=0 hold=0`, no PIN
  boxes). Second `get-snapshot` is Connect `FailedPrecondition`
  (`snapshot busy`); `snapshot-clear` then retry. Seven
  `page-down` reached `scene=7`. Dots at snapshot `expect`.
  `slide_x` / `slide_y` used page-end insets. After id 6,
  `target_step=0` and `last_log` `target show id=0`.
  `list-targets` `sticky-rs`. `disconnect` → `no broker`.
  `get-snapshot` structured JSON used to include LAST DRAW
  planes (~125 KiB). xtask now clears `bw` / `red` after the
  host write (empty fields omit from JSON) and adds `png`
  (absolute page-image path). CLI prints `png=` on the
  control line. `.red` on disk is the second gray4 SSD1677
  plane, not pigment.
- Fresh attach (2026-09-09): `connect` → splash `png` (Ferris,
  `scene=0 hold=0`, no `bw` / `red` keys) → `page-down` →
  shapes `png` (`scene=1`) → ack → `disconnect`.
- Landscape180 sit (2026-09-09, USB-C left, `hold=3`): page
  PNGs were 800×480 (not 480×800). Splash Ferris, shapes Koch,
  legend, and tones rematerialized upright. Seven `page-down`
  reached `scene=7`. First expect was landscape centre
  `400,240` (portrait `240,400` would miss). Dots at
  `400,240` / `80,80` / `720,80` / `80,400` / `720,400`.
  `slide_x` insets `80` / `720` at `y=240`; `slide_y` insets
  `80` / `400` at `x=400`. After id 6, `target_step=0` and
  `last_log` `target show id=0`.

## Difficult / crude

- Large storage chunks require ATT fragments no larger than the firmware's
  244-byte receive buffer. BlueR applies its own MTU adjustment; the transport
  additionally caps the resulting payload. An uncapped large negotiated MTU
  truncated a physical staging request and left its frame waiting for bytes.
  Firmware now rejects oversized writes and discards partial frames after five
  seconds without a fragment. Rebuild/restart an older broker before retrying.
- Storage waits require a job receipt. A completed later job, an idle cache,
  or a previously ready package cannot complete an earlier request. Receipt
  eviction and MCU reset fail the wait. A timeout clears the host assembler
  while retaining the session for recovery. Stress budgets include one second
  per requested round beyond the five-minute base; the earlier fixed
  deadline expired during a physical 1,000-round job that completed later.
- Storage status includes an optional GPIO9 `externalPower` indication. It
  reports a sampled digital level, not an analog voltage. Confirmed latch
  faults refuse a high or unknown indication; USB enumeration loss cannot
  substitute for checking external power.
- rmcp exposes only the remote-debug leaves. There is no
  stdio path for `flash-app`, restore, or `serve` (on purpose).
- The CLI owner holds the session. stdio MCP is a client of
  the same ConnectRPC endpoint as `cargo xtask remote-debug
  status`. Do not treat an in-process mutex as the GATT owner.
- The owner serializes GATT so two snapshot/inject RPCs cannot
  interleave ATT chunks.
- Auto-PIN and `monitor` share the UART lock. A sit that needs
  both will fail; use `--pin` or stop listen first.
- A listen that skipped Drop leaves `cdc-acm` unbound. `lsusb`
  still shows `1a86:55d3`, but `detect-connected` reports no
  QinHeng TTY (this sit: only an unrelated ACM remained).
  Default `connect` then claims the unique QinHeng over usbfs
  (flock on `/dev/bus/usb/{bus}/{dev}`) so auto-PIN does not
  need a replug. Stay on splash; Ferris never shows the PIN.
- `connect` spawns on-disk `target/debug/xtask` when that file
  exists so a deleted MCP inode is not required to start serve.
  New clap tools still need a new agent process. Detached serve
  logs to `$XDG_RUNTIME_DIR/sticky-rs/remote-debug.log`
  (does not inherit CLI/MCP stdio).
- Fresh MCP attach (2026-09-08): `status` reached the broker.
  With no `XDG_RUNTIME_DIR` the socket used to be
  `$TMPDIR/sticky-rs/…` while the desk CLI used
  `$XDG_RUNTIME_DIR/sticky-rs/`. The runtime dir now prefers
  `/run/user/<uid>/sticky-rs` when `XDG_RUNTIME_DIR` is unset
  so CLI and MCP share one broker. `connect` returns `pairing`
  (poll `status`); it no longer sits on the MCP client timeout.
  UART scrape starts at BlueZ `Connect` and covers one GATT
  wait plus one retry. Inject / snapshot still need `connected`.
  Firmware forgets the RAM LTK on drop (and on a leftover
  `Encrypted` without `PassKeyDisplay`) so the next Connect is a
  new PIN; `request_security` errors print `pair fail=pairing`
  even on splash.
- `frame: Version` on `get-snapshot` was a host bug: BlueZ TX
  notify used `Vec` + `pop` (LIFO). A 96 KiB plane is many ATT
  chunks; the assembler saw the last chunk first. `linux.rs`
  now `VecDeque` `push_back` / `pop_front`. Rebuild xtask and
  start a new broker (`disconnect` / `connect`); the stdio
  client can stay. After a Version fail, firmware stays armed
  — `snapshot-clear` before the next get.
- `reboot` resets the MCU, not the host. BlueZ leftover LTK after
  `CoreSw` must not be reused; wait for a new UART `pair pin=`.
- Local stdio tables (how a desktop client launches the server)
  are **not** git-owned. Do not add a client-named ignore line
  for them. Launch **`target/debug/xtask remote-debug --mcp`**,
  not `cargo xtask` (`xtask` is a `cargo run` alias). The leaf
  under `remote-debug` is optional so `--mcp` is not a clap
  “requires a subcommand” miss. Compile banners or a non-repo
  cwd break the JSON-RPC handshake; approving a server that
  never started still leaves no tools. `repo_root()` is
  `CARGO_MANIFEST_DIR`’s parent, so the binary does not need
  the client’s cwd.
