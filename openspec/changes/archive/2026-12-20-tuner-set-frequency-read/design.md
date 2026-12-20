# Design

## Context

Current State Analysis at `66842fb`:

- `Reads::after` (`crates/denon-marantz/src/command.rs:99`) maps a command to the reads that follow
  it over HTTP. Its tuner arm (`command.rs:144-151`) has 6 of the 27 `TunerCommand` variants:
  `FrequencyUp`, `FrequencyDown`, `Band`, `PresetUp`, `PresetDown` and `Preset`. `Frequency` and
  `LetteredPreset` change the band and frequency too, but fall to `_ => 0`.
- The unit test `command.rs:255-268` checks `FrequencyUp` and five commands with no read; it does
  not check `Frequency` or `LetteredPreset`.
- The tuner page is read only while the main zone plays the tuner (requirement "The tuner page is
  read only while the tuner plays"); the fake receiver tests
  `a_tuner_command_reads_the_tuner_page` and `a_tuner_command_reads_no_page_for_another_source` in
  `crates/denon-marantz/tests/http_commands.rs` cover this for `FrequencyUp`.

## Goals / Non-Goals

**Goals:**

- Every analog tuner command that can change the band or frequency reads the tuner page.

**Non-Goals:**

- HD Radio commands: the tuner page has the analog tuner only.
- `Mode`, `PresetOff`, `StorePreset`, `StoreLetteredPreset`, `DabDrc` and `DabStationOrder`: they
  do not change the band or frequency.

## Decisions

- Add `TunerCommand::Frequency(_)` and `TunerCommand::LetteredPreset(_)` to the tuner arm. The rest
  of the read path stays as it is, so the tuner-plays check and the shared read of commands sent
  within a short time apply to them too.
- Alternative: keep the exception and document it. Rejected: the state stays wrong with no event to
  fix it, and there is no reason to treat these two commands apart from `Preset`.

Public API: none added or changed. Not a breaking change. Feature `http`.

Bounds: none new. The read uses the existing `FollowUpRead` timing.

## Risks / Trade-offs

The change touches the HTTP reads after commands (a risky surface).

- [A set frequency causes one more HTTP request] → It is the same read the other tuner commands
  make, it runs only while the tuner plays, and commands sent within a short time share one read.
- [The page is read before the receiver shows the new frequency] → Same as for the other tuner
  commands; the next read or command shows it.

No parser changes, so no fuzz target changes.

## Migration Plan

Verification target: the unit test of `Reads::after` in `command.rs`, with the full CI check set
(all feature sets). No manual test with a real receiver: the test receiver has no tuner.
