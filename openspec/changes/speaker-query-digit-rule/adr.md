# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-24
- Reviewer: rusty-denon maintainers
- Change: speaker-query-digit-rule

## In-Force ADR Context Reviewed

- docs/adr/0002-protocol-crates-have-no-io.md - the functions are in the protocol crate and do
  no IO.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - no command, query or request is
  added, and nothing more is sent.
- docs/adr/0019-a-typed-public-api.md - the typed command answers the main zone question, so a
  program does not turn a command into text.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - the functions do not allocate; an
  allocation test checks it.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.
