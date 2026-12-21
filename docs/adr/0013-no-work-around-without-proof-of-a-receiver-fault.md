# ADR 0013 — A receiver fault gets a work-around only with proof from a real receiver

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-19                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | change `receiver-capabilities`; ADRs 0011, 0012; commits `0b5339d`, `71631b4`, `c980014`, `aad53f3`; file `README.md` ("Tested", "Not tested") |

## Context

Receivers have faults: they mix answers of several HTTP clients (`0b5339d`), leave queries without
an answer (`c980014`), or stop answering, so that they may need a restart (`aad53f3`). In reviews it
is easy to imagine more faults, for example a TLS detail that some model might not support. The
maintainers decided that such a fault is not addressed until there is proof that it happens. The
maintainer (2026-12-04): "okay, then we shouldn't address that potential gap until we know"; and
(2026-11-20): "leave, no guessing". Code for an imagined fault adds more code to keep (a choice of
2026-11-28 rejected a guessed fix as "guesswork and more code"), adds paths that no test on a
receiver covers (the maintainer, 2026-12-04: "because we have no way of testing these things"), and
can do harm on receivers that do not have the fault (a choice of 2026-12-02: a guessed fix "could
wipe a good telnet value"). The library was tested on one Denon receiver, and no Marantz receiver
was available (README "Tested" and "Not tested"). So a guess about other models cannot be checked.
The maintainer (2026-11-30): "we do not have the complete picture (model covarage is still not
perfect)".

## Decision

**A work-around for a receiver fault is added only with proof from a real receiver: a log or a
capture. A guessed fault is documented, for example in the README, and not coded.**

Work-arounds with proof:

- An `AppCommand0300.xml` answer can hold an item of another client's request in the place of an
  asked item. On a receiver, this cleared the active speakers or set them to the channels of the
  signal. So items are matched by name first (`0b5339d`).
- Some receivers have the digital codec value but often do not answer `DC?`, and a probe marked
  it absent by mistake. So a probe never marks it absent (`c980014`).

Changes declined without proof (stated by the maintainers at the time; not in a commit message):

- **No retry of an `AppCommand0300.xml` item that has no matching name.** The state keeps its
  values (`0b5339d`), and the next read fills the item.
- **No TLS changes for guessed receiver problems** (ciphers, close of the TLS session, length
  headers) in the `https` feature (`71631b4`), until a receiver shows one.
- **No change of the auto lip sync rule of the probe for one brand.** Receivers of different ages
  answer different lip sync queries (doc of `Query::AutoLipSync`), and which one a given model
  answers is not proven. A wrong absent mark hides a control (doc of `Info::absent`).
- **No HTTP fallback and no faster detection for a receiver that stays silent on telnet.** The
  library logs a warning after two silent connections in a row that the receiver may need a
  restart (`aad53f3`). No log shows that another path would answer then.

Alternatives considered:

- **Code each fault that a review suspects.** Rejected for the reasons in Context.

## Consequences

**Positive**

- Each work-around can be traced to a log or a capture, and its test can use that data.
- Fewer code paths that no one can test.

**Negative / costs**

- A real fault on a receiver that the maintainers do not have stays until a user sends a log.
- The README must say which parts are not tested and which faults are only suspected.
