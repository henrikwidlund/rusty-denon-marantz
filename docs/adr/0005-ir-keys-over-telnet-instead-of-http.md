# ADR 0005 — While telnet is open, a function with no telnet command is sent as a remote key over telnet, not over HTTP

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-19                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | changes `http-access`, `controls`; ADR 0004; commits `4034b44`, `9b3584f`, `dfba658` |

## Context

Some functions of a receiver have no telnet command, for example the next track of a network source,
random play, page up and down in a list, or HDMI control on and off. Some of them have an HTTP
request form, for example a request to the network audio page. All of them have a key on the
infrared remote. The receiver accepts the text of such a key as a line on telnet (`RCKSK...` on
Denon, `RCRC5...` on Marantz), and the same text over HTTP on the page that runs a command.

ADR 0004 makes telnet the way for commands while it is open, and keeps HTTP for what telnet cannot
give. The maintainers asked that such a function is sent as its key over telnet while telnet is
open (stated by the maintainers at the time; not in a commit message).

## Decision

**While telnet is open, a function without a telnet command is sent as the text of its remote key on
telnet.** The library does not use an HTTP request form for it.

1. **Typed keys are named by what they do** (`RemoteKey::NextTrack`, `RemoteKey::HdmiCecOn`), not by
   their code. Typed keys are for functions that have no telnet command, plus a few direct volume
   and digit keys.
2. **A raw key is possible** for keys that have no typed form: `Command::DenonKeyCode` takes the
   Denon key number, and `Command::MarantzKeyCode` the digits after `RCRC5`.
3. **The key goes the way of every command.** `Avr::send` writes it on telnet while telnet is open,
   and sends the same text over HTTP otherwise.

Alternatives considered:

- **An HTTP request form where one exists**, for example the network audio page for the next track.
  Rejected: it is an HTTP request while telnet is open, which ADR 0004 avoids, and only some
  functions have such a form.
- **Typed keys for all remote keys.** Rejected: a function with a telnet command already has a typed
  command, so its key is not a typed key (`9b3584f`, doc of the `remote_key` module). A key for it
  would give two typed forms for one function (reconstructed; not written down at the time).

## Consequences

**Positive**

- While telnet is open, all commands go one way, with the same pacing and order.
- Functions without a telnet command still work without telnet.

**Negative / costs**

- Key codes differ by brand and zone. A typed key that a brand or zone does not have gives
  `Error::Unsupported` with `denon_marantz_proto::Error::UnsupportedKey`; the typed Marantz keys
  work on the main zone only. A raw Marantz key code is sent for any zone.
- A key gets no answer. The state changes only if the receiver reports the change on its own.
- Some receivers ignore a key or show "not available", for example the Dolby Atmos toggle.
