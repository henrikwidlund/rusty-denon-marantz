# Design

## Context

Current State Analysis at `8307022`:

- `is_query_rest` (`crates/denon-marantz-proto/src/telnet/speaker.rs:41`) takes at most one
  digit in front of the `?` for each of the 7 command starts (`CV` and the 6 of
  `SPEAKER_STARTS`, `speaker.rs:15`). Only 2 kinds of names have a digit: `PSSWL2` to `PSSWL4`
  and `CVSW2` to `CVSW4` (`crates/denon-marantz-proto/src/channel.rs:10`, `channel.rs:47`).
- The rustdoc of `changes_speaker_setting` and the living spec `telnet-protocol` say that a
  line with a value in front of the `?` is no query. `PSBSC 8?` has a value and gives `false`.
- The 3 methods of `Command` in `speaker.rs` end with a wildcard arm (`speaker.rs:136`, `:148`,
  `:160`). `SoundSettingValue::changes_speaker_setting`
  (`crates/denon-marantz-proto/src/sound_settings.rs:629`) has an arm for each setting.
- `is_query_rest` also takes at most 3 letters after `CV`, so `CVC UP?` (`CUP` in front of the
  `?`) gives `false`. `Channel` has 34 codes of 1 to 3 characters.
- `Command` (`crates/denon-marantz-proto/src/telnet/command.rs:38`) writes `ZMON` for
  `PowerOn` in the main zone, `Z2ON` and `Z3ON` in the other zones, and `PWON` for
  `DevicePowerOn`. `SelectSource` writes `SI` and the source in the main zone, `Z2` or `Z3` and
  the source in the other zones. No function tells if a line turns the main zone on or selects
  its source.
- The fuzz target `fuzz/fuzz_targets/command_text.rs` has 3 asserts that compare
  `Command::Raw(text)` methods with the line functions that these methods call.
- CI builds the docs with warnings as errors for 2 feature sets: all features, and
  `telnet,heos`. The loop over the 11 feature sets has no doc build. All 11 sets build their
  docs without a warning at this commit.

## Goals / Non-Goals

**Goals:**

- A text with a value in front of the `?` never counts as a query.
- One place for the two main zone questions, next to the other three.

**Non-Goals:**

- A rule about what a program does with an answer.
- Other commands that can turn the main zone on as a side effect (a remote key).
- A claim that a source select turns the main zone on. `selects_main_source` tells what the
  text is; when the zone turns on depends on the receiver.
- A full list of commands in the other methods of `Command`.

## Public API

In `denon_marantz_proto::telnet`; no feature flag:

```rust
pub fn turns_main_zone_on(line: &str) -> bool;
pub fn selects_main_source(line: &str) -> bool;

impl Command<'_> {
    pub fn turns_main_zone_on(&self, zone: Zone) -> bool;
    pub fn selects_main_source(&self, zone: Zone) -> bool;
}
```

```rust
use denon_marantz_proto::Zone;
use denon_marantz_proto::telnet::{
    Command, changes_speaker_setting, selects_main_source, turns_main_zone_on,
};

assert!(changes_speaker_setting("PSBSC 8?"));
assert!(changes_speaker_setting("CVC UP?"));
assert!(!changes_speaker_setting("PSSWL2 ?"));
assert!(turns_main_zone_on("zm on"));
assert!(selects_main_source("SITV"));
assert!(!selects_main_source("SI?"));
assert!(!Command::PowerOn.turns_main_zone_on(Zone::Zone2));
```

`changes_speaker_setting` keeps its signature. Its answer changes for a line with a `?` at the
end and a text in front of it that is no known name; the proposal lists the cases.

## Decisions

**A query has only known names.** A query is the start and `?`. `CV` can have the code of a
`Channel` between them, and `PSSWL` the digit of a `Subwoofer`. The codes come from the two
enums, so the rule has no list of its own. Alternative: a shape (at most three letters, one
digit). Rejected: a value can have the same shape as a name. `CVC UP?` has three letters in
front of the `?`, and `CVFL 5?` has a digit. The cost: the query of a channel that the library
does not know counts as a change. That is the safe side.

**`PSSWL 2?` and `CVSW 2?` stay queries.** White space does not count in any of the functions,
so these lines are the same text as `PSSWL2 ?` and `CVSW2 ?`. The rustdoc and the spec say so.
Alternative: let white space in front of the digit count. Rejected: it gives the functions two
white space rules, and `PSSWL2 ?` is a known query.

**The typed main zone methods take the zone.** `Command::PowerOn` writes `ZMON` and
`Command::SelectSource` writes `SI` only for the main zone. The other three methods give one
answer for all zones; these two cannot. Alternative:
no argument, and `PowerOn` always counts. Rejected: the answer would differ from the answer for
the written line in zone 2 and zone 3.

**The main zone question matches the start.** `PWON` or `ZMON` at the start counts, also with
text after it (`ZMON?`): the safe side, as for the other questions. `ZMOFF`, `PWSTANDBY`,
`PW?`, `ZM?`, `Z2ON` and `ZMFAVORITE1` do not count.

**The source select is a question of its own.** `selects_main_source` is true for a line that
starts with `SI`, unless the rest is `?`. A source select can turn the main zone on, but not
each one does, so `turns_main_zone_on` stays a fact about `PWON` and `ZMON`. A program that
wants both asks both. `Command::SelectSource` with the text `?` writes the query `SI?`, so the
typed method does not count it. Alternative: `turns_main_zone_on` is also true for `SI`. Rejected
by the owner: the name would say more than is known.

**All commands are named in one match.** `Command::changes_speaker_setting` has no wildcard
arm. The preset, slot, main zone and source methods keep theirs: each of them is true for one
or two commands, and the test that compares typed commands with their lines covers them.

**The reason goes into the module doc as an observed fact.** The doc says what was seen on a
receiver with Dirac Live. It gives no rule: what a program does stays its own choice.

**Docs for each feature set.** The doc build moves into the loop over the feature sets. The
step for `telnet,heos` is removed, since the loop has that set. Alternative: keep both.
Rejected: the same build would run twice.

## Risks / Trade-offs

- [A program relied on `CV1?` or `PSBSC 8?` as a query] → No query of the library has this
  form; a test checks each query text of the library against the five functions.
- [The query of a channel that the library does not know counts as a change] → The rustdoc
  says so. A new channel code in `Channel` is a query at once; a test checks each code.
- [More CI time: 11 doc builds of one crate] → The dependencies are built once; each run only
  documents `denon-marantz`.

No parser of receiver input changes: the functions read command lines that the program gives.
The fuzz target `command_text` covers them; it now also compares the two main zone answers of
each command with the answers for its line. No target is added.

Bounds: none. No queue, buffer, wait or retry is added.

## Migration Plan

Verification target: unit tests in `telnet/speaker.rs`, the allocation test in
`crates/denon-marantz-proto/tests/allocations.rs` and the fuzz target `command_text`. No fake
receiver and no real receiver: nothing is sent. Built with all feature sets of the project
context.

## Open Questions

None.
