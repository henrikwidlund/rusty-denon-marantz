# Tasks

Backfill: the code exists at `aad53f3`. The tasks record what was checked. Groups 1 and 3 touch
disjoint files; group 2 uses the items of groups 1 and 3.

## 1. Line format (no IO)

- [x] 1.1 `crates/denon-marantz-proto/src/telnet/decoder.rs`, `event.rs`, `command.rs`: lines, events, the duplicate filter and command lines; verified by the unit tests of these files and the fuzz targets `telnet_stream`, `telnet_state` and `command_text`
- [x] 1.2 `crates/denon-marantz-proto/src/telnet/query.rs`, `answers.rs`, `probe.rs` (`SignalMisses`): the query table, groups, lists, answer forms and the answer tracker; verified by the unit tests of these files and the fuzz target `telnet_answers`

## 2. Connection, queue and signal

- [x] 2.1 `crates/denon-marantz/src/telnet.rs`: connect, status, keep-alive, reconnect, events, power-on hold, settings check, log lines; verified by the unit tests in `telnet.rs` and the connection tests in `crates/denon-marantz/tests/telnet.rs`
- [x] 2.2 `crates/denon-marantz/src/telnet.rs` (queue): pacing, answer tracking, waits, own queries, `DC?`, subwoofer follow-up, tuner queries; verified by the queue unit tests and the ask, sync and refresh tests in `crates/denon-marantz/tests/telnet.rs`
- [x] 2.3 `crates/denon-marantz/src/telnet.rs` (signal) and `crates/denon-marantz/src/avr/start.rs` (`refresh_signal`, `refresh_signal_pages`): hints, checks, absent signal values, BT.2020; verified by the signal tests in `crates/denon-marantz/tests/telnet.rs`, `crates/denon-marantz/tests/start.rs` and `crates/denon-marantz/tests/avr.rs`

## 3. TCP

- [x] 3.1 `crates/denon-marantz-shared/src/tcp.rs`, `task.rs`, `clippy.toml`: connect and write limits, socket options, graceful close; verified by the unit tests in `tcp.rs` and the close checks of the fake telnet port and the fake HEOS device

## 4. Integration

- [x] 4.1 Specs `signal-tracking`, `tcp-connections`, `telnet-connection`, `telnet-protocol` and `telnet-queries-and-pacing` match the code at `aad53f3`; `openspec validate --changes --strict` and `--specs --strict` pass
- [x] 4.2 No `CHANGELOG.md` entry: no behavior changes

## Workflow follow-up

- Archived on adoption day as part of the OpenSpec backfill.
