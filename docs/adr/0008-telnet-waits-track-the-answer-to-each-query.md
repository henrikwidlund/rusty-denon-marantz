# ADR 0008 — A telnet wait ends when each written query is answered, not at a marker query

|                |                                                                  |
| -------------- | ---------------------------------------------------------------- |
| **Status**     | Accepted                                                         |
| **Supersedes** | — (none)                                                         |
| **Date**       | 2026-12-19                                                       |
| **Deciders**   | rusty-denon maintainers                                          |
| **Related**    | change `telnet`; commits `1e30c9d`, `fdce4e3`, `8f9bedd`, `8eaea39`, `e60e220`, `233ffb7` |

## Context

Telnet has no request ids (`fdce4e3`, module doc of `telnet/answers.rs` in
`denon-marantz-proto`). A caller that wants to know when its queries are answered (the start,
`telnet_sync`, `telnet_ask_wait`, the probe) needs another way to tell.

The first way was a marker: write `PW?` after the queries and wait for its answer. Its doc said
that a power event could end a wait early (`1e30c9d`, doc of `Avr::telnet_sync`). `fdce4e3`
replaced it with a wait for each answer and the end of each list. Measured on a real receiver, the
marker did not work (stated by the maintainers at the time; not in a commit message):

- The receiver sends every answer to every telnet client (`fdce4e3`, module doc of
  `telnet/answers.rs`). A `PW?` of another client (a remote, home automation) ended the wait early.
- The wait ended before the last list (`OPSMLALL`) had its `END` line.

Later fixes showed two more facts (`e60e220`, `233ffb7`):

- The receiver sends lines by itself, and such a line can look like the answer to a query that it
  has not handled yet. Queries written before it then counted as not answered, although a slow
  receiver still answered them.
- The receiver sends the lines of a long list between its answers to later queries.

## Decision

**Each written query is open until a line answers it** (`fdce4e3`). A line answers the open query
whose answer prefix (for example `MV` for `MV?`) is the longest start of the line, unless a known
query, or a query that was answered shortly before, has a longer prefix that matches the line
(`MSQUICK0` does not answer `MS?`); a list closes on its `END` line.

**An answer passes the open queries written before it** (`8eaea39`), because the receiver
answers in order. A passed query counts as not answered `TelnetConfig::answer_quiet` (2 s) after
its write, and not before 1 s (at most `answer_quiet`) after the pass (`e60e220`).

**A pass can be taken back** (`e60e220`). An answer to an older query that is still open leaves
passed only the queries before that query. A line of a list does not take a pass back (`233ffb7`).

**The tail is bounded.** A query that is not passed counts as not answered `answer_quiet` after
the later of its write and the last answer. The start wait reports the open queries at its limit
and keeps the misses that came before it was called (`8f9bedd`).

The fix is in the tracker that all waits use, not only in the probe (`e60e220`).

Alternatives considered:

- **A marker query.** Rejected for the reasons above.
- **A fix only in the probe.** Rejected: all waits had the same fault, because all use
  `AnswerTracker` (`e60e220`).
- **Let a list line take passes back too.** Rejected: queries with no answer then waited for the
  end of the list (`233ffb7`). On a real receiver this ended a probe with a timeout
  (stated by the maintainers at the time; not in a commit message).
- **No bound for the time a query stays open.** Rejected: a wait must end, and some receivers
  never answer some queries (doc of `TelnetConfig::answer_quiet`).

## Consequences

**Positive**

- Answers to other clients do not end a wait early; their values are just as new and still fill
  the state (`fdce4e3`, doc of `Avr::telnet_sync`).
- The calls can report each query that was not answered, so a caller can ask it again.
- Probes are complete on a busy receiver (`e60e220`).

**Negative / costs**

- On a busy receiver the wait of the start can end later than before, with queries reported as not
  answered. Commands are never held back by it.
- A line that the receiver sends by itself and that matches a later query can still make older
  queries count as not answered, when their answers come after the time above (not before 1 s after
  the pass, or `answer_quiet` if that is shorter). Rare cases with no proof from a real receiver are
  documented, not coded.
