# Tasks

## 1. The lookup

- [x] 1.1 `SoundModeList::entry_named` in `crates/denon-marantz-proto/src/sound_mode_list.rs`,
  with rustdoc; `entry_for` uses it for its first step
- [x] 1.2 Unit tests: a name in other case and spacing; a raw text that only `entry_for` finds
  by its group; no entry for an empty text, fewer words and an empty list
- [x] 1.3 Allocation test in `crates/denon-marantz-proto/tests/allocations.rs`: the new method
- [x] 1.4 Fuzz target `fuzz/fuzz_targets/sound_mode_list.rs`: each listed name finds an entry
  with its words; for each line, `entry_named` gives the first entry with the words of the
  line, and `entry_for` the same entry when there is one
- [x] 1.5 `CHANGELOG.md`: `entry_named`, next to a line for `entry_for`
- [x] 1.6 No README or docs/ARCHITECTURE.md change: no change to how the crates work together
- [x] 1.7 No manual test with a real receiver: nothing is sent

## 2. Checks

- [x] 2.1 The verification lines of the project context pass

## Workflow follow-up

- Pull request #37, merged to `main` as `89c8ee0`; archived after the merge.
