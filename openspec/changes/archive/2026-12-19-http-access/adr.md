# ADR Review Manifest

## ADR Review Completed

- Date: 2026-12-19
- Reviewer: rusty-denon maintainers
- Change: http-access

## In-Force ADR Context Reviewed

- docs/adr/0001-adopt-openspec.md - the workflow of this backfill.
- docs/adr/0002-protocol-crates-have-no-io.md - the `AppCommand`, status page and web interface
  parsers are in the crate with no IO; the HTTP client is in `denon-marantz`.
- docs/adr/0004-one-state-telnet-live-http-fills.md - HTTP fills what telnet does not report, sends
  commands when telnet is not open, and skips reads that would undo telnet values.
- docs/adr/0005-ir-keys-over-telnet-instead-of-http.md - functions without a telnet command go as
  remote keys on telnet while it is open.
- docs/adr/0006-start-returns-after-one-http-read.md - the start uses the reads of this change; when
  it reads them is recorded there.
- docs/adr/0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md - the listed
  queries decide what `AppCommand0300.xml` is asked.
- docs/adr/0013-no-work-around-without-proof-of-a-receiver-fault.md - items of `AppCommand0300`
  answers are matched by name only because a receiver showed the fault; no TLS changes for guessed
  faults.
- docs/adr/0015-setters-return-when-the-line-is-written.md - an HTTP command returns when the
  request is answered.
- docs/adr/0016-all-tcp-goes-through-one-timed-helper.md - HTTP keeps the hyper connector with its
  own time limits.
- docs/adr/0019-a-typed-public-api.md - typed errors, `PageStatus`, `MissingSources`, configs from
  `Default` that are checked.
- docs/adr/0020-low-allocations-with-maintained-parsers.md - the XML pages are read with quick-xml.
- docs/adr/0021-the-caller-stores-values-between-runs.md - `MissingSources` and the web interface
  port are stored by the caller.

## Repository-Level ADRs Created

- docs/adr/0004-one-state-telnet-live-http-fills.md - written by this backfill: one state; telnet is
  the live source, HTTP fills what telnet does not report.
- docs/adr/0005-ir-keys-over-telnet-instead-of-http.md - written by this backfill: while telnet is
  open, a function with no telnet command is sent as a remote key over telnet.

## Notes

Backfill of existing behavior at `aad53f3`.
