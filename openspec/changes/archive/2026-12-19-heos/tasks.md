# Tasks

This backfill records the behavior at `aad53f3`. The code exists; the tasks check that the specs
match it. Groups 1, 2 and 3 touch disjoint files.

## 1. HEOS protocol

- [x] 1.1 Check the decoder, command, encoding, status, event, value and controls requirements against `crates/denon-marantz-heos-proto/src/`; verify with the unit tests there and `tests/device_lines.rs`
- [x] 1.2 Check the allocation requirement against `crates/denon-marantz-heos-proto/tests/allocations.rs`; verify with that test
- [x] 1.3 Check that the fuzz targets `heos_stream` and `heos_message` cover the decoder and the parsers; verify that they build with `cargo clippy --locked --manifest-path fuzz/Cargo.toml --all-targets`

## 2. HEOS client

- [x] 2.1 Check the connect, command, bound, time limit, busy, heartbeat and reconnect requirements against `crates/denon-marantz-heos/src/client.rs` and `worker.rs`; verify with `crates/denon-marantz-heos/tests/client.rs`
- [x] 2.2 Check the state, change, position and subscription requirements against `crates/denon-marantz-heos/src/state.rs`; verify with its unit tests and `tests/queue_and_modes.rs`
- [x] 2.3 Check the HEOS lines of the `logging` requirements against `worker.rs`; verify with the `logs_hide` tests of `crates/denon-marantz-heos/tests/client.rs` without `sensitive-logs`

## 3. HEOS in the Avr

- [x] 3.1 Check the status, start, retry, match, player and change requirements against `crates/denon-marantz/src/heos_link.rs`, the `heos_*` methods of `avr.rs` and `avr/start.rs`; verify with `crates/denon-marantz/tests/heos.rs`
- [x] 3.2 Check the `has_heos` rule against `crates/denon-marantz-proto/src/spec.rs`; verify with its unit tests

## 4. Integration

- [x] 4.1 Specs `heos-client`, `heos-in-avr` and `heos-protocol` match the code at `aad53f3`; `openspec validate --changes --strict` and `--specs --strict` pass
- [x] 4.2 No `CHANGELOG.md` entry: no behavior changes

## Workflow follow-up

- Archived on adoption day as part of the OpenSpec backfill.
