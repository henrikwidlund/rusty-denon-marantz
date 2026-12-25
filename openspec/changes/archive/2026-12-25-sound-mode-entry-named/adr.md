# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-25
- Reviewer: rusty-denon maintainers
- Change: sound-mode-entry-named

## In-Force ADR Context Reviewed

- docs/adr/0002-protocol-crates-have-no-io.md - the method is in the protocol crate and does no
  IO.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - no command, query or request is
  added.
- docs/adr/0019-a-typed-public-api.md - the method gives the typed entry, so a program does not
  compare texts itself.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - the method does not allocate; an
  allocation test checks it.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.
