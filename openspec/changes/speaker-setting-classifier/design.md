# Design

## Context

Current State Analysis at `a51b3e7`:

- `Command` (`crates/denon-marantz-proto/src/telnet/command.rs:38`) writes its line with
  `Command::write_line` (`command.rs:210`). 3 public functions map a command line to a setting
  (`query_for_command`, `settings_parts_of_command`, `spec_feature_of_line`). 0 of them group the
  speaker settings, and they match exact text only.
- The speaker commands of the proposal come from 2 variants of `Command`: `SetChannelVolume`
  (`ChannelVolumeCommand`, `crates/denon-marantz-proto/src/channel.rs:123`, 4 variants, all write
  `CV`) and `SetSoundSetting` (`SoundSettingValue`,
  `crates/denon-marantz-proto/src/sound_settings.rs:452`). The speaker preset is
  `SoundSettingValue::SpeakerPreset`, the Dirac filter is `Command::SetDiracFilter`.
- The channel levels of zone 2 and zone 3 (the write arms of `ZoneSettingValue`,
  `crates/denon-marantz-proto/src/zone_settings.rs:171`) write `Z2CV` and `Z3CV`. They are not
  speaker settings of the proposal.
- `is_query_line` (`crates/denon-marantz-proto/src/telnet/query.rs:806`) is true for each line
  that ends with `?`. It is wider than the query form of the proposal.
- `BLOCK_RULES` (`crates/denon-marantz-proto/src/effects.rs:110`) has 5 rules about settings that
  block others. It has `Query` values, not command texts, and holds no speaker list.

## Goals / Non-Goals

**Goals:**

- One place for the three questions, for a command line and for a typed command, with the same
  answer for both.
- No allocation: a program asks for each command that it sends.

**Non-Goals:**

- A rule about what to do with the answer. The library sends these commands as before, and has
  no block check for them.
- A claim about Dirac Live in the speaker list. The list says what a command changes.
- Web interface writes and remote keys. A remote key can change a speaker setting through the
  setup menu; no function can tell that from the key.
- The lines of zone 2 and zone 3.

## Public API

In `denon_marantz_proto::telnet` (in `denon-marantz` as `denon_marantz::proto::telnet`); no
feature flag; no breaking change:

```rust
pub fn changes_speaker_setting(line: &str) -> bool;
pub fn selects_speaker_preset(line: &str) -> bool;
pub fn selects_dirac_slot(line: &str) -> bool;

impl Command<'_> {
    pub fn changes_speaker_setting(&self) -> bool;
    pub fn selects_speaker_preset(&self) -> bool;
    pub fn selects_dirac_slot(&self) -> bool;
}
```

```rust
use denon_marantz_proto::telnet::{Command, changes_speaker_setting};

assert!(changes_speaker_setting("cvfl up"));
assert!(!changes_speaker_setting("CVFL ?"));
assert!(Command::Raw("PSSWR OFF").changes_speaker_setting());
```

## Decisions

**The list is the one a program already uses.** The lines that count, the exceptions and the
query form are in the spec delta. The list came with the request and the owner confirmed it. A
program acts on the list, so a change of the list needs the approval of the maintainers; the
comment at the list says so. Alternative: add more settings (LFE level, front speakers, effect
speakers, delay). Rejected by the owner: a program that uses the list would change what it does.

**Tolerant matching, the safe side.** White space and case do not count, and an unknown text
after the start counts, so a line that a user typed is not missed. A query is only the exact
form (start, for `CV` at most three letters, at most one digit, `?` as the last byte): a line
with a value in front of the `?` could still change the setting on some receiver, so it counts.
`is_query_line` is not used for that reason.

**One line argument.** The function takes the whole line. Alternative: a name and a value as two
arguments. Rejected: other callers have a line, and a caller with two parts can join them.

**The typed methods match on variants and write no text.** `Command::Raw` goes to the line
function. A helper on `SoundSettingValue`, private to the crate, sits next to the texts in
`sound_settings.rs`. Its match has an arm for each setting and each step and no wildcard arm, so
a new setting does not compile without an answer. A unit test writes the line of commands of
each kind, for both brands and the three zones, and compares the answers. The text tables of
the sound setting tests compare each setting with its text. The fuzz target `command_text`
compares the answers for commands with text from a caller. Alternative: write the line into a
buffer and call the line function. Rejected: it allocates or needs a second writer.

**Three functions, not one with a kind.** A Dirac filter slot is not a speaker setting, and a
caller asks each question in a different place. Alternative: one function that returns an enum.
Rejected: the name would be vague, and a line never matches two of them.

**One command for each call.** Line ends inside a text are dropped like other white space, so a
text with two commands is read as one. The docs say to split such a text first. `Command::Raw`
refuses control characters when it is written. Alternative: split at line ends and answer true
if one part counts. Not done: it changes the white space rule of the list.

**The preset and the slot use the same rule.** Both ignore all white space, also inside the name
(`SP PR 1`), and only the bare query (`SPPR ?`, `PSDIRAC ?`) is a query. A value with a `?` after
it counts: a receiver could take it as a command. Alternative: each line that ends with `?` is a
preset query. Rejected by the owner: one rule, on the safe side.

**Place:** a new module `telnet/speaker.rs`, exported from `telnet` next to `is_query_line`.

## Risks / Trade-offs

- [A new command of the library writes one of the starts but the typed method says false] → A
  new sound setting or step needs an arm in the helper to compile. The methods of `Command` end
  with a wildcard arm: the unit test compares typed commands with their lines, and a new command
  of this kind is added to its list.
- [The list differs from what a receiver treats as a speaker setting] → The docs give the list
  as it is and make no claim about a receiver mode.

No parser of receiver input changes: the functions read command lines that the program gives.
The fuzz target `command_text` already covers the functions that read command text from a
caller; it now also calls the three functions and compares each typed answer with the answer for
the written line. No target is added.

Bounds: none. No queue, buffer, wait or retry is added. Each function reads the line once or a
few times and keeps nothing.

## Migration Plan

Verification target: unit tests in `telnet/speaker.rs` (the line lists of the request as
fixtures, typed commands against their lines), the allocation test in
`crates/denon-marantz-proto/tests/allocations.rs` and the fuzz target `command_text`. No fake
receiver and no real receiver: nothing is sent. Built with all feature sets of the project
context.

## Open Questions

None.
