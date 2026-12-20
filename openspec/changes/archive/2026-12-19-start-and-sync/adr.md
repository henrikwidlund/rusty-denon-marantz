# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-19
- Reviewer: rusty-denon maintainers
- Change: start-and-sync

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - the workflow of this backfill.
- docs/adr/0004-one-state-telnet-live-http-fills.md - HTTP reads fill what telnet does not give or
  gives slowly; the caller does not have to pick the way.
- docs/adr/0006-start-returns-after-one-http-read.md - the start order of this change.
- docs/adr/0007-telnet-pacing-defaults-are-safe-for-several-clients.md - the start queries keep the
  telnet pacing.
- docs/adr/0008-telnet-waits-track-the-answer-to-each-query.md - `all_synced` waits for the answer
  to each start query.
- docs/adr/0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md - the start asks
  only offered queries and listed `AppCommand` requests.
- docs/adr/0017-connections-come-back-by-themselves.md - a failed first telnet connect of the start
  is not tried again; the start tries a failed HEOS connect again.
- docs/adr/0018-heos-is-an-optional-part-opened-in-the-background.md - no wait of the start waits
  for HEOS.
- docs/adr/0021-the-caller-stores-values-between-runs.md - the start checks stored values before the
  pages.

## Repository-Level ADRs Created

- docs/adr/0006-start-returns-after-one-http-read.md - written by this backfill: the start returns
  after the HTTP read of the zones and the telnet connect, if any, and fills the rest in the
  background.

## Notes

Backfill of existing behavior at `aad53f3`.
