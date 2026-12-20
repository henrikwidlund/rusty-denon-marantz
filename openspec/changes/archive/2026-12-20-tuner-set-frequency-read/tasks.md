# Tasks

## 1. Read after the two tuner commands

- [x] 1.1 Add `TunerCommand::Frequency(_)` and `TunerCommand::LetteredPreset(_)` to the tuner arm of
  `Reads::after` in `crates/denon-marantz/src/command.rs`
- [x] 1.2 Unit test in `command.rs`: `Frequency` and `LetteredPreset` give the tuner read (fails
  without 1.1); `StoreLetteredPreset`, `Mode`, `PresetOff`, `DabDrc` and `DabStationOrder` give
  none

## 2. Docs

- [x] 2.1 Rustdoc of `Avr::http_send`: a band, frequency or preset command of the analog tuner reads
  the band and frequency while the main zone plays the tuner
- [x] 2.2 README: the read after an analog tuner command names the commands that tune (band,
  frequency or preset); docs/ARCHITECTURE.md: no change
- [x] 2.3 No fuzz target changes: no parser changes
- [x] 2.4 No `CHANGELOG.md` entry: the first release is not out, and its entry says that after a
  command over HTTP the values it changed are read

## Workflow follow-up

- No pull request: the code is in commit `66d4620` on `main`; archived after it was pushed.
