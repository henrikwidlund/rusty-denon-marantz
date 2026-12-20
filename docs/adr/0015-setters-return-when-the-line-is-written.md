# ADR 0015 — Setters return when the command is written; they do not wait for an answer

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-19                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | changes `controls`, `http-access`, `receiver-state`; ADR 0014; commits `6715009`, `4034b44`, `9e9ec80`; file `README.md` ("Without telnet", "Telnet probe") |

## Context

The telnet protocol has no acknowledgment of a command. The receiver sends the new value as an
event when it changes a value (doc of `VideoControl`), also to the other telnet clients (README
"Telnet probe": a power change by another client). It sends nothing when it ignores a command
(doc of `Audyssey`). Over HTTP, the answer does not say whether the receiver did the command, and
the receiver sends no events (README "Without telnet").

So a missing answer does not show whether the receiver did the command (README "Without telnet").
Also, a wait for an echo line could end in a time limit that does not mean a failure
(reconstructed; not written down at the time). A line from another client could look like the
echo, because the receiver sends each answer to every telnet connection (doc of
`Avr::telnet_sync`).

## Decision

**A setter returns when the command is written: on telnet when the line is written, over HTTP
when the receiver has answered the request. It does not wait for the receiver to report the new
value.**

1. On telnet, the new value comes as an event that changes the state (doc of `VideoControl`), and
   the caller sees it in `Avr::changes`. Telnet commands were added with `6715009`.
2. Over HTTP, the library by default reads after a typed command the values that the command
   sets, where an HTTP read has them (for example the volume and mute after a volume command),
   because the receiver sends no events there (`4034b44`). Some typed commands and the other
   commands get only the settings reads that their line matches, and some reads are skipped; the
   commands-over-http capability lists the reads and the cases. `AvrBuilder::follow_up_read(None)`
   turns these reads off. Power, source and sound mode can be read again until a read shows a
   change, at most `FollowUpRead::retries` more times (`9e9ec80`), because the receiver shows them
   late (doc of `FollowUpRead`).
3. A setter that the state shows the receiver would ignore is refused before it is sent
   (ADR 0014).
4. `State::apply_command` and `Avr::toggle_from` let a caller keep a copy of the state that has
   the commands sent but not answered yet.

The reason is that a missing answer does not show whether a command ran, with or without a wait
(README "Without telnet": the receiver answers `200` whether or not it did the command, and on
telnet it does not answer a command either). So a wait only adds time (stated by the maintainers at
the time; not in a commit message).

Alternatives considered:

- **Wait for the echo line with a time limit.** Rejected for the reasons in Context.

## Consequences

**Positive**

- A setter is fast, and a held key or a slider does not wait for the receiver.
- One rule for telnet and HTTP.

**Negative / costs**

- `Ok` from a setter does not mean that the receiver did the command. A caller that needs to
  know watches `changes()` for the value.
- A caller that sends a toggle twice before the first answer needs its own copy of the state
  (`Avr::toggle_from`).
