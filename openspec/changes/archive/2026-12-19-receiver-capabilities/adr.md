# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-19
- Reviewer: rusty-denon maintainers
- Change: receiver-capabilities

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - the workflow of this backfill.
- docs/adr/0002-protocol-crates-have-no-io.md - the generation, ranges, features and probe
  conditions are in the protocol crate; the probe itself runs in `denon-marantz`.
- docs/adr/0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md - the `offers`
  family, `supports`, the ranges and the quick select rule.
- docs/adr/0011-absent-values-need-proof-and-the-caller-stores-them.md - the probe, `absent_after`,
  the values never marked absent and `Info::absent`.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - the probe sends only query texts of
  the table.
- docs/adr/0013-no-work-around-without-proof-of-a-receiver-fault.md - the probe rules for the
  digital codec and lip sync follow it.
- docs/adr/0014-commands-the-receiver-would-ignore-are-refused.md - `setting_status` uses the block
  rules of the controls.
- docs/adr/0019-a-typed-public-api.md - `QuerySet`, `Probe`, `SettingStatus` and `SpecGeneration`
  are typed.
- docs/adr/0021-the-caller-stores-values-between-runs.md - the caller stores `Info`, the absent set
  and the probe result.

## Repository-Level ADRs Created

- docs/adr/0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md - written by
  this backfill.
- docs/adr/0011-absent-values-need-proof-and-the-caller-stores-them.md - written by this backfill.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - written by this backfill.
- docs/adr/0013-no-work-around-without-proof-of-a-receiver-fault.md - written by this backfill; the
  probe rules for the digital codec and lip sync follow it.

## Notes

Backfill of existing behavior at `aad53f3`.
