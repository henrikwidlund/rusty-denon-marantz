# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-19
- Reviewer: rusty-denon maintainers
- Change: telnet

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - the workflow of this backfill.
- docs/adr/0002-protocol-crates-have-no-io.md - the line format, the query table and the answer
  tracker have no IO; the connection, timing and policy are in `denon-marantz`.
- docs/adr/0004-one-state-telnet-live-http-fills.md - telnet is the live source of the state;
  `refresh_signal` picks telnet while it is open.
- docs/adr/0007-telnet-pacing-defaults-are-safe-for-several-clients.md - the pacing defaults of this
  change.
- docs/adr/0008-telnet-waits-track-the-answer-to-each-query.md - the answer tracking and the waits
  of this change.
- docs/adr/0009-signal-changes-are-found-by-hints-and-checks.md - the signal hints and checks of
  this change.
- docs/adr/0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md - queries of
  values that a receiver does not offer are left out.
- docs/adr/0011-absent-values-need-proof-and-the-caller-stores-them.md - the three proven misses of
  the optional signal values.
- docs/adr/0012-only-proven-commands-and-read-only-probes.md - the query table, `NSFRN ?` with its
  space, `Ask::Raw` for spec queries only.
- docs/adr/0013-no-work-around-without-proof-of-a-receiver-fault.md - a silent receiver gets a
  warning, not an HTTP fallback.
- docs/adr/0015-setters-return-when-the-line-is-written.md - `telnet_send` returns when the line is
  written.
- docs/adr/0016-all-tcp-goes-through-one-timed-helper.md - the TCP rules of this change.
- docs/adr/0017-connections-come-back-by-themselves.md - the reconnect and keepalive rules of this
  change.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - the decoder copies a line only when it
  spans reads or is not UTF-8.

## Repository-Level ADRs Created

- docs/adr/0007-telnet-pacing-defaults-are-safe-for-several-clients.md - written by this backfill:
  the telnet pacing defaults.
- docs/adr/0008-telnet-waits-track-the-answer-to-each-query.md - written by this backfill: a telnet
  wait tracks the answer to each query.
- docs/adr/0009-signal-changes-are-found-by-hints-and-checks.md - written by this backfill: signal
  hints and the 5 s check.
- docs/adr/0016-all-tcp-goes-through-one-timed-helper.md - written by this backfill: one TCP helper
  with time limits.
- docs/adr/0017-connections-come-back-by-themselves.md - written by this backfill: telnet and HEOS
  connect again by themselves; the change `heos` relies on it.

## Notes

Backfill of existing behavior at `aad53f3`.
