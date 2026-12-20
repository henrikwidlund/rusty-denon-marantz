# Tasks

## 1. End the wait

- [x] 1.1 `Telnet` and `Worker` in `crates/denon-marantz/src/telnet.rs` share an `Arc<Retry>`
  (flag and `Notify`); `Telnet::connect` asks for a try when the task runs; the flag is cleared
  only before the status turns `Disconnected` and before each try; unit tests of `Retry`
- [x] 1.2 `Worker::reconnect` ends its sleep on the notification, but not before `reconnect_min`
  after the loss or the last try; the wait doubles after a failed try as before
- [x] 1.3 Test in `crates/denon-marantz/tests/telnet.rs`: with the port closed, the task waits
  after a failed try; the port opens and `telnet_connect` makes the task connect within a short
  time, before the wait would end (fails without 1.1 and 1.2)
- [x] 1.4 Test: `telnet_connect` at once after the receiver closes the connection does not make a
  try before `reconnect_min`
- [x] 1.5 Test: `telnet_connect` in a loop while the port is closed makes at most one try per
  `reconnect_min` (fails when the floor counts from the start of `reconnect` only)
- [x] 1.6 A call during a try has no integration test: a loopback try ends at once, so it cannot
  be caught in flight; the `Retry` unit tests cover the flag. A call while connected is tested
  with the telnet-stable-after change, which can make the wait after a loss longer

## 2. Docs

- [x] 2.1 Rustdoc of `Avr::telnet_connect`: a call while the task waits to connect again ends the
  wait, not before `reconnect_min`; rustdoc of `TelnetStart::AlreadyRunning`; rustdoc of
  `TelnetConfig::reconnect_min` and `reconnect_max` if they name the waits
- [x] 2.2 README (the part on reconnects) and docs/ARCHITECTURE.md "Close and connect again"
- [x] 2.3 `CHANGELOG.md`: the telnet entry says that `telnet_connect` ends a wait to connect again
- [x] 2.4 No fuzz target changes: no parser changes
- [x] 2.5 No manual test with a real receiver: no new line or request

## Workflow follow-up

- Pull request #26, merged to `main` as `8bbaec2`; archived after the merge.
