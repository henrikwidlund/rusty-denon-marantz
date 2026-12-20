# Proposal

## Why

After a network restart, a receiver accepts a telnet connection and resets it at once, for a few
seconds (README "Notes about receivers"). Other cases may exist but are not proven. After each
lost connection the task starts its wait again at `TelnetConfig::reconnect_min` (0.5 s). So such
a receiver gets a new connection about every 0.5 s for as long as it does this, which loads it and
fills the debug log. A program has no setting to make the wait grow over such short connections.

## What Changes

- New field `TelnetConfig::stable_after: Duration`. A connection that lasted at least this time
  starts the next wait at `reconnect_min`. A shorter connection makes the next wait twice the wait
  before that connection, up to `reconnect_max`.
- The default is `Duration::ZERO`: every connection counts as stable, so the waits are as today.
  A program opts in. A network restart of the receiver accepts and resets connections for a few
  seconds (README "Notes about receivers"); with a value above zero the task then connects later
  after such a restart.
- The first connection of the task, opened by `telnet_connect` or `start`, had no wait; if it is
  short, the next wait is `reconnect_min`.

Not a breaking change for callers that start from `TelnetConfig::default()`: the struct is
`#[non_exhaustive]`, and the default keeps the behavior.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `telnet-connection`: the requirement "A lost connection is opened again with growing waits"
  names the exception; a new requirement says how a short connection keeps the wait growing.

## Impact

- Code: `TelnetConfig` and `Worker::run` and `Worker::reconnect` in
  `crates/denon-marantz/src/telnet.rs`, tests in `crates/denon-marantz/tests/telnet.rs`. Docs:
  README (the note on network restarts), docs/ARCHITECTURE.md "Close and
  connect again", `CHANGELOG.md`.
- Protocols: no new line or request.
- Receivers: all, with feature `telnet`. Nothing changes unless a program sets the field.
- Dependencies: none.
