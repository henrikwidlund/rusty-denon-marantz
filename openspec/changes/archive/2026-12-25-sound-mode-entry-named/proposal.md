# Proposal

## Why

A program that shows the sound mode of a zone gets two forms of the same name: the telnet `MS`
text in capitals (`DOLBY ATMOS`) and the name of the sound mode list (`Dolby Atmos`). It wants to
show the list name for the `MS` text. `SoundModeList::entry_for` can give an entry of another
mode: when no name has the same words, it gives the first entry of the same group. A display
must not show another mode than the receiver reports, and the word compare that the program
needs is not public.

## What Changes

- New method `SoundModeList::entry_named(raw) -> Option<&SoundModeEntry>`: the first entry whose
  name has the same words as `raw`, without ASCII case and extra white space. No group match.
- `SoundModeList::entry_for` uses it for its first step; its answers do not change.
- Unit tests, the allocation test and the fuzz target `sound_mode_list` cover the new method.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `zone-and-sound-controls`: a new requirement for the list entry of a reported sound mode.

## Impact

- Code: `crates/denon-marantz-proto/src/sound_mode_list.rs`;
  `crates/denon-marantz-proto/tests/allocations.rs`; `fuzz/fuzz_targets/sound_mode_list.rs`.
  Docs: `CHANGELOG.md`.
- Protocols: none. The method compares texts that the library already has. No command, query or
  request is added, so no proof under ADR 0012 is needed.
- Receivers: all, both brands.
- Breaking: no.
- Dependencies: none.
