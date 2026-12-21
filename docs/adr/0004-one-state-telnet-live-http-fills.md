# ADR 0004 — One state: telnet is the live source, HTTP fills what telnet does not report, the caller does not have to pick the way

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-19                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | changes `http-access`, `start-and-sync`; ADR 0006; commits `4034b44`, `38024ff`, `a335e1f`, `884b229`, `f838fd5`, `8eaea39`, `35e5f6b`; files `CHANGELOG.md` ("Overview"), `README.md` ("What it does", "Without telnet") |

## Context

A receiver has two ways in. Telnet sends an event for most changes and answers queries, but a
program must ask many queries one after the other to fill the state, and that takes many seconds
(`8eaea39`). HTTP answers at once: one `AppCommand.xml` request gives the zones (`a335e1f`), and the
web interface pages give values that telnet does not report at all (default source names, speaker
distances, which settings are available now). But HTTP sends no events, and the receiver answers a
command over HTTP with status 200 whether or not it did it (README "Without telnet").

The goal for the start was that the basic state is there very fast, the toggles soon after, and the
signal soon after that; a full telnet fill takes too long to wait for. The API was to stay the same
whichever way a value comes: the caller does not have to pick telnet or HTTP (stated by the
maintainers at the time; not in a commit message). Telnet is the preferred way while it is open;
HTTP is read for what telnet does not report (README "What it does"; CHANGELOG.md "Overview").

## Decision

**One state per receiver.** Telnet events and HTTP answers update the same `State`. `snapshot`,
`with_state` and `changes` do not say which way a value came.

1. **Telnet is the live source while it is open.** Its events change the state at once. `refresh`,
   `refresh_signal`, `refresh_now_playing` and `send` use telnet while it is open, and HTTP
   otherwise. If telnet closes before the queries are sent, the `refresh*` calls fall back to HTTP.
2. **HTTP fills the rest.** The start reads the zones with one HTTP read (`Avr::update`: an
   `AppCommand.xml` request, which an `AvrX` whose device information lists no queries sends once
   more without tone control when the answer is an error, or the status pages of older receivers)
   and returns when the telnet step has ended (ADR 0006). HTTP reads stay for values that telnet
   does not report (zone names, the web interface pages) and for values that telnet gives only
   slowly (the signal pages, `AppCommand0300.xml`). `refresh_signal_pages` reads the signal pages
   also while telnet is open.
3. **The names say the way.** `update_*` always reads over HTTP, `telnet_*` always uses telnet, and
   `refresh`, `refresh_signal`, `refresh_now_playing` and `send` pick the way;
   `refresh_signal_pages` always reads over HTTP, and asks telnet only for BT.2020, when after a
   read BT.2020 is not known and the receiver reports it on telnet.
4. **After a typed command over HTTP, the library by default reads over HTTP the values that the
   command sets, where an HTTP read has them** (for example the volume and mute after a volume
   command), because HTTP sends no events (`4034b44`; doc of `Avr::http_send`). Some typed commands
   and the other commands get only the settings reads that their line matches. Some reads are
   skipped, for example for a zone that HTTP does not read. The commands-over-http capability lists
   the reads and the cases. `AvrBuilder::follow_up_read(None)` turns these reads off.

Reason for HTTP: the start must be fast, and HTTP lets a program work without telnet on older
receivers that allow only one telnet connection. The maintainer (2026-11-21): "both matter, but
startup is more important as plugging http is mainly to support older devices with the one telnet
connection limitation". And (2026-11-20): "using http lets the users use the telnet connection and
the app at the same time. no receiver since at least 2016 has that limitation".

Alternatives considered:

- **Every call takes a telnet-or-HTTP choice.** Rejected: the stated goal was an API that is
  the same whichever way a value comes (see Context). With a choice per call, every program would
  repeat the same choice and its fallback when telnet drops (the maintainer confirmed this reason on
  2026-12-20).
- **Telnet only.** Rejected: telnet does not report the web interface values (README "What it
  does"), and the first full fill is much slower than one HTTP request (`8eaea39`, `a335e1f`).
- **HTTP only, with polling.** Rejected: HTTP sends no events (README "Without telnet"), so a
  program would see changes late or poll the receiver often (the maintainer confirmed this reason on
  2026-12-20). HTTP alone stays possible for a program that never opens telnet (README "Without
  telnet").

## Consequences

**Positive**

- A program reads one state and watches one stream of changes.
- The start can return after one HTTP read and the telnet step, see ADR 0006.
- A program that does not want telnet never opens it, and the same calls work.

**Negative / costs**

- Two ways can report the same value at different times. The library has rules for this, for example
  while telnet is open, a blank Audyssey value in `AppCommand0300.xml` does not clear the value that
  telnet reported (`35e5f6b`).
- Without telnet the state changes only when it is read: the reads after a command, `refresh`, or
  the caller's own reads.
- Each way has its own failure modes, and the docs must say for each call which one applies.
