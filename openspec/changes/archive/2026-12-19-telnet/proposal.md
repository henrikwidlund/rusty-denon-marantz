# Proposal

## Why

Telnet is the live source of the state: the receiver sends each change as a line, and commands go
out the same way. The connection is shared with other clients, some receivers do not send all
signal changes (docs/ARCHITECTURE.md "Signal hints and checks"), and a receiver can stop answering
(`aad53f3`). This change records how the library reads and writes telnet lines, keeps the
connection, paces and tracks its queries, follows the signal, and opens and closes TCP
connections today, so that later changes can be checked against it.

## What Changes

Backfill of existing behavior, measured at `aad53f3`. No code changes.

- The telnet line format: the decoder, events, command lines, the query table and its groups, the
  lists and the answer forms.
- The connection: connect, status, keep-alive, reconnect, events, the power-on hold, the settings
  check and the log lines.
- The queue: commands before queries, the pacing, which queries are sent, the answer to each
  written query, and the calls that wait for answers.
- The signal: hints, checks, the three optional signal values that can be absent, BT.2020 after a
  change, and `refresh_signal` and `refresh_signal_pages`.
- The TCP rules that telnet, HEOS and the tuner probe share: time limits, socket options, the
  graceful close and the drop.

## Capabilities

### New Capabilities

- `telnet-protocol`: telnet lines without IO: decoder, events, command lines, queries, groups,
  lists and answers.
- `telnet-connection`: the telnet connection of an `Avr`: connect, status, keep-alive,
  reconnect, events, power-on hold and close.
- `telnet-queries-and-pacing`: the order and pace of commands and queries, the answer tracking,
  and the calls that ask and wait.
- `signal-tracking`: signal hints and checks, absent signal values, BT.2020 after a change, and
  the calls that read the signal again.
- `tcp-connections`: the shared rules of the TCP connections of telnet, HEOS and the tuner probe.

### Modified Capabilities

None.

## Impact

- Protocols: telnet lines on port 23 as the Denon and Marantz telnet protocol specifications
  define them; each query text of a brand has proof as ADR 0012 describes. The signal check
  queries apply to receivers with `CommApiVers` 0301 or higher; older receivers get hints only.
  A receiver that does not have a value does not answer its query; the query then counts as not
  answered, and for HDR, the FRL rate and the extended colorimetry the value is marked absent
  after three proven misses.
- HTTP: `refresh_signal` and `refresh_signal_pages` read `AppCommand0300.xml` and the signal pages
  of the web interface when telnet is closed, or on request.
- Feature flags: `telnet` for the connection and its calls; `http` for the signal pages; `heos`
  for the HEOS connection, which uses the same TCP rules.
- Dependencies: tokio (MIT), socket2 and thiserror (MIT OR Apache-2.0) in `denon-marantz-shared`.
  No new dependencies.
