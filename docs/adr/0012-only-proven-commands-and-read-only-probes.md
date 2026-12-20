# ADR 0012 — Only commands and queries with proof are sent; probes send only read queries

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-19                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | changes `receiver-capabilities`, `controls`; commits `025eb56`, `732a09c`, `8a81a45`, `b030ff3`, `9803a52`, `69f7e48`, `926a392` (PR #7), `e1535c3` (PR #10), `e046040` (PR #11); file `README.md` ("Not tested") |

## Context

The telnet protocol has hundreds of command texts, and they differ by brand and generation. A
text that looks right can do something else on a receiver:

- A query with a setting name in front of `?`, for example a source name command followed by ` ?`,
  is not a read on some receivers. The receiver takes `?` as the new value. On a tested receiver,
  such a form renamed a source and a quick select to `?` (stated by the maintainers at the time; not
  in a commit message).
- The friendly name query without its space, `NSFRN?`, made HEOS lose its player on a tested
  receiver (`732a09c`, comment at the query in `telnet/query.rs`). This lasted until the receiver
  was unplugged (stated by the maintainers at the time; not in a commit message). `NSFRN ?` with
  the space answers the name (`732a09c`).
- A command that no specification lists may do nothing, and the receiver sends no error for a
  setting that it does not have (doc of `VideoControl`). Such a command may also do something
  else (reconstructed; not written down at the time).

A wrong command can change the setup of a user, and the library cannot undo it (reconstructed;
not written down at the time).

## Decision

**A command, a query or an answer text is added only with proof. Probes send only queries that
read.**

1. **Proof** is one of: a protocol specification of Denon or Marantz (or the HEOS CLI
   specification), a capture from a real receiver, or the confirmed command list of a widely used
   app. An entry that its source marks as never seen on a receiver is not proof. `8a81a45` names
   a specification, a capture and a receiver test as proof. The maintainers added the confirmed
   command list of an app and the rule for entries never seen (stated by the maintainers at the
   time; not in a commit message).
2. Commands with no proof were removed (`025eb56`). The texts were checked against the
   specifications of all generations (`b030ff3`, `9803a52`, `69f7e48`).
3. A text that comes from a specification only, and that no receiver test has checked, is listed
   in the README under "Not tested" (PRs #10 and #11).
4. The telnet probe and the tuner probe send only the query texts of the library's tables. No
   probe guesses a `<name> ?` form for a setting that holds text.
5. The friendly name query keeps its space, with a comment at the text.

Alternatives considered:

- **Take every entry of a command list as proof.** Rejected: such a list marks many entries as never
  seen in a capture, and some texts differ by model (stated by the maintainers at the time; not in a
  commit message).
- **Probe for unknown values with guessed query forms.** Rejected: a guessed form can write, as
  the rename in Context shows.

## Consequences

**Positive**

- A user's receiver is not changed by a read or a probe.
- Each text can be traced to a document, a capture or a confirmed command list.

**Negative / costs**

- Some features that a receiver has are not available until someone sends proof.
- Texts that only a specification shows stay untested; the README says so ("Not tested").
