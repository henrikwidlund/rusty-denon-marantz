# Tasks

This backfill records the behavior at `aad53f3`. The code exists; the tasks check that the specs
match it. Groups 1 and 2 touch disjoint files.

## 1. Zone and sound controls

- [x] 1.1 Check the return, zone, number, volume, source, sound mode and key requirements against `crates/denon-marantz/src/zone_control.rs` and the command texts in `crates/denon-marantz-proto/src/telnet/command.rs`; verify with `crates/denon-marantz/tests/http_commands.rs` and the unit tests of `command.rs`
- [x] 1.2 Check the sound mode group requirement against `sound_mode.rs` and `sound_mode_list.rs` in `crates/denon-marantz-proto/src/`; verify with their unit tests
- [x] 1.3 Check the tone control, Audyssey, Dirac Live, Auro, step and form requirements against `tone_control.rs`, `audyssey.rs`, `dirac.rs` and `sound_control.rs`; verify with `crates/denon-marantz/tests/http_commands.rs` and `tests/telnet.rs`
- [x] 1.4 Check the toggle and raw command requirements against `Avr::toggle`, `toggle_from` and `send` in `avr.rs`; verify with `crates/denon-marantz/tests/telnet.rs`

## 2. Device, video and tuner controls

- [x] 2.1 Check the device setter and reset key requirements against `device_control.rs`; verify with its unit tests and `tests/telnet.rs`
- [x] 2.2 Check the video and tuner requirements against `video_control.rs`, `tuner_control.rs` and `crates/denon-marantz-proto/src/tuner.rs`; verify with their unit tests, `tests/http_commands.rs` and `tests/telnet.rs`
- [x] 2.3 Check the tuner probe requirements against `tuner_probe.rs` and `Avr::tuner_info`; verify with `crates/denon-marantz/tests/tuner_probe.rs`
- [x] 2.4 Check that the fuzz target `command_text` covers the command lines with caller text; verify with `cargo clippy --locked --manifest-path fuzz/Cargo.toml --all-targets`

## 3. Integration

- [x] 3.1 Specs `device-video-tuner-controls` and `zone-and-sound-controls` match the code at `aad53f3`; `openspec validate --changes --strict` and `--specs --strict` pass
- [x] 3.2 No `CHANGELOG.md` entry: no behavior changes

## Workflow follow-up

- Archived on adoption day as part of the OpenSpec backfill.
