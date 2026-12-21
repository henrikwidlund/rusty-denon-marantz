# ADR 0017 — Telnet and HEOS connect again by themselves with growing waits; TCP keepalive finds a lost receiver

|                |                                                                  |
| -------------- | ---------------------------------------------------------------- |
| **Status**     | Accepted                                                         |
| **Supersedes** | — (none)                                                         |
| **Date**       | 2026-12-19                                                       |
| **Deciders**   | rusty-denon maintainers                                          |
| **Related**    | changes `telnet`, `heos`; commits `53cc29f`, `1f37e93` (PR #1), `8f525fe`, `1a6f3e2`, `e4b87aa`, `7b41d64`, `6715009` |

## Context

A receiver restarts, loses power, or drops a connection, and the network of the caller can drop
too. Older receivers allow one telnet connection, so another client can take it away (doc of
`Avr::telnet_connect`). A program that controls a receiver runs for days and must come back
without help (reconstructed; not written down at the time).

Before `8f525fe` only the keep-alive query found a receiver that was gone without a close: a query
after 30 s without data, and the loss after 30 s more. Before `1a6f3e2`, a caller whose first HEOS
connect of the start failed had to write its own retries.

## Decision

**Telnet and HEOS connect again by themselves** (`53cc29f` for telnet, `1f37e93` for HEOS). After a
loss the task waits `reconnect_min`, then doubles the wait after each failed try, up to
`reconnect_max`: 0.5 s to 30 s for telnet (`TelnetConfig`), 1 s to 600 s for HEOS (`HeosConfig`).
Telnet waits before the first try: an older receiver needs a moment to free its one telnet
connection, and a receiver that closes each connection at once must not be asked again and again
without a pause (doc of the telnet `reconnect`, `7b41d64`). A telnet call during the wait fails at
once with `Error::NotConnected`, because it would be sent late, after the connect (`6715009`); the
telnet-connection capability lists the exceptions. Each new telnet connection reads the state again.

**TCP keepalive finds a lost receiver** (`8f525fe`). The first probe after 10 s without traffic,
then every 5 s, a failure after 3 probes; on Linux and Android also a send time limit of 25 s
while sent data waits. A lost receiver is often found in about 25 s. Otherwise the keep-alive query
finds it.

**The start tries a failed first HEOS connect again** (`1a6f3e2`, `e4b87aa`), with waits of 1, 2,
5, 10 and 30 s; the last one repeats. In the first 3 s, a receiver that cannot be reached or a host
name that is not resolved is tried again every 50 ms. `AvrBuilder::heos_retry` sets the waits or
turns the tries off. Only the connect of the start is tried again. While the status is `Failed` and
the start tries again, `Avr::heos_next_try` gives the time of the next try.

**A failed first `telnet_connect` is an error, and nothing keeps trying** (doc of
`Avr::telnet_connect`). The caller decides.

Alternatives considered:

- **The caller connects again.** Rejected: the retries fit the library, which already owns the
  telnet reconnect, and a caller had its own HEOS loop before `1a6f3e2`. A choice of 2026-12-10
  moved that loop into the library; the question said that the retries "fit the library (it
  already owns the telnet reconnect)". Rejected (reconstructed), also: every caller would write the
  same loop.
- **The keep-alive query alone.** Replaced by `8f525fe`: it needs twice the keep-alive time (doc of
  `TelnetConfig::keep_alive`).
- **Try a failed `Avr::heos_connect` again too.** Not done: only the connect of the start is tried
  again, and the caller of an explicit connect gets the error (doc of `Avr::heos_connect`). The
  caller then decides (a choice of 2026-12-10: "heos_connect returns error, caller decides"). The
  rejected option, a call that fails but still acts later, "is less clear".
- **A counter of unanswered queries to find a dead receiver.** Rejected (a choice of 2026-11-26):
  "No risk of false ends from queries that never get an answer. A dead receiver is found in ≤60 s."
  A counter that is off by default was rejected too.

## Consequences

**Positive**

- Telnet and HEOS come back after a restart or a network drop without code in the caller.
- A receiver that is gone is often found in about 25 s.

**Negative / costs**

- After a long outage the next try can be up to 30 s away on telnet and 600 s on HEOS.
- A telnet or HEOS call during the wait fails at once, and a telnet call with no query returns at
  once (telnet-connection capability); the caller sends a failed call again when the status is
  connected. `Avr::send` and the typed controls send commands over HTTP then; a query still fails.
- A receiver that is off the network keeps getting connect tries.
