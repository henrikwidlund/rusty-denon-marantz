# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-20
- Reviewer: rusty-denon maintainers
- Change: telnet-stable-after

## In-Force ADR Context Reviewed

- docs/adr/0007-telnet-pacing-defaults-are-safe-for-several-clients.md - the default is unchanged;
  the field only makes waits longer.
- docs/adr/0013-no-work-around-without-proof-of-a-receiver-fault.md - the field is opt-in and the
  default keeps the behavior; receivers that accept and reset connections are seen after a network
  restart (README "Notes about receivers").
- docs/adr/0017-connections-come-back-by-themselves.md - the task still connects again by itself.

## Repository-Level ADRs Created

- None: no major durable architectural decisions were introduced by this change.
