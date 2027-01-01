# Proposal

## Why

A program that shows the sound mode of a zone wants the name of the sound mode list (`Stereo`),
not the telnet `MS` text in capitals (`STEREO`). `SoundModeList::entry_named` gives that name,
but only when the list is there. A new `Avr`, for example after a program starts, has an empty
list until the receiver sends `OPSMLALL END`. That can take some seconds, so the program shows
`STEREO` and then `Stereo`. The receiver sends the list lines slowly, so an earlier query would
save little. The library keeps no state between runs of a program, so it cannot keep the list
of an earlier run. The list also depends on the input: after an input change, the receiver can
report the new mode while the list of the old input is still there.

## What Changes

- New method `SoundModeList::name_for(raw) -> Option<&str>`: the list name for a reported sound
  mode. It gives the name of the list entry with the same words as `raw`. Otherwise it gives a
  name from a built-in table: in the list spelling when the list has it, and else when no list
  entry has the group of that name, for example while the list is empty or is still the list of
  another input. Otherwise `None`.
- The built-in table holds only pairs with proof: the list name seen in an `OPSMLALL` answer,
  and the `MS` text seen in an `MS` event or a protocol spec. Ten pairs differ only in case
  (`STEREO` and `Stereo`). One pair has other words: `MCH STEREO` and `Multi Ch Stereo`.
- Unit tests, the allocation test and the fuzz target `sound_mode_list` cover the new method.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `zone-and-sound-controls`: a new requirement for the list name of a reported sound mode.

## Impact

- Code: `crates/denon-marantz-proto/src/sound_mode_list.rs`;
  `crates/denon-marantz-proto/tests/allocations.rs`; `fuzz/fuzz_targets/sound_mode_list.rs`;
  the seed inputs in `scripts/fuzz-seeds.sh`.
  Docs: `CHANGELOG.md`.
- Protocols: telnet `MS` events and `OPSMLALL` answer lines, which the library already reads.
  No command, query or request is added, so no proof under ADR 0012 is needed. Proof of the
  table pairs:
  - Both forms seen on an AVC-A10H: `STEREO`, `MULTI CH IN`, `DIRECT`, `PURE DIRECT`,
    `DOLBY ATMOS`, `VIDEO GAME` and `MATRIX`. For `MCH STEREO`: the list entry
    `Multi Ch Stereo` was chosen on the receiver, and it then reported `MCH STEREO`.
  - The list name seen on an AVC-A10H, the `MS` text in the Denon protocol specs (FY2024 and
    others): `ROCK ARENA`, `JAZZ CLUB` and `MONO MOVIE`.
  - The protocol specs and the `denonavr` Python library have no list names; they give the `MS`
    texts only.
- Receivers: all, both brands. The pairs are proven on an AVC-A10H only. A receiver that writes
  a name in another way gets the table name only while its list has no entry of that group,
  and `None` once its list has one.
- Breaking: no.
- Dependencies: none.
