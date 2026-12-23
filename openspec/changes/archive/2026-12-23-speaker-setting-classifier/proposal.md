# Proposal

## Why

A program can want to treat the commands that change a speaker setting in its own way, for
example hold them back or ask the user first. The same holds for the commands that select a
speaker preset or a Dirac Live filter slot. Today such a program keeps its own list of command
texts, and it turns each typed `Command` back into text to check it. The list repeats knowledge
of the library about command texts, and it can drift from the texts that the library writes.

## What Changes

- New function `telnet::changes_speaker_setting(line) -> bool` in `denon-marantz-proto`: tells if
  a command line changes a speaker setting. The lines that count are the channel levels (`CV`,
  with `CVZRL`), the subwoofer levels and the subwoofer level adjust (`PSSWL`), the center level
  (`PSCLV`), the front height output (`PSFH:`), the surround back mode (`PSSB:`), bass sync
  (`PSBSC`), the dialog level and the dialog level adjust (`PSDIL`), and the subwoofers off
  (`PSSWR OFF`). The tactile transducer channel (`CVTTR`), `CVSW ON` and queries do not count.
- New function `telnet::selects_speaker_preset(line) -> bool`: tells if a line selects a speaker
  preset (`SPPR` with a value, or with no text after it).
- New function `telnet::selects_dirac_slot(line) -> bool`: tells if a line selects a Dirac Live
  filter slot (`PSDIRAC` with a value other than `OFF`, or with no text after it).
- New methods `Command::changes_speaker_setting`, `Command::selects_speaker_preset` and
  `Command::selects_dirac_slot`: the same answers for a typed command, with no text written.
- The functions only tell. What a program does with the answer is its own choice. The library
  sends these commands as before.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `telnet-protocol`: four new requirements, one for each of the three questions about a command
  line and one for the typed commands.

## Impact

- Code: `crates/denon-marantz-proto/src/telnet/speaker.rs` (new), `telnet/mod.rs` and
  `sound_settings.rs`; `crates/denon-marantz-proto/tests/allocations.rs`;
  `fuzz/fuzz_targets/command_text.rs`. Docs: `CHANGELOG.md`,
  README.
- Protocols: telnet command lines, only as text to compare. No command, query or request is
  added, and nothing more is sent. So no proof under ADR 0012 is needed. The texts `CV`,
  `PSSWL`, `PSCLV`, `PSFH:`, `PSSB:`, `PSBSC`, `PSDIL`, `PSSWR`, `SPPR` and `PSDIRAC` are the
  ones that the library already writes for its typed commands.
- Receivers: all, both brands. The answer depends only on the text of the line, not on what a
  receiver has. A receiver without a setting ignores its command; the functions still answer for
  the text.
- Dependencies: none.
