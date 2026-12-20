# ADR 0014 — A command that the receiver would ignore is refused when the state shows why

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-19                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | changes `controls`, `receiver-capabilities`; ADRs 0012, 0015; commits `7ec320e`, `0a396fc`, `93ea570`, `041cc6e`, `52c6b24`, `10c8839` |

## Context

Some settings block others. While a Dirac Live filter is selected, the receiver ignores tone
control and most Audyssey settings (docs of `ToneControl` and `Audyssey`). The reference level
offset works only with Dynamic EQ on (doc of `Audyssey::set_reference_level_offset`). The Auro
settings work only in the Auro-3D and Auro 2D Surround sound modes (`041cc6e`). The receiver sends
no answer and no error when it ignores such a command (doc of `Audyssey`), so the caller cannot see
that nothing happened. Telnet commands are spaced (by default 50 ms apart), so a command that does
nothing also delays the next one (doc of `TelnetConfig::command_interval`).

## Decision

**A typed control refuses a command that the receiver would ignore, before anything is sent,
when the state shows the reason. The error names the reason.**

1. The rules are one public table (`BLOCK_RULES`): the setting that blocks, the settings it
   blocks, and the command that allows them again.
2. The controls return `Error::ToneControlBlocked`, `Error::AudysseyBlockedByDirac`,
   `Error::DynamicEqOff` and `Error::AuroBlockedBySoundMode` (`7ec320e`, `0a396fc`, `041cc6e`).
3. `Avr::setting_status` tells the same before a call, without sending (`93ea570`), with these
   exceptions: bass and treble changes are refused only while they must turn tone control on
   first (point 4); the tactile channel setters, and the Auro setters on a receiver without the
   Auro-Matic preset, send without the check.
4. A bass or treble change turns tone control on first when the state does not show it on. That
   step is refused while the state shows a Dirac filter.
5. When the state does not know the deciding value, the command is sent.
6. `Avr::send` does not check these rules. It is the way to send such a command anyway.
7. Some setters send without a check, and their docs say what the receiver does: the speaker
   channel levels under a Dirac ART filter, and the tactile transducer channel, whose state
   `setting_status` reports.
8. A step up or down is not refused when the state shows the value at its limit: the state
   changes only when the receiver reports, so a fast second step could be lost (`10c8839`).
9. The waits of a refresh also do not wait for a sound setting that the current sound mode does
   not answer (`52c6b24`).

The reason is that it saves time. A command or a query that the receiver will not act on or answer
only costs time, and with the telnet pacing of 50 ms between commands, it would also delay the next
command that the receiver accepts (stated by the maintainers at the time; not in a commit message).

Alternatives considered:

- **Send every command and let the receiver ignore it.** Rejected for the reason above. Also, the
  caller then cannot tell the user why nothing changed. `setting_status` was added so that callers
  can see before sending if such a setting will be accepted (`93ea570`).

## Consequences

**Positive**

- A caller can show why a control does not work, and show it as disabled before a user tries.
- No time is lost on commands that do nothing.

**Negative / costs**

- The check uses the state, which can be old. A command sent right after a change of the
  blocking setting can be refused or sent wrongly until the receiver reports the change.
- A wrong rule hides a working command. Rules are added only with proof (ADR 0012).
