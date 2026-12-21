# ADR 0007 — Telnet pacing defaults stay 50 ms between lines and 50 ms quiet; callers may lower them

|                |                                                                  |
| -------------- | ---------------------------------------------------------------- |
| **Status**     | Accepted                                                         |
| **Supersedes** | — (none)                                                         |
| **Date**       | 2026-12-19                                                       |
| **Deciders**   | rusty-denon maintainers                                          |
| **Related**    | change `telnet`; commits `6715009`, `6f7a2c4`, `0b73eef`, `c16cc2a`, `8eaea39`; file `README.md` ("Start") |

## Context

The protocol specifications ask for at least 50 ms between commands; a receiver buffers commands
that come faster (doc of `TelnetConfig::command_interval`). A receiver answers one query with
several lines, and answers in order, so a command that is written while it still answers queries
is answered late (`0b73eef`; docs of `TelnetConfig::query_interval` and `query_quiet`).

Several clients often use one receiver at the same time: a remote, a home automation system, the
app of the brand. They all share what the receiver can handle.

Measured on a real receiver, with the receiver alone:

- Faster pacing filled the state only a little faster. A maintainer note of 2026-11-13: 7.4 to
  8.5 s at 25/25 against 9.5 to 10.4 s at 50/50, and no clear gain at 0/0.
- A command written during the fill was answered much later with less quiet time before each
  query (`0b73eef`: "Make queries wait until the receiver is quiet so commands answer faster").
- With the fastest settings, other reads failed: the HTTP availability pages were lost (a
  maintainer note of 2026-11-13).

## Decision

**The defaults stay:** `TelnetConfig::command_interval` 50 ms, `query_interval` 50 ms and
`query_quiet` 50 ms. A query also waits `AvrBuilder::background_pause` (250 ms) after a command of
the caller, so that the receiver does the command first (doc of `AvrBuilder::background_pause`).
**A caller may lower them** in `TelnetConfig` and `AvrBuilder` when it knows that it is the only
client.

**Commands go before queries.** The queries that fill the state are background work (README
"Start"; doc of `TelnetConfig::query_interval`).

**Only answer lines hold a query back** (`8eaea39`). The quiet time counts lines that answer a
query of this connection, and lines that belong to such an answer within 0.3 s. Before, every line
counted, so the answers to another client held each query up to 1 s. A query never waits more than
1 s for quiet. The connect queries became much faster on a tested receiver.

**One background pause for telnet and HTTP** (`c16cc2a`). HTTP commands also go before HTTP
reads. A telnet command does not hold HTTP reads back (doc of `AvrBuilder::background_pause`):
there was no proof that this helps (a maintainer note of 2026-11-14: "no evidence that linking
them helps").

Alternatives considered:

- **Faster defaults.** Rejected: data was lost in the measurements (see Context), and with
  several clients on the receiver the risk is larger. A maintainer note of 2026-11-13: "pacing
  stays 50/50 for good", because "several clients can use one receiver at the same time, so a
  lower pace is not safe".
- **No quiet time before a query.** Rejected: commands during the fill were answered much later
  (`0b73eef`).
- **Count every line for the quiet time.** Replaced by `8eaea39`: the lines of other clients made
  a full refresh take many seconds longer.

## Consequences

**Positive**

- The library leaves room for the other clients on the same receiver.
- A command of the caller is answered soon also while the state fills (`0b73eef`).

**Negative / costs**

- A full read of all groups takes several seconds.
- A caller that is the only client must change the settings itself to go faster.
