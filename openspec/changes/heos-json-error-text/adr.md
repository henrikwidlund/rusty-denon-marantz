# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-20
- Reviewer: rusty-denon maintainers
- Change: heos-json-error-text

## In-Force ADR Context Reviewed

- docs/adr/0002-protocol-crates-have-no-io.md - the error text is in the protocol crate, which has
  no `sensitive-logs` feature; the IO crate adds the text in its logs.
- docs/adr/0019-a-typed-public-api.md - the error stays typed and keeps all its fields.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.
