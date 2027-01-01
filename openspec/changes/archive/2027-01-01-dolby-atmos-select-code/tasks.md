# Tasks

## 1. The table and the match rule

- [x] 1.1 The private enum `Stands`, the row struct with `by_group` and `by_words`, and
  `LIST_NAMES` in `crates/denon-marantz-proto/src/sound_mode_list.rs`; the row
  `by_words("Dolby Atmos", SoundModeGroup::DolbyDigital)`; `by_group` for all other rows; the
  comments say what the mark means
- [x] 1.2 The private helper for the group of a match by group; `entry_for` and `name_for` step 3
  use it; `entry_for` gives no group entry for a `REPORTED_NAMES` text whose list name is
  `Stands::ForItself`
- [x] 1.3 Rustdoc of `SoundModeGroup::from_list_name`, `SoundModeEntry::code`,
  `SoundModeList::entry_for` and `SoundModeList::name_for` says the rule, with `Dolby Atmos` as
  the example where it helps; `SoundModeEntry::group` points to `from_list_name`
- [x] 1.4 Unit tests in the same file: the entry `Dolby Atmos` has the group Dolby Digital and
  the code `DOLBY DIGITAL`, also in other case; `entry_for("DOLBY AUDIO - DOLBY SURROUND")` gives
  `None` with the list `Stereo`, `Dolby Atmos`, and the entry `Dolby Surround` with the list
  `Dolby Atmos`, `Dolby Surround`; `entry_for("DOLBY ATMOS")` gives `None` with the list
  `Stereo`, `Dolby Surround`; `name_for("DOLBY ATMOS")` still gives `Dolby Atmos` with the list
  `Stereo`, `Dolby Surround` (the test
  `another_mode_of_the_same_group_leaves_the_built_in_name` stays); another reported mode of the
  Dolby Digital group finds the `Dolby Surround` entry; each `Stands::ForItself` name has a
  `REPORTED_NAMES` pair. Update the tests that assert `None` for `from_list_name("Dolby Atmos")`:
  `a_list_name_gives_its_group_without_an_entry` and
  `a_list_name_has_the_group_of_its_reported_mode`
- [x] 1.5 A test in `crates/denon-marantz/tests/telnet.rs`, next to the test of
  `select_sound_mode_entry`: the entry `Dolby Atmos` writes `MSDOLBY DIGITAL`
- [x] 1.6 Fuzz target `fuzz/fuzz_targets/sound_mode_list.rs`: drop the group part of the
  `name_for` check; keep that a `name_for` result that the list does not have has no entry with
  its words; update the doc comment of the target
- [x] 1.6a Marker proof (ADR 0026): a temporary `panic!` in the changed check where the name is
  not in the list; a run with the seed inputs alone shows that they reach it; then remove the
  marker. No new seed: `scripts/fuzz-seeds.sh` holds `DOLBY ATMOS`
- [x] 1.7 `CHANGELOG.md`: in the `entry_for` entry, say that `select_sound_mode_entry` selects the
  list entry `Dolby Atmos`, and that `entry_for` matches `Dolby Atmos` only by its words
- [x] 1.8 No README or docs/ARCHITECTURE.md change: no change to how the crates work together.
  docs/device-notes.md: add that the AVC-A10H list depends on the signal (`Dolby Atmos` with an
  Atmos signal, `Dolby Surround` with PCM), and, after task 2.2, that `MSDOLBY DIGITAL` selects
  Dolby Atmos

## 2. Checks

- [x] 2.1 The verification lines of the project context pass
- [x] 2.2 Device test on an AVC-A10H, with the owner's OK before the run: with an Atmos signal,
  `select_sound_mode_entry` with the entry `Dolby Atmos` writes `MSDOLBY DIGITAL` and the
  receiver reports `DOLBY ATMOS`

## Workflow follow-up

- Committed to `main` as `04dc539`, without a pull request; archived in the next commit.
