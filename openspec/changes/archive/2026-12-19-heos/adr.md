# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-19
- Reviewer: rusty-denon maintainers
- Change: heos

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - the workflow of this backfill.
- docs/adr/0002-protocol-crates-have-no-io.md - `denon-marantz-heos-proto` builds and parses
  the lines; `denon-marantz-heos` does the IO.
- docs/adr/0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md - an `Avr`
  opens HEOS only on a receiver whose `CommApiVers` is 0301 or higher.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - the HEOS commands come from the
  HEOS CLI specification 1.16 and 1.17, which counts as proof.
- docs/adr/0013-no-work-around-without-proof-of-a-receiver-fault.md - the IPv6 host name case is
  documented, not fixed by a guess.
- docs/adr/0016-all-tcp-goes-through-one-timed-helper.md - the HEOS connects, writes and the
  close on shutdown use the shared TCP helper.
- docs/adr/0017-connections-come-back-by-themselves.md - the HEOS client connects again with
  growing waits, and the start tries a failed first connect again.
- docs/adr/0019-a-typed-public-api.md - typed commands, events and configs that start from
  `Default`.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - serde_json parses the HEOS JSON;
  the event path has allocation tests.

## Repository-Level ADRs Created

- docs/adr/0018-heos-is-an-optional-part-opened-in-the-background.md - written by this backfill:
  HEOS is its own crates and an optional feature; an `Avr` opens the player of its receiver in
  the background, and volume and mute stay on telnet and HTTP.

## Notes

The busy retry (`9b32010`) is a requirement of `heos-client`, not an ADR. The match by address,
then serial number, is part of ADR 0018.
