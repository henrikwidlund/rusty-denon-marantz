# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-20
- Reviewer: rusty-denon maintainers
- Change: telnet-connect-ends-reconnect-wait

## In-Force ADR Context Reviewed

- docs/adr/0007-telnet-pacing-defaults-are-safe-for-several-clients.md - the waits stay safe: no
  try before `reconnect_min`, and the backoff goes on after a failed try.
- docs/adr/0017-connections-come-back-by-themselves.md - the task still connects again by itself;
  the call only ends a wait.
- docs/adr/0019-a-typed-public-api.md - no new method; the existing call covers the intent.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.
