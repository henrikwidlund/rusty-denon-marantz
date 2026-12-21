# ADR 0018 — HEOS is its own crates and an optional feature; an Avr opens the player of its receiver in the background

|                |                                                                         |
| -------------- | ----------------------------------------------------------------------- |
| **Status**     | Accepted                                                                |
| **Supersedes** | — (none)                                                                |
| **Date**       | 2026-12-19                                                              |
| **Deciders**   | rusty-denon maintainers                                                 |
| **Related**    | change `heos`; ADR 0002; commits `1f37e93` (PR #1), `17d6c1b` (PR #2), `660bc83`, `f7c799c`, `ffa2ffc`, `1a6f3e2`, `e1535c3` (PR #10); file `README.md` ("Not tested"); issue #8 |

## Context

Telnet and HTTP give no queue or position (reconstructed; not written down at the time), and on a
tested receiver not what a HEOS source plays (README "Not tested": the tested receiver does not give
what plays). The HEOS CLI on TCP port 1255 gives them. Receivers with `CommApiVers` 0301 or higher
have HEOS; receivers with 0300 or lower do not (doc of `Info::has_heos`).

HEOS is a second protocol with its own connections, time limits and state. Many programs that use
the library control only the receiver and do not need it (reconstructed; not written down at the
time). On a tested receiver, HEOS has one player for all zones, and its volume follows the zones in
a way that does not map to one zone (PR #1: "Volume and mute stay on telnet and HTTP, because HEOS
mixes the zones of an AV receiver").

The decision is recorded in PR #1 and the commits that connect HEOS to an `Avr` (`660bc83`,
`f7c799c`, `ffa2ffc`, `1a6f3e2`).

## Decision

**HEOS is two crates of its own.** `denon-marantz-heos-proto` builds and parses the lines with no
IO (ADR 0002). `denon-marantz-heos` is the tokio client of one HEOS device. Both can be used
without `denon-marantz`.

**`denon-marantz` uses them only with the feature `heos`, which is off by default.**

**An `Avr` opens the HEOS player of its receiver in the background.** The start of an `Avr` does
not wait for HEOS, and no wait of the start depends on HEOS. A failed first connect is tried again
with growing waits, unless `AvrBuilder::heos_retry(None)` turns the tries off. A program watches
the status to know when the player is ready.

**The player is found by address, then by serial number.** The player whose address is an
address of the receiver host is used; if none, the player with the serial number of the receiver.

**Volume and mute of a receiver stay on telnet and HTTP.** HEOS volume events stay untyped
(`Event::Unknown`); the protocol crate has volume commands for other HEOS devices (PR #10).

**Receivers below `CommApiVers` 0301 have no HEOS.** On them, the status is "not supported" and
nothing is sent to port 1255.

Alternatives considered:

- **HEOS in the main crate, always on.** Not chosen: most programs would build and open a second
  protocol they do not use (reconstructed; not written down at the time).
- **Wait for HEOS in the start.** Not chosen: a slow or missing HEOS device would delay the
  control of the receiver. The maintainer gave the same rule for the waits of telnet (2026-12-09):
  "what we need to avoid is blocking volume and other important things".
- **A typed HEOS volume event.** Not chosen. Public record: PR #1 (HEOS mixes the zones of an
  AV receiver), issue #8 (volume works better over telnet and HTTP), and `e1535c3` (PR #10: the
  volume events still come as `Event::Unknown`). The telnet events already give the volume and
  mute of each zone.

## Consequences

**Positive**

- A program without the feature builds and opens nothing for HEOS.
- The start time does not depend on HEOS.
- One source for volume and mute per zone: telnet and HTTP.

**Negative / costs**

- A program must watch `watch_heos_status` before it uses the player; `Avr::heos` gives `None`
  until then.
- Two more crates to version and publish.
- A host name that resolves only to an address family that HEOS does not list leaves the status
  at "waiting for player" when the serial number of the receiver is not known or does not
  match.
