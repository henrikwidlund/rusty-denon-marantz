# ADR 0011 — A value is marked absent only after proven silence, and the caller stores the set

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-19                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | change `receiver-capabilities`; ADRs 0010, 0021; commits `91963a8`, `e26a873`, `c980014`, `1bf495e`, `92b83b9`, `1c43d2b`, `52c6b24`, `e60e220`; file `README.md` ("Telnet probe") |

## Context

The device information and the spec generation (ADR 0010) cannot tell every value that a model
lacks. The specs list many values for some models only, and not every model tells which ones it
has (README "Telnet probe"). A receiver does not answer a query for a value that it does not have,
so silence is the only sign (doc of `TelnetConfig::answer_quiet`).

Silence alone is not proof. A receiver also leaves a query without an answer when:

- the zone of the value is off, or the sound mode does not use the value (`91963a8`, `52c6b24`),
- the value depends on a signal and there is none (README "Telnet probe": most signal values stay
  unknown),
- the receiver is busy: on a busy stream, single queries go without an answer (`1c43d2b`, doc of
  `Setting::quiet_changes`; `c980014` for `DC?`),
- the query was not handled yet when the wait ended (`91963a8`, `e60e220`).

A value that is marked absent hides its control: `Info::offers` gives false for it (`91963a8`). A
wrong mark costs the user a control that works: `c980014` stopped marks of `DC?`, which a probe had
set by mistake on receivers that have it.

## Decision

**A value is marked absent only when the silence is proven. The caller stores the set and gives
it back at the next connect.**

1. **Order proof.** A query counts as handled only when the receiver answered a query that was
   written after it. The telnet probe sends the power query last for this (`91963a8`).
2. **Conditions.** A probe marks a value absent only if the main zone and the zone of the value
   were on (the power queries of zone 2 and zone 3 need only the main zone), and the sound mode
   surely answers the value, at the start and at the end of the probe (`91963a8`).
3. **Values that silence never proves absent.** Some values are present but often silent: most
   signal values, the values of the query group of older receivers, the channel volumes, the
   quick select names, the picture mode, the IMAX subwoofer mode, auto lip sync and the digital
   codec (`DC?`, `c980014`; doc of `Query::silence_proves_absent`). A probe never marks them, and
   `Probe::absent_after` drops old marks of them.
4. **Three misses for the signal values.** The telnet connection marks only HDR, the FRL rate
   and the extended colorimetry by itself: after three proven misses in a row while the main
   zone is on. A receiver that has them answers also without a signal. Any line of the value
   removes the mark (`e26a873`).
5. **The caller stores the set.** `Info::absent` is not serialized with `Info` (`92b83b9`). The
   caller stores `Probe::absent_after(stored)` and each change of `Avr::watch_absent`, and passes
   the set to `AvrBuilder::absent` or `Avr::set_absent` (`1bf495e`). See ADR 0021.
6. A value that a probe cannot check keeps what an earlier probe found (`91963a8`).

Alternatives considered:

- **Mark a value absent after one query without an answer.** Rejected: single misses happen on
  a busy stream (`1c43d2b`), and a mark hides a control (`91963a8`).
- **Mark a signal value absent only while a signal is there.** Rejected: a receiver that has
  the three values answers them also without a signal (`e26a873`), so no signal gate is needed.
- **Let the library store the set in a file.** Rejected: the library writes no files (ADR 0021).

## Consequences

**Positive**

- A caller can hide controls that the receiver does not have, without a list per model.
- The query lists of telnet leave out absent values (`91963a8`), so waits end sooner.

**Negative / costs**

- A probe takes many seconds and needs the main zone on (README "Telnet probe").
- Values in the "never absent" list stay offered on receivers that lack them.
- The answer to the last query is matched by its text, so in rare cases another power line can
  count as the proof. The caller can probe again (README "Telnet probe").
