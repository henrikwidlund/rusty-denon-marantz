# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-19
- Reviewer: rusty-denon maintainers
- Change: receiver-state

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - the workflow of this backfill.
- docs/adr/0002-protocol-crates-have-no-io.md - the state and its parsers are in the protocol crate
  with no IO; the change channel is in `denon-marantz`.
- docs/adr/0004-one-state-telnet-live-http-fills.md - one state; telnet keeps it live and HTTP fills
  what telnet does not send.
- docs/adr/0015-setters-return-when-the-line-is-written.md - `State::apply_command` and
  `Avr::toggle_from` serve callers that keep sent commands in a copy of the state.
- docs/adr/0019-a-typed-public-api.md - `Setting` and `Change` are typed and non-exhaustive;
  `ZoneState` and `DeviceState` are typed.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - a `Change` has no allocation; state
  updates are on a hot path.

## Repository-Level ADRs Created

- None: the ADRs above are written by other changes of this backfill; ADR 0015 by the change
  `controls`.

## Notes

Backfill of existing behavior at `aad53f3`.
