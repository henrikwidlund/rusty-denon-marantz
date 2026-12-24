# Proposal

## Why

A program asks `changes_speaker_setting` before it sends a command text from a user. A text
with one digit in front of the `?`, such as `PSBSC 8?` or `CVFL 5?`, counts as a query today,
so the program sends it with no check. What a receiver does with such a text is not known, so
it must count as a change. The same holds for a step with a `?` after it, such as `CVC UP?`.
Programs also keep their own copy of the rule for the texts that turn the main zone on, and they
have no rule for a source select, which can turn the main zone on too. Three smaller gaps in the
same module and in the project checks let an error pass without a failing check.

## What Changes

- `telnet::changes_speaker_setting`: a query is one of the starts and `?`, with only a known
  name between them: the code of a `Channel` after `CV` (`CVFL ?`, `CVSW2 ?`) and the digit of
  a `Subwoofer` after `PSSWL` (`PSSWL2 ?`). `PSBSC 8?`, `PSDIL 5?`, `PSCLV 5?`, `PSFH:1?`,
  `PSSB:1?`, `CVFL 5?`, `CVC UP?`, `CV1?`, `PSSWL 5?` and the query of a channel that the
  library does not know now count as a change. White space does not count, so `PSSWL 2?` and
  `CVSW 2?` still read as queries.
- New function `telnet::turns_main_zone_on(line) -> bool`: true for a line that starts with
  `PWON` or `ZMON`. New method `Command::turns_main_zone_on(zone)` for a typed command.
- New function `telnet::selects_main_source(line) -> bool`: true for a line that starts with
  `SI`, unless the rest is `?`. New method `Command::selects_main_source(zone)`.
- `Command::changes_speaker_setting` names each command in its match, so a new command does not
  compile without an answer.
- A test asks the five functions for each query text of the library, for both brands: none
  counts.
- The module doc says why the questions exist (the observed behavior with Dirac Live).
- Fuzz target `command_text`: three asserts that compare a function with itself are removed;
  the two main zone questions are compared for each written line.
- `AGENTS.md`: safety rules for a real receiver (ask first; volume; speaker settings and
  subwoofers with Dirac Live), and shorter wording of two sections.
- CI builds the docs of `denon-marantz` for each feature set with warnings as errors. The
  single step for `telnet,heos` goes away: the loop has that set.
- The workflow `openspec-version.yml` runs for a pull request to any branch.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `telnet-protocol`: the query form in "A command line tells if it changes a speaker setting"
  is narrower; three new requirements for the main zone questions.
- `crate-layout-and-features`: "Each feature set builds alone" also asks for docs without
  warnings.

## Impact

- Code: `crates/denon-marantz-proto/src/telnet/speaker.rs` and `telnet/mod.rs`;
  `crates/denon-marantz-proto/tests/allocations.rs`; `fuzz/fuzz_targets/command_text.rs`.
  Docs: `CHANGELOG.md`, README, `AGENTS.md`, `CONTRIBUTING.md`, `openspec/config.yaml`.
  CI: `.github/workflows/ci.yml`, `.github/workflows/openspec-version.yml`.
- Protocols: telnet command lines, only as text to compare. No command, query or request is
  added, and nothing more is sent. So no proof under ADR 0012 is needed. `PWON`, `ZMON` and
  `SI` are the texts that the library already writes for `Command::DevicePowerOn`,
  `Command::PowerOn` and `Command::SelectSource`.
- Receivers: all, both brands. The answer depends only on the text of the line.
- Breaking: `changes_speaker_setting` gives `true` where it gave `false` for a text with a `?`
  at the end and a digit or letters in front of it that are no known name: one digit after a
  name without a digit, a digit that no name has (`PSSWL 5?`, `CVSW1?`), and up to three letters
  after `CV` that are no channel code (`CVC UP?`). The crates are not on crates.io.
- Dependencies: none.
