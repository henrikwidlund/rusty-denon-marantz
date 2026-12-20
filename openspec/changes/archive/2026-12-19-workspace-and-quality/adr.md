# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-19
- Reviewer: rusty-denon maintainers
- Change: workspace-and-quality

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - the workflow of this backfill.
- docs/adr/0016-all-tcp-goes-through-one-timed-helper.md - the clippy rules that block direct
  TCP calls belong to it.
- docs/adr/0018-heos-is-an-optional-part-opened-in-the-background.md - the `heos` feature and
  the two HEOS crates.
- docs/adr/0019-a-typed-public-api.md - typed errors, named config rules and configs that start
  from `Default`.

## Repository-Level ADRs Created

- docs/adr/0002-protocol-crates-have-no-io.md - written by this backfill: the protocol crates
  parse and build messages; the tokio crates own sockets, timing and policy.
- docs/adr/0003-license-mit-only.md - written by this backfill: the crates are licensed MIT only.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - written by this backfill: low
  allocations, not zero, with maintained parsers for XML, HTTP and JSON.

## Notes

The feature sets that CI checks, the config checks up front and the overflow-safe deadlines are
requirements of `crate-layout-and-features` and `errors-and-config-checks`, not ADRs. ADR 0018
is created with the change `heos`.
