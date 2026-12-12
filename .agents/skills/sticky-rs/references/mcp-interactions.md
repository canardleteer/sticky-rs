# stdio MCP (`cargo xtask remote-debug --mcp`)

Use the [CLI catalog](xtask.md) for command flags and the
[firmware verification workflow](../../../../firmware/embassy-debug/AGENTS.md#remote-debug-verification-workflow)
for live pairing. Follow the [live-ask rules](../../../../AGENTS.md) before contacting
a device.

## Attach

Build with `cargo build --locked -p xtask`. Configure the stdio client to run
`target/debug/xtask remote-debug --mcp` using the executable's absolute path.
Start a fresh agent after rebuilding xtask, changing its MCP interface, or
changing the `remote-debug` firmware. The client starts the server at launch.

The stdio server and CLI use the same ConnectRPC owner. `connect` launches the
owner if needed and returns `pairing`. The owner holds GATT, reassembles
notifications in FIFO order, and serializes requests. Poll `status` until it
reports `connected` or `pair failed`. When the owner is absent, the server
reports `no broker; run connect or serve` with the endpoint path.

The owner writes `remote-debug.connect` and `remote-debug.log` under
`$XDG_RUNTIME_DIR/sticky-rs/`. On Linux, when `XDG_RUNTIME_DIR` is unset,
the runtime directory prefers `/run/user/<uid>/sticky-rs/` if available.
After an owner-only change, rebuild xtask and disconnect and reconnect to
restart the detached process.

Default `connect` takes the UART lock while scraping a new `pair pin=`.
Stop `monitor` before auto-PIN, or supply `pin` to pair without UART.
Use advertise names for targets. Use `remember` only on request and keep
factory and CH343 serial allowlists in gitignored `developer-data/remote-debug/`.
Keep MACs and PINs out of stored records and tool responses.

## Tools

Tool names match the remote-debug leaves below. Host operations such as
backup, restore, flash, and `serve` stay on the CLI.

| Tool | Role |
| --- | --- |
| `connect` | Start the owner and pair with the named target. Pairing progress is available through `status`. |
| `status` | Read connection state and the last cached snapshot metadata. |
| `list-targets` | List the advertise names held by the owner. |
| `inject-touch` | Send framebuffer or page coordinates. Set `page` for page pixels and `phase` for slide edges. |
| `inject-button` | Send `ok`, `page-up`, or `page-down`. Omit `down` for a short press or supply a Boolean for one edge. |
| `get-snapshot` | Arm the last composed frame and write its PNG and plane files. |
| `snapshot-ack` | Release the snapshot with the returned nonce. |
| `snapshot-clear` | Clear the frozen slot without a nonce. |
| `logs` | Drain target and scene events oldest first. `limit` defaults to 16. |
| `reboot` | Reset the MCU and reconnect unless `no_reconnect` is set. Normal reboot waits for storage. |
| `disconnect` | Drop the target's GATT session. The owner exits when the last target disconnects. |
| `storage` | Request storage operations and wait for a correlated receipt. |

The server advertises instructions, the prompts `desk-sit`, `targets-walk`,
and `after-failed-snapshot`, and the resources `sticky-rs://remote-debug/pickup`,
`sticky-rs://remote-debug/tools`, and `sticky-rs://remote-debug/snapshot`.
Tool schemas are JSON objects. Structured output uses the ConnectRPC response
shape, with host-only image fields for snapshots.

## Snapshots and input

1. **Connect.** Start on the splash screen, which advertises when the firmware
   includes `remote-debug`. Look for `connected` in `status`.
2. **Capture a frame.** Call `get-snapshot` and open `png`. The image is in
   page space. `pageWidth` and `pageHeight` are 480×800 for portrait holds
   (`hold` 0 or 1) and 800×480 for landscape holds (`hold` 2 or 3). The
   sibling `.bw` file contains the packed first SSD1677 plane. Targets and
   Shapes use single-plane snapshots. Gray4 snapshots also write the second
   plane to `.red`.
3. **Send an input.** Acknowledge the snapshot. Send a product key or a tap.
   For coordinates taken from the PNG, use `page: true`. Wait for the next
   compose before requesting another frame. `status` caches `scene`, `hold`,
   and `expect` from the last snapshot.
4. **Walk the targets.** Use Page Down to reach `scene=targets`. Tap the
   snapshot's `expect` for a dot. For a slide, send `down`, `move`, and
   `up` along the indicated axis between the two page-end insets
   (`TARGET_SLIDE_END_INSET` from each end). Acknowledge each snapshot before
   taking another one. The final mark wraps `target_step` to zero.
5. **Disconnect.** End the target session with `disconnect`.

## Storage

Storage actions cover status, provision, verify, stress, power-cycle, quiesce,
stage, fault, and sleep. Confirm destructive actions with `yes: true`.
Fault and timed-sleep controls require `storage-test`. CLI and MCP share the
input bounds and staging implementation. Send at most 512 bytes per staging
chunk and 1024 bytes of metadata. The image must fit the factory app0 partition.

Match completion to the submitted job ID. Reboot, eviction, and timeout fail
the wait. Use `quiesce` to park SD and `power-cycle` to resume it. A refused
normal reboot keeps the GATT session. The `force` option bypasses the storage
barrier. The optional `externalPower` field reports GPIO9's digital indication.
Latch faults require a low indication. Follow the
[storage guide](../../../../docs/storage.md) for verification and power
measurement requirements.

## Troubleshooting

- **Empty tool table.** Check the executable path and the stdio handshake.
  Start a new agent after rebuilding the server.
- **UART busy.** Stop the existing UART owner before auto-PIN. When USB still
  sees the CH343 but `cdc-acm` is unbound, `connect` can claim the unique
  QinHeng device through usbfs.
- **Snapshot busy or incomplete.** Clear the armed slot with
  `snapshot-clear` before retrying. Keep notifications FIFO and restart a
  stale owner after rebuilding. `remote psram map failed` on UART means the
  firmware could not allocate LAST planes for snapshots.
- **Connection lost after reboot.** Wait for splash advertising and a fresh
  SMP PIN. The MCU loses its RAM bond on reset.
- **Storage response stalls.** Keep ATT fragments within the firmware's receive
  buffer after the BlueZ MTU adjustment. The firmware discards partial frames
  after five seconds without a fragment. A receipt timeout clears the host
  assembler and keeps the session available for recovery.

## Self-test

On Linux, `cargo test --locked -p xtask --test remote_debug_stdio` launches
an xtask stdio server with an isolated runtime directory. The test discovers
its tools and checks the missing-broker error, then reads typed status and
targets from a loopback ConnectRPC owner with a fake transport. `cargo xtask ci`
runs this test with the host suite.

Launch a fresh agent with the rebuilt stdio server. For host-only verification,
use an isolated runtime directory and a loopback mock owner. Check initialize,
the tool schemas, prompts, and resources. Check the missing-owner response,
then exercise broker routing, correlated storage receipts, input bounds, and
clean shutdown at EOF.

With an explicit live ask, follow the [firmware workflow](../../../../firmware/embassy-debug/AGENTS.md#remote-debug-verification-workflow)
to verify pairing, injection, capture, and disconnect. Use the splash screen
and auto-PIN for a host desk session.
