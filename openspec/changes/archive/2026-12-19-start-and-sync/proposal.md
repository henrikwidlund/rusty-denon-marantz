# Proposal

## Why

A program that controls a receiver needs the state before it can show anything or send a command,
and the telnet queries take a few seconds (doc of `Started::all_synced`). `Avr::start` returns after
the HTTP read of the zones and the telnet connect, if any, and fills the rest in the background.
This change records what the start reads, in which order, what its waits and its report give, and
how it is stopped today, so that later changes can be checked against it.

## What Changes

Backfill of existing behavior, measured at `aad53f3`. No code changes.

- `Avr::start` and `Avr::start_with` with `StartOptions`: the zones over HTTP, then telnet, then
  return.
- The background order: the check of stored values, the video page, `AppCommand0300.xml` in up to
  two requests, the availability pages, the channels page only when needed; the first telnet queries
  and the signal queries that HTTP did not answer.
- The settings over `AppCommand0300.xml` while telnet is not connected.
- `Started::basic_synced`, `Started::all_synced`, `Started::info_check`, `Started::stop`,
  `StartStopper` and `StartReport`.
- `AvrBuilder::background_pause`.

## Capabilities

### New Capabilities

- `start`: the fast start, its background reads and their order, the waits, the report and the
  stop.

### Modified Capabilities

None.

## Impact

- Protocols: HTTP (`AppCommand.xml` or the status pages for the zones, `AppCommand0300.xml`, the
  web interface pages) and telnet lines on port 23, as the telnet-protocol,
  appcommand-and-status-pages and web-interface capabilities describe them. The first telnet
  list and the telnet signal queries after the pages apply to receivers that are read with
  `AppCommand`; a receiver read with the status pages gets the power query and the configured
  groups. The settings over `AppCommand0300.xml` apply to receivers that list version 2 of
  `GetSurroundParameter`.
- Feature flags: `http` for the start; `telnet` for the telnet part and the telnet wait of
  `all_synced`; `heos` for the HEOS part of the report.
- No new dependencies.
