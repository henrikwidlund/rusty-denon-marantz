# ADR Review Manifest

## ADR Review Completed

- Date: 2027-01-01
- Reviewer: rusty-denon maintainers
- Change: sound-mode-name-for

## In-Force ADR Context Reviewed

- docs/adr/0002-protocol-crates-have-no-io.md - the method and the table are in the protocol
  crate and do no IO.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - no command, query or request is
  added; each table pair has proof from receiver answers or a protocol spec.
- docs/adr/0019-a-typed-public-api.md - the method gives the name, so a program does not
  compare texts or keep its own table.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - the method does not allocate; an
  allocation test checks it.
- docs/adr/0021-the-caller-stores-values-between-runs.md - the table is fixed data, not values
  stored between runs; the library still keeps no state between runs.
- docs/adr/0026-fuzz-targets-run-a-second-time-with-seed-inputs.md - the new check of the fuzz
  target `sound_mode_list` needs a marker run that shows the seed inputs reach it.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.
