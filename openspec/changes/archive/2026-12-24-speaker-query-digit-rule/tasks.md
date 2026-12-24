# Tasks

The phases do not depend on each other.

## 1. The speaker questions

- [x] 1.1 `changes_speaker_setting` in `crates/denon-marantz-proto/src/telnet/speaker.rs`: a
  query has only a channel code after `CV` and a subwoofer digit after `PSSWL`; rustdoc with
  the `PSSWL 2?` case
- [x] 1.2 `turns_main_zone_on`, `selects_main_source` and the two methods of `Command` with
  the same names in the same file, with rustdoc; export from `telnet`
- [x] 1.3 `Command::changes_speaker_setting` names each command
- [x] 1.4 Module doc: the observed behavior with Dirac Live
- [x] 1.5 Unit tests: a value in front of the `?` as a change; the query of each channel and
  each subwoofer; the lines that turn the main zone on or select its source and that do not;
  each query text of the library for both brands; typed commands against their lines for the
  two main zone questions
- [x] 1.6 Allocation test in `crates/denon-marantz-proto/tests/allocations.rs`: the new
  functions and methods
- [x] 1.7 Fuzz target `fuzz/fuzz_targets/command_text.rs`: remove the three asserts on
  `Command::Raw`; call the five functions for the text; compare the two main zone answers for
  each written line
- [x] 1.8 README: the new functions; `CHANGELOG.md`: the new functions and the query rule
- [x] 1.9 No docs/ARCHITECTURE.md change: no change to how the crates work together
- [x] 1.10 No manual test with a real receiver: nothing is sent

## 2. Repository files

- [x] 2.1 `AGENTS.md`: "Ask First" line about contact with a real receiver; "Never" lines about
  the volume, speaker settings with Dirac Live and the subwoofers; shorter wording of "Working
  with the user" and "General Engineering Rules"
- [x] 2.2 `.github/workflows/ci.yml`: doc build with warnings as errors in the feature loop;
  remove the step for `telnet,heos`; the same in `CONTRIBUTING.md` and `openspec/config.yaml`
- [x] 2.3 `.github/workflows/openspec-version.yml`: no branch filter for pull requests

## 3. Checks

- [x] 3.1 The verification lines of the project context pass

## Workflow follow-up

- Pull request #35, merged to `main` as `47e9485`; archived after the merge.
