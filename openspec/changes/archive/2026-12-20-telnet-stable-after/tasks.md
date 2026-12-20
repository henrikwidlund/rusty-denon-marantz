# Tasks

Depends on the change telnet-connect-ends-reconnect-wait: both change `Worker::reconnect`.

## 1. Keep the wait over short connections

- [x] 1.1 `TelnetConfig::stable_after` in `crates/denon-marantz/src/telnet.rs`, default
  `Duration::ZERO`, with rustdoc; no check rule
- [x] 1.2 `Worker::reconnect` takes the start wait and returns the used wait with the stream;
  `Worker::run` notes the open time and picks the next start wait
- [x] 1.3 Test in `crates/denon-marantz/tests/telnet.rs`: with `stable_after` set, connections
  that the fake closes at once get waits that grow (fails without 1.2)
- [x] 1.4 Test: after the waits have grown, a connection that lasts `stable_after` makes the next
  wait `reconnect_min`
- [x] 1.5 Unit test: `TelnetConfig::default().stable_after` is zero; test with the fake: with the
  default, connections that the fake closes at once each get the `reconnect_min` wait
- [x] 1.6 Test: a `telnet_connect` call while connected does not end the longer wait that
  `stable_after` gives after the next loss (fails when the flag of the
  telnet-connect-ends-reconnect-wait change is not cleared at the loss)

## 2. Docs

- [x] 2.1 Rustdoc of `TelnetConfig::reconnect_min` names `stable_after`
- [x] 2.2 README: the note on network restarts names `stable_after`; docs/ARCHITECTURE.md "Close
  and connect again"
- [x] 2.3 `CHANGELOG.md`: the telnet entry names `TelnetConfig::stable_after`
- [x] 2.4 No fuzz target changes: no parser changes
- [x] 2.5 No manual test with a real receiver: no new line or request

## Workflow follow-up

- Pull request #26, merged to `main` as `8bbaec2`; archived after the merge.
