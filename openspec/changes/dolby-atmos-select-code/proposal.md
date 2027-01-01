# Proposal

## Why

A program that shows the sound mode list of the receiver cannot select the entry `Dolby Atmos`.
`ZoneControl::select_sound_mode_entry` gives `Error::UnknownSoundMode` for it, because the
library has no code for the name. The AVC-A10H lists `Dolby Atmos` in the Movie, Music and Game
groups when the signal allows it, so a user sees a mode in the list that the program cannot
select.

The protocol specs give the code: they list `MSDOLBY ATMOS` as an answer to `MSDOLBY DIGITAL`
(see Impact). But `Dolby Atmos` is another mode than `Dolby Surround`, which has the same code. The library uses the group
of a list name for two things: the code to send, and the entry that stands for a reported mode
in other words (`entry_for`, and step 3 of `name_for`). If `Dolby Atmos` only gets the group,
`entry_for` can give the `Dolby Atmos` entry for a reported `Dolby Surround`, and `name_for` gives
`None` for `DOLBY ATMOS` while an old list with `Dolby Surround` is still there.

## What Changes

- `Dolby Atmos` becomes a list name of the Dolby Digital group, so
  `SoundModeEntry::code` gives `DOLBY DIGITAL` for it and `select_sound_mode_entry` sends
  `MSDOLBY DIGITAL`.
- Each list name gets a mark that says if an entry with that name stands for every mode of its
  group. `Dolby Atmos` does not: it is its own mode. All other list names keep their behavior.
- `SoundModeList::entry_for` finds an entry by group only among entries that stand for their
  group, and not for a reported mode whose built-in list name is its own mode (`DOLBY ATMOS`).
- `SoundModeList::name_for` never blocks a built-in name that is its own mode. Other names keep
  the group check.
- The fuzz target `sound_mode_list` drops its group check of `name_for`. The unit tests cover
  the group rule.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `zone-and-sound-controls`: the list entry `Dolby Atmos` has a code; the group match of
  `entry_for` and `name_for` skips a list name that is its own mode.

## Impact

- Code: `crates/denon-marantz-proto/src/sound_mode_list.rs`;
  `fuzz/fuzz_targets/sound_mode_list.rs`. Docs: `CHANGELOG.md`, `docs/device-notes.md`, rustdoc.
- Protocols: telnet `MS` command. `MSDOLBY DIGITAL` is already sent for `Dolby Surround` and for
  `SoundModeGroup::DolbyDigital`; no new command. Proof that it selects Dolby Atmos: the Denon
  protocol specs (FY23 and AVC-X8500H) list `MSDOLBY ATMOS` as an answer to `MSDOLBY DIGITAL`.
  An A10H capture where `MSDOLBY DIGITAL` got the answer `DOLBY ATMOS` does not prove it: the
  receiver gave the same answer to `MSMULTI CH IN` and `MSDTS SURROUND`, right after the signal
  changed to Dolby Atmos. The device test (task 2.2) proves it. The list lines
  `MOV021Dolby Atmos`, `MUS050Dolby Atmos` and `GAM080Dolby Atmos` are in A10H captures. The
  captures are in the git-ignored `local/` folder.
- Receivers: all, both brands. Proven on an AVC-A10H only.
- Public behavior: `SoundModeGroup::from_list_name("Dolby Atmos")` and
  `SoundModeEntry::group` give `Some(SoundModeGroup::DolbyDigital)` instead of `None`.
  `entry_for("DOLBY ATMOS")` gives `None` instead of the first Dolby Digital entry when the list
  has no `Dolby Atmos` entry. No signature changes. The crates are not published yet.
- Dependencies: none.
