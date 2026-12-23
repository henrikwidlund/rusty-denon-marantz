# Tasks

Phase 2 depends on phase 1.

## 1. The three questions

- [x] 1.1 `changes_speaker_setting`, `selects_speaker_preset` and `selects_dirac_slot` in the new
  `crates/denon-marantz-proto/src/telnet/speaker.rs`, with rustdoc; export from `telnet`
- [x] 1.2 `Command::changes_speaker_setting`, `Command::selects_speaker_preset` and
  `Command::selects_dirac_slot` in the same file, with rustdoc; the helper
  `SoundSettingValue::changes_speaker_setting` in `sound_settings.rs`
- [x] 1.3 Unit tests: the lines that count and that do not count, the queries, a value in front
  of the `?`, the preset lines, the slot lines; typed commands against their lines for both
  brands and the three zones; the answers of typed commands; the text tables of the sound
  settings in `sound_settings.rs` also compare each setting with its text
- [x] 1.4 Allocation test in `crates/denon-marantz-proto/tests/allocations.rs`

## 2. Docs and checks

- [x] 2.1 `CHANGELOG.md`: the three functions and the three methods
- [x] 2.2 README: the functions next to the block rules
- [x] 2.3 No docs/ARCHITECTURE.md change: no change to how the crates work together
- [x] 2.4 Fuzz target `fuzz/fuzz_targets/command_text.rs`: the three functions for the text, and
  the typed answers against the answers for each written line
- [x] 2.5 No manual test with a real receiver: nothing is sent
- [x] 2.6 The verification lines of the project context pass

## Workflow follow-up

- Pull request #32, merged to `main` as `7371607`; archived after the merge.
