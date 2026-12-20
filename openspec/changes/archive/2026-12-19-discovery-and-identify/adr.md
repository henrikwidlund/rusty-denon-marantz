# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-19
- Reviewer: rusty-denon maintainers
- Change: discovery-and-identify

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - the workflow of this backfill.
- docs/adr/0002-protocol-crates-have-no-io.md - the SSDP and mDNS messages and the XML parsers are
  in the crates with no IO; sockets and HTTP are in `denon-marantz`.
- docs/adr/0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md - identification
  reads `Deviceinfo.xml`; what its lists mean is recorded there.
- docs/adr/0019-a-typed-public-api.md - `Info` and `DiscoveredReceiver` are non-exhaustive with
  `new`; `DiscoveryConfig` starts from `Default` and is checked before anything is sent.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - the description and `Deviceinfo.xml`
  are read with quick-xml; mDNS uses a maintained crate.
- docs/adr/0021-the-caller-stores-values-between-runs.md - `AvrBuilder::known`, `Avr::verify`,
  `Started::info_check` and the stable id.

## Repository-Level ADRs Created

- docs/adr/0019-a-typed-public-api.md - written by this backfill: the typed public API.
- docs/adr/0021-the-caller-stores-values-between-runs.md - written by this backfill: the caller
  stores values between runs.

## Notes

Backfill of existing behavior at `aad53f3`.
