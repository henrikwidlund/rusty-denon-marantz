# ADR 0009 — Signal changes that the receiver does not push are found by hints and a 5 s check, inside the library

|                |                                                                  |
| -------------- | ---------------------------------------------------------------- |
| **Status**     | Accepted                                                         |
| **Supersedes** | — (none)                                                         |
| **Date**       | 2026-12-19                                                       |
| **Deciders**   | rusty-denon maintainers                                          |
| **Related**    | change `telnet`; commits `103f96a`, `41909c8`, `78178fe`, `1c43d2b`; file `docs/ARCHITECTURE.md` ("Signal hints and checks") |

## Context

Callers show the audio and video signal: the resolution, HDR, the color space, the channels. Some
receivers do not send all signal changes on telnet (`41909c8`; docs/ARCHITECTURE.md "Signal hints
and checks"):

- When the signal changes, such a receiver sends no video line, but the sound mode or
  `SSINFAISSIG`, also with the same value, or a new sample rate (docs/ARCHITECTURE.md). On a tested
  receiver, a change between Dolby Vision and SDR sent the sound mode or `SSINFAISSIG` most times,
  and sometimes only a new sample rate (stated by the maintainers at the time; not in a commit
  message).
- The first read right after such a line can have no resolution yet (`---`; docs/ARCHITECTURE.md).
- Some changes send no line at all, for example SDR to Dolby Vision with the same audio
  (docs/ARCHITECTURE.md). On a tested receiver, after a power-on, this lasted for minutes (stated
  by the maintainers at the time; not in a commit message).
- The receiver sends the answer to every query to every telnet client (docs/ARCHITECTURE.md).

Without help the video values on a remote stayed old until someone read the web interface
(`41909c8`: "some receivers never send video changes").

## Decision

**Hints** (`41909c8`; the channels since `78178fe`). A sound mode line, `SSINFAISSIG`, or a new
sample rate is a hint when it neither answers an open query of this connection nor belongs to one of
its recent answers (the signal-tracking capability says which), also when it answers another client.
A late answer to a query that already counted as not answered can also be a hint. After the first
hint the connection asks the video signal and the channels after a random wait, by default of 0.3 s
to 1.2 s, so that several clients are less likely to ask at the same time (doc of
`TelnetConfig::signal_wait_min`). A known resolution in the meantime, also from another client,
cancels the video part until a later hint before the read; the answer to a check of this connection
that still waits for its video answers does not. An answer without a resolution is asked once more
after 1 s.

**Checks** (`78178fe`). On receivers with `CommApiVers` 0301 or higher, while the main zone is on,
the connection asks the resolution, HDR, audio signal, sample rate, sound and channels every 5 s
(the default of `TelnetConfig::signal_check`; `None` turns the checks off), plus up to 0.5 s at
random. It leaves out what another client asked since the last check, and a
query that was not answered three times in a row. A changed resolution or HDR reads the whole
video signal. There is no check without telnet. The maintainers chose the limit to `CommApiVers`
0301 or higher (stated by the maintainers at the time; not in a commit message).

**BT.2020 after a change** (`103f96a`). A change of the resolution, HDR or the color space makes
BT.2020 not known, and the connection asks it once more on a receiver that reports it, unless
`Info::absent` has it.

**This is inside the library.** Callers do not poll. Extra reads are preferred over missed values.
The maintainer (2026-11-20): "it is fine, better more than miss/incorrect data"; and (2026-11-25):
"one extra query is 50ms for a case that doesn't always happen - it is fine".

Reason for the checks: the maintainer (2026-11-22): "since the app from denon also checks every 5s,
then we should also be able to do that, in combination with not sending a query we just got an
answer to". The checks are on by default (a choice of the same day, over checks only on request).
For the misses, the maintainer (2026-11-22): "one strike is too narrow, make it three".

Alternatives considered:

- **The caller polls `refresh_signal`.** Rejected: a poll adds traffic also when nothing changes.
  The maintainer (2026-11-20): "i don't think it's worth the manual poll. it will generate noise."
  A read after a hint also shows the right value sooner than a poll. The maintainer (2026-11-20):
  "your suggestion is smarter, as it would check when the signal changes, which would show correct
  info sooner".
- **Leave out a check query after one miss.** Rejected: on a busy receiver single misses happen
  although the value exists (`1c43d2b`, doc of `Setting::quiet_changes`: a busy receiver can leave
  a query without an answer).
- **Hints only.** Rejected: some changes send no line at all (docs/ARCHITECTURE.md "Signal hints
  and checks").

## Consequences

**Positive**

- On a receiver with checks (`CommApiVers` 0301 or higher, main zone on), the values that the check
  asks follow changes that the receiver does not send, by default within about 5 s.
- Callers need no timer of their own.

**Negative / costs**

- More queries on telnet: a signal read after a hint (see **Hints** above), and by default a check
  every 5 s while the main zone is on.
- When another client asked only the resolution, the other video values can stay old until the
  next change or `refresh_signal`.
- Receivers with `CommApiVers` below 0301 get hints only.
