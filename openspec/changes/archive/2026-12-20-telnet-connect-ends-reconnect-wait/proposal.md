# Proposal

## Why

A program cannot make the telnet task try again now. After a lost connection the task waits
before each try, and the wait doubles up to `TelnetConfig::reconnect_max` (30 s by default). A
remote that wakes from standby, while the receiver is up again, shows old values and slow commands
until that wait ends, for up to 30 s. `Avr::telnet_connect` does nothing while the task connects
again, so the program has no way to end the wait.

## What Changes

- `Avr::telnet_connect`, called while the task waits to connect again, ends that wait. The task
  then tries to connect at once. `Avr::start` calls the same code and does the same. The call
  returns at once with `Ok(())`, as today, and does not wait for the try.
- The call does not end a wait before `TelnetConfig::reconnect_min` has passed since the loss or
  the last try: an older receiver needs that time to free its one telnet connection, and calls in
  a loop must not make a tight loop of tries.
- A call while the task opens a connection ends the wait after that try, if the try fails. On a
  wake a try often runs, because the network is still coming up. A call while the task is
  connected changes nothing, also not a later wait.
- After a try that the call started fails, the wait goes on doubling from the wait it ended.

Not a breaking change: no new or changed signature. A call of `telnet_connect` during a wait
changes behavior (an earlier try); the rustdoc says so.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `telnet-connection`: the requirement "A call while the task runs opens nothing" says that the
  call opens no second connection; a new requirement says that the call ends a wait to connect
  again.

## Impact

- Code: `Telnet::connect` and `Worker::reconnect` in `crates/denon-marantz/src/telnet.rs`, the
  rustdoc of `Avr::telnet_connect` in `crates/denon-marantz/src/avr.rs`, tests in
  `crates/denon-marantz/tests/telnet.rs`. Docs: README, docs/ARCHITECTURE.md "Close and connect
  again", `CHANGELOG.md`.
- Protocols: no new line or request. The try is the same TCP connect on the telnet port.
- Receivers: all, with feature `telnet`. An older receiver that allows one telnet connection
  keeps the first wait after a lost connection.
- Dependencies: none.
