# ADR 0026 — Fuzz targets run a second time with seed inputs from a script

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-30                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | commits `9d0c8cb`, `f34e1a2`; files `.github/workflows/fuzz.yml`, `scripts/fuzz-seeds.sh`, `fuzz/fuzz_targets/`, `CONTRIBUTING.md` ("Fuzzing") |

## Context

The weekly fuzz workflow runs each target for 60 seconds and stores no inputs between runs. A
fuzz target has checks for parsed values, for example "a source name is never empty". Such a
check runs only when the fuzzer makes an input that the parser accepts in full.

Runs of 60 seconds with no inputs and temporary markers at the checks showed on 2026-12-29 that
11 of the 13 targets other than `telnet_stream` never reached most of these checks: no XML page
with values, no list with its end line, no HEOS event. `telnet_stream` made no line above the
line limit of 8192 bytes, also not with larger inputs (`-max_len=16384 -len_control=0`),
because a long input from the fuzzer holds many line ends. A marker run with seed inputs alone
reached the checks.

A seed input can also miss its check without a sign: the fuzz target `appcommand_response` had
its commands in another order than the captured answers, so its seed inputs gave no values to
most checks.

## Decision

**The fuzz workflow runs all targets with no inputs, and then runs the targets with seed inputs
a second time**, with the inputs of the first run and the seed inputs.

**`scripts/fuzz-seeds.sh` is the one place that makes the seed inputs.** It writes them from the
test data of the crates (`tests/data`) and from short inputs in the script, and prints the
targets that got seed inputs. The workflow calls it, and a developer calls it for a local run.
The seed inputs are not committed (`fuzz/corpus` is ignored).

**A new check in a fuzz target needs proof that the seed inputs reach it:** a temporary `panic!`
at the check, and a run with the seed inputs alone that must fail (`CONTRIBUTING.md`,
"Fuzzing").

Reasons:

- The first run stays, because a run that starts with a long seed input makes far fewer inputs
  (measured for `telnet_stream`: about 4 times fewer runs for each second, and lower coverage).
- The seed inputs come from the test data, so a new capture in the test data also becomes a
  seed input, and no second copy of the captures exists.
- A script, not shell lines in the workflow, so that a local run and the proof run use the same
  seed inputs as CI.

Rejected:

- No seed inputs (plain runs only, or longer inputs by fuzzer options): the marker runs showed
  that the checks do not run.
- A fuzzer dictionary: not measured here. The seed inputs reached the checks, so it was not
  needed.
- A stored corpus between workflow runs: each run then depends on a cache, and a check can pass
  on CI and fail to run after the cache is lost.

This ADR decides for this repository only. A choice about seed inputs in another repository
does not apply here.

## Consequences

- A change of the input layout of a target (for example its first bytes) needs the same change
  in `scripts/fuzz-seeds.sh`, and a new proof run for one check of the target. No check
  enforces this; reviews do.
- A new target with checks for parsed values is added to the script.
- The weekly workflow takes about twice as many runs of 60 seconds.
- Checks that the seed inputs still do not reach are a known gap, not a fault of this decision:
  they need their own seed input when someone wants them covered.
