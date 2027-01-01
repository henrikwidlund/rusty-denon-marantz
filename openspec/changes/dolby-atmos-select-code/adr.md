# ADR Review Manifest

## ADR Review Completed

- Date: 2027-01-01
- Reviewer: rusty-denon maintainers
- Change: dolby-atmos-select-code

## In-Force ADR Context Reviewed

- docs/adr/0002-protocol-crates-have-no-io.md - the table and the match rule are in the
  protocol crate and do no IO.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - `MSDOLBY DIGITAL` is already
  sent. The Denon protocol specs list `MSDOLBY ATMOS` as an answer to it; an A10H capture does
  not prove that it selects Dolby Atmos; the device test of task 2.2 does. No probe is added.
- docs/adr/0019-a-typed-public-api.md - the entry gives its code, so a program does not keep
  its own code for `Dolby Atmos`.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - no new allocation; the allocation
  test of `entry_for` and `name_for` stays.
- docs/adr/0026-fuzz-targets-run-a-second-time-with-seed-inputs.md - the changed check of the
  fuzz target `sound_mode_list` needs a marker run that shows the seed inputs reach it.

## Repository-Level ADRs Created

- None: the mark is a detail of one table, recorded in this change's design.
