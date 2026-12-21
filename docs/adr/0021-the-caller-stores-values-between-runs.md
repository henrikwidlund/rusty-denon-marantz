# ADR 0021 — The caller stores what it learned about a receiver between runs; the library writes no files

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-19                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | changes `discovery-and-identify`, `http-access`, `receiver-capabilities`; commits `fc2db5c`, `1f0d0df`, `8436182`, `92b83b9`, `ebec57a`; file `README.md` ("Connect from stored values", "Short network loss") |

## Context

A connect finds out much about a receiver: its type and ports, brand, model, ids, the features and
ranges that `Deviceinfo.xml` lists, the HTTP sources that it does not have, the values that a telnet
probe found absent, and the quick selects that it reported. Finding these again costs requests and
time at every start (README "Connect from stored values": with stored values, `connect` skips these
requests).

A program that controls a receiver from a remote that sleeps connects again after each wake.
Just after a wake the network can be down for a moment, and a request before the first command can
be lost (README "Short network loss"). A maintainer note of 2026-11-18: "after a Remote wakeup the
network goes up, down and up; any request before the first command can be lost". Such a program
also builds its controls from stored values: if what it knows about the receiver changed after each
start, its controls would change too. A maintainer note of 2026-11-22: "driver builds entities from
config.json; without stored flags entities change after each start."

Caching across runs belongs to the client, not to the library (a maintainer note of 2026-11-08:
"caching of state across runs belongs to the client, not the library"). The maintainers said so
when the telnet query groups were planned.

## Decision

**The library gives the values to store, and the caller stores them. The library writes no files and
keeps no cache between runs.**

1. **Values to store:** `Info` (with the `serde` feature), `MissingSources`, the set of
   `Probe::absent_after`, `Probe::quick_selects` (kept in `Info::reported_quick_selects`), and
   `Info::stable_id` to find the receiver again.
2. **Connect from stored values.** `AvrBuilder::known` takes a stored `Info` and sends no request,
   so commands can go out at once. `AvrBuilder::missing` and `AvrBuilder::absent` take other stored
   values. `AvrBuilder::quick_selects` takes `Probe::quick_selects` for a connect without `known`.
3. **The library checks stored values.** `Avr::start` checks a stored `Info` in the background and
   gives the result in `Started::info_check`; `Avr::verify` checks it without a start. The caller
   replaces its copy when they report a change.
4. **Serialized `Info` leaves out `host` and `absent`.** The host comes from the builder at each
   connect, and the absent set is stored on its own. An old stored value that still has these fields
   loads, and the fields are dropped.

Alternatives considered:

- **A cache file written by the library.** Rejected: caching belongs to the client, as stated in
  Context.
- **Skip `host` and `absent` only on write** (`skip_serializing` with `default`). Rejected: an old
  stored value would still load its host and absent set into `Info` (`92b83b9`: old stored values
  load, and the values are dropped).
- **One builder call that takes `Info` and `MissingSources` together.** Rejected (a choice of
  2026-11-22): the two methods `known` and `missing` were already approved, a combined call adds
  public API that callers must switch to, and the docs and a debug log cover a call of `missing`
  without `known`. `missing` is optional and is used only with `known` (doc of
  `AvrBuilder::missing`).

## Consequences

**Positive**

- A program connects after a wake with no request and can send a command at once.
- A program decides where and how it stores the values, and when it drops them.
- The controls that a program builds from stored values stay the same from one start to the next.

**Negative / costs**

- The caller must store each value again after it changes, for example after `watch_absent` or after
  a first read of the web interface found its port.
- A stored `Info` from an older version can lack values or fail to deserialize; the caller then
  connects without `known`.
- Wrong stored values, for example a wrong port, can make the start fail before the check; the
  caller then calls `Avr::verify` or connects without them.
