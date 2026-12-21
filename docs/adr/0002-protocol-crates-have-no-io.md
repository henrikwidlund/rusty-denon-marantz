# ADR 0002 — Protocol crates have no IO; the tokio crates do the IO

|                |                                                                         |
| -------------- | ----------------------------------------------------------------------- |
| **Status**     | Accepted                                                                |
| **Supersedes** | — (none)                                                                |
| **Date**       | 2026-12-19                                                              |
| **Deciders**   | rusty-denon maintainers                                                 |
| **Related**    | changes `workspace-and-quality`, `heos`; commits `eca314d`, `9222a6b`, `27f7bd6`, `1f37e93` (PR #1), `1c64f85`; file `docs/ARCHITECTURE.md` ("Crates") |

## Context

The library talks to a receiver in several ways: telnet lines, `AppCommand` XML and web interface
pages over HTTP, SSDP and mDNS for discovery, and the HEOS CLI. Each way has a format to build
and parse, and a connection with time limits, retries and a task that keeps it open.

From the first commit, the workspace splits these two parts into different crates (`eca314d`,
`9222a6b`, `27f7bd6`). The HEOS crates were added with the same split (`1f37e93`, PR #1: "sans-IO
protocol and async client"). docs/ARCHITECTURE.md, section "Crates", states the rule. The fuzz
targets were added for the protocol crates only (`1c64f85`).

## Decision

**The protocol crates do no IO.** `denon-marantz-proto`, `denon-marantz-discovery` and
`denon-marantz-heos-proto` only build and parse messages and keep state that follows from them.
They open no socket, start no task and read no clock: a time that a rule needs is passed in by
the caller.

**The tokio crates own the IO and the policy.** `denon-marantz` and `denon-marantz-heos` own the
sockets, the time limits, the pacing, the retries, the background tasks and the logs.
`denon-marantz-shared` holds the TCP and task helpers that both use.

**New protocol work goes into a protocol crate; new IO, timing or policy goes into a tokio
crate.**

The split has these reasons (the maintainer confirmed them on 2026-12-20):

- A parser that needs no network or runtime can be tested with recorded receiver data and fuzzed
  with arbitrary bytes.
- The protocol crates can be used by a program with another runtime or no runtime.
- Bounds on input (line length, item counts) are next to the parser, and bounds on time are next
  to the connection.

Alternatives considered:

- **One crate with parsers and connections together.** Not chosen, for the reasons above.
- **A state machine with no IO for the telnet task.** Rejected (a choice of 2026-12-04): no group of
  bugs around the reconnect or the sync shows a need, and the risk of the rewrite is high. It is
  done only when the maintainers ask for it, or when more such bugs show up.

## Consequences

**Positive**

- The fuzz workspace depends only on the three protocol crates, and the parser tests run without
  a fake receiver.
- The tokio crates can change their timing and retries without a change to the parsers.

**Negative / costs**

- Six crates to version and publish instead of one or two.
- Some types are re-exported (`denon_marantz::proto`, `denon_marantz_heos::proto`), so a type
  has two paths.
- A rule that needs time, such as the telnet answer tracking, takes the time as a parameter.
