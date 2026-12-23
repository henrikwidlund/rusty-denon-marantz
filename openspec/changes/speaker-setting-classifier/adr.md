# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-23
- Reviewer: rusty-denon maintainers
- Change: speaker-setting-classifier

## In-Force ADR Context Reviewed

- docs/adr/0002-protocol-crates-have-no-io.md - the functions are in the protocol crate and do
  no IO.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - no command, query or request is
  added, and nothing more is sent.
- docs/adr/0014-commands-the-receiver-would-ignore-are-refused.md - no setter refuses a command
  because of these functions; the policy stays with the program.
- docs/adr/0019-a-typed-public-api.md - the typed commands answer the same questions as the
  lines, so a program does not turn a command into text.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - the functions do not allocate; an
  allocation test checks it.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.
