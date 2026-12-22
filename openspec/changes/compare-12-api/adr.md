# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-22
- Reviewer: rusty-denon maintainers
- Change: compare-12-api

## In-Force ADR Context Reviewed

- docs/adr/0002-protocol-crates-have-no-io.md - `comm_api_number` and `NowPlaying::has_text` are
  in the protocol crates and do no IO.
- docs/adr/0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md - the spec
  generation still comes from `CommApiVers` and the brand; the number follows the same rule.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - no command, query or request is
  added.
- docs/adr/0019-a-typed-public-api.md - the number is a `u16` and the helpers are typed; a text
  that is not a number gives `None`, with no panic.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - the new functions do not allocate.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.
