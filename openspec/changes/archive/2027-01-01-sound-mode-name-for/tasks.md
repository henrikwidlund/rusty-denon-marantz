# Tasks

## 1. The list name

- [x] 1.1 The table of 11 pairs (`MS` text, list name) in
  `crates/denon-marantz-proto/src/sound_mode_list.rs`, with a comment that says the proof rule
- [x] 1.2 `SoundModeList::name_for` in the same file, with rustdoc
- [x] 1.3 Unit tests: each table pair with an empty list; the list spelling wins; a list with
  an entry of the group in other words gives `None`; a list of another input without an entry
  of the group gives the table name; another mode of the same `MS` group (`Dolby Surround`)
  leaves `Dolby Atmos`; a list with `Multi Ch Stereo` gives it for `MCH STEREO`; each table
  name with a group has the group of its `MS` text; an unknown mode, an empty text and fewer
  words give `None`
- [x] 1.4 Allocation test in `crates/denon-marantz-proto/tests/allocations.rs`: the new method,
  with a list and with an empty list
- [x] 1.5 Fuzz target `fuzz/fuzz_targets/sound_mode_list.rs`: for each line, `name_for` gives
  the name of `entry_named` when there is one, and otherwise a name that the list has, or a
  name only when no list entry has the group of that name; seed lines `PURE DIRECT` and
  `DOLBY ATMOS` in `scripts/fuzz-seeds.sh`, so that the seeds reach a table name that the list
  does not have
- [x] 1.5a Marker proof (ADR 0026): a temporary `panic!` in the new check where the name is not
  in the list, a run with the seed inputs alone shows that they reach it; the marker is then
  removed
- [x] 1.6 `CHANGELOG.md`: `name_for`, next to the line for `entry_named`
- [x] 1.7 No README, docs/ARCHITECTURE.md or docs/device-notes.md change: no change to how the
  crates work together, and no new receiver note
- [x] 1.8 No manual test with a real receiver: nothing is sent

## 2. Checks

- [x] 2.1 The verification lines of the project context pass

## Workflow follow-up

- Committed to `main` as `b4c7ffa`, without a pull request; archived in the next commit.
