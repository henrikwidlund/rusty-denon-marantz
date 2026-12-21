# ADR 0010 — `Deviceinfo.xml` and the spec generation decide what a receiver offers

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-19                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | changes `receiver-capabilities`, `controls`; ADR 0011; commits `661c27e`, `8489a36`, `2cd9805`, `b41b372`, `ac399c5`, `cd4739a`, `fd9af79`, `91963a8`, `52c6b24`; file `README.md` ("What it does", "Supported receivers", "What the receiver offers", "Telnet probe", "Not tested") |

## Context

Denon and Marantz receivers differ by model, brand and year. Many telnet values, `AppCommand`
requests and value ranges exist on some models only. A program that controls a receiver must
know which controls to show, and the library must know which queries to send: a query for a
value that the receiver does not have gets no answer, and a wait for it runs into its time limit
(doc of `TelnetConfig::answer_quiet`; `52c6b24`).

Two sources tell what a receiver has, without a test on that receiver:

- `Deviceinfo.xml`. Receivers from about 2015 list the `AppCommand` queries that they answer.
  Receivers from about 2016 also list their features and the ranges and steps of many values
  (README "Supported receivers").
- The protocol specifications of each generation, which the library finds from `CommApiVers`
  and the brand. Some command groups are only in the specs of some generations.

The library knows these facts. A program that uses the library asks `Info` to decide what to show
(README "What the receiver offers"). Such a program usually has no receiver of each kind to test on
(stated by the maintainers at the time; not in a commit message).

## Decision

**The device information and the spec generation decide what the library sends and what it
reports as offered. The library trusts them until a real receiver proves them wrong.** The
maintainer (2026-11-21): "if we have no proof that deviceinfo lies, then we should trust it".

1. When `Deviceinfo.xml` lists the `AppCommand` queries, tone control and the `AppCommand0300.xml`
   queries are sent only when listed. Without a list, tone control and the signal and Audyssey
   queries of `AppCommand0300.xml` are sent, but not its HDMI output query and its settings
   queries (`661c27e`, `8489a36`); tone control is left out after an `AvrX` receiver failed with
   it and worked without it.
2. Telnet state queries of a feature that the file does not list are not sent, and setters
   refuse a value outside a listed range or between its steps; a volume is checked only against
   the highest volume of its zone (`2cd9805`).
3. Queries that the spec generation does not have are not sent (`b41b372`), and neither are the
   queries of zone 2 and zone 3 on a receiver that lists fewer zones (`ac399c5`). A query that the
   caller asks with `Ask::Query` or `Ask::Raw` is sent as given.
4. `Info::offers`, `offers_command`, `offers_line`, `offers_toggle` and `supports` give the
   same rule to the caller, so that it can hide what the receiver does not have (`b41b372`;
   `offers_toggle` in `fd9af79`; doc of `Info::absent`, `91963a8`).
5. What a source does not say counts as present. Each source filters only what it says. Without
   a feature list there is no feature filter, and with an unknown generation there is no
   generation filter.
6. A spec row that lists a command for no model counts as absent for that generation
   (`b41b372`, doc of `SpecFeature::generations`).
7. A rule is changed only with proof from a real receiver. For example, two receivers list 4
   quick selects but accept quick select 5, so a listed count from 1 to 4 counts as at least 5; a
   listed 0 uses no default, so only the quick selects that the receiver reports count, at most 6
   (`cd4739a`).

Alternatives considered:

- **Offer everything and let the caller find out.** Rejected: the library knows the specs, and the
  caller does not. The maintainer (2026-11-21): "library knows the facts, driver does not know the
  spec well, and has not run tests against real receivers". Also, the receiver sends no answer for
  a command that it ignores (doc of `Avr::update_detailed_availability`; README "What it does").
  Rejected (reconstructed), also: the caller shows controls that do nothing.
- **Probe every value on telnet at each connect.** Rejected as the default: a probe takes many
  seconds and needs the main zone on (README "Telnet probe"). It exists as an opt-in step whose
  result the caller stores (ADR 0011).
- **Tables per model name.** Rejected: model names follow no common scheme, and models differ by
  region. The maintainer (2026-12-04): "that works for denon, but not marantz. marantz have model
  names like cinema 60, and they have radio in europ, while the denon avc's do not". Rejected
  (reconstructed), also: no one can keep such a table right without the receivers.

## Consequences

**Positive**

- The library and the caller use one rule for what a receiver has.
- Fewer queries without an answer, so the waits after a start or a refresh end sooner (`52c6b24`).
- Setters refuse a wrong value before it is sent.

**Negative / costs**

- A receiver whose device information is wrong loses values or controls until someone reports
  it with proof. The README lists the rules that are not tested on a receiver ("Not tested").
- Older receivers without lists get all queries of their generation, also for values that they
  do not have.
