# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-19
- Reviewer: rusty-denon maintainers
- Change: controls

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - the workflow of this backfill.
- docs/adr/0004-one-state-telnet-live-http-fills.md - every setter sends through `Avr::send`, on
  telnet while it is open, else over HTTP.
- docs/adr/0005-ir-keys-over-telnet-instead-of-http.md - remote keys without a telnet command are
  sent as IR key codes.
- docs/adr/0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md - the setters
  keep to the listed ranges; the preset form uses the spec generation.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - each command text has proof; the
  tuner probe sends only read queries.
- docs/adr/0014-commands-the-receiver-would-ignore-are-refused.md - the tone control, Audyssey,
  Dirac Live and Auro checks.
- docs/adr/0015-setters-return-when-the-line-is-written.md - every setter returns when the command
  is written.
- docs/adr/0019-a-typed-public-api.md - typed controls and typed errors.

## Repository-Level ADRs Created

- docs/adr/0014-commands-the-receiver-would-ignore-are-refused.md - written by this backfill.
- docs/adr/0015-setters-return-when-the-line-is-written.md - written by this backfill.

## Notes

Backfill of existing behavior at `aad53f3`.
