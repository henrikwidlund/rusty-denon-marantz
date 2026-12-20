# Tasks

This backfill records the behavior at `aad53f3`. The code exists; the tasks check that the specs
match it.

## 1. State

- [x] 1.1 Check the unknown, unreadable, power, volume, sound mode and channel list requirements against `crates/denon-marantz-proto/src/state.rs` and `volume.rs`; verify with their unit tests and `crates/denon-marantz-proto/tests/state_values.rs`
- [x] 1.2 Check the source, source list and now playing requirements against `state.rs`, `source.rs` and `source_list.rs`; verify with their unit tests
- [x] 1.3 Check the `quiet_changes` and `apply_command` requirements against `effects.rs` and `state.rs`; verify with their unit tests
- [x] 1.4 Check that the fuzz targets `telnet_state`, `telnet_stream` and `appcommand_response` cover the state updates; verify with `cargo clippy --locked --manifest-path fuzz/Cargo.toml --all-targets`

## 2. Changes in the Avr

- [x] 2.1 Check the one state, change and lag requirements against `crates/denon-marantz/src/channels.rs` and the state methods of `avr.rs`; verify with the unit test in `channels.rs` and `crates/denon-marantz/tests/avr.rs`
- [x] 2.2 Check the blank Audyssey and HDMI output rule against `read_appcommand0300` in `avr.rs`; verify with `crates/denon-marantz/tests/telnet.rs`

## 3. Integration

- [x] 3.1 Spec `receiver-state` matches the code at `aad53f3`; `openspec validate --changes --strict` and `--specs --strict` pass
- [x] 3.2 No `CHANGELOG.md` entry: no behavior changes

## Workflow follow-up

- Archived on adoption day as part of the OpenSpec backfill.
