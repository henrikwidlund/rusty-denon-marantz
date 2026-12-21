# ADR 0016 — Telnet and HEOS TCP connects, writes and closes go through one helper with time limits, and a stop closes gracefully

|                |                                                                  |
| -------------- | ---------------------------------------------------------------- |
| **Status**     | Accepted                                                         |
| **Supersedes** | — (none)                                                         |
| **Date**       | 2026-12-19                                                       |
| **Deciders**   | rusty-denon maintainers                                          |
| **Related**    | change `telnet`; commits `ee89ff6`, `57ec939`, `3a1e1df`, `7cfcaf2`, `3d824cb`, `5bc51fc`; files `clippy.toml`, `docs/ARCHITECTURE.md` ("Close and connect again") |

## Context

Telnet, HEOS and the tuner probe each open TCP connections to the receiver. Before this decision:

- Telnet and HEOS had copies of the same network code (`ee89ff6`).
- The tuner probe wrote without a time limit (`3a1e1df`).
- Sockets were closed by a drop. When the receiver had sent data that was not read yet, the close
  sent a reset, and the receiver could lose the last command (`3a1e1df`).
- The drop of an `Avr` or a `Heos` client aborted its task, which also gave a reset. Callers had to
  call the disconnect methods before each drop (`7cfcaf2`).

## Decision

**One helper, `denon_marantz_shared::tcp`,** opens connections with a time limit and with the
socket options of the library, writes and flushes with a time limit (`write_all`), and closes
(`close`). `clippy.toml` blocks the direct connect calls of tokio and std, and the direct write,
flush and shutdown calls of tokio (`57ec939`, `3a1e1df`, `3d824cb`, `5bc51fc`).

**A stop closes gracefully.** `close` shuts down the write side and reads until the receiver
closes its side, for at most 1 s (`CLOSE_LIMIT`).

**A drop closes in the background** (`7cfcaf2`). Dropping an `Avr` or a `Heos` tells its task to
stop; the task closes as a stop does, while the runtime runs. The disconnect calls stay, for a
caller that wants to wait for the close.

**A lost connection is dropped at once**, without the graceful close (docs/ARCHITECTURE.md "Close
and connect again").

**HTTP keeps the connector of hyper.** HTTP has its own lifetime of connections, and a request is
canceled by dropping its future. hyper keeps a pool (module doc of `http`: one client keeps a small
pool of connections). The maintainer (2026-12-02): "http should have its own lifetime, but should be
possible to cancel the same way as the other things. http client pooling is not something i think
we should implement ourselves".

The fake telnet port and the fake HEOS device of the tests check each close by the client, and a
fake fails a test on a plain close unless the test allows it.

Alternatives considered:

- **Abort the task on a drop.** Rejected: it sends a reset (`7cfcaf2`).
- **A graceful close for a lost connection too.** Not done: a lost connection is dropped at once,
  without `tcp::close` (docs/ARCHITECTURE.md "Close and connect again"). A graceful close would add
  up to 1 s before each reconnect (a choice of 2026-12-03). The known cost: after a refused HEOS
  register the device is alive, and it may get a reset.
- **HTTP through `tcp::connect`.** Rejected for the reasons above.

## Consequences

**Positive**

- No TCP connect or write of the library can hang without a limit.
- The receiver does not lose the last command at a stop or a drop.
- Callers can drop an `Avr` without calling the disconnect methods first.

**Negative / costs**

- A stop can take up to 1 s more.
- A drop needs a running runtime to close gracefully.
- New network code must use the helper; clippy enforces it.
