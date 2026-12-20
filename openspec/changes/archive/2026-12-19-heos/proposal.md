# Proposal

## Why

A program that controls a receiver also wants to show and control what the receiver plays from a
music service, the queue, HEOS Favorites and quick selects. Telnet and HTTP give no queue or
position (reconstructed; not written down at the time). On a receiver that uses HEOS
for network audio, they do not give what plays either; the HEOS crates give it (README "What it
does"). The rules for the HEOS protocol, the client and how an `Avr` uses it were written in many
places: the code, the crate docs, the README and the commit messages. This backfill records them as
capabilities, measured at `aad53f3`.

## What Changes

- Records the existing behavior; no code changes.
- `heos-protocol`: the line decoder, the command lines and their checks, the encoding of values,
  answers with their status and failure details, typed and unknown events, values accepted in
  more forms, the now playing payload, the allowed controls and the event path without allocations.
- `heos-client`: the connect with its first read, one command at a time, the bounds of the
  queue, the time limits and the slow command limit, the busy retry, heartbeats, reconnects,
  the state of the players and its changes, the position, the events as received, and stop,
  close and drop.
- `heos-in-avr`: HEOS on receivers with `CommApiVers` 0301 or higher, the open in the background
  at the start, the tries after a failed start connect, the player found by address or serial
  number, the status, the player calls with their checks, the changes across reconnects,
  `heos_in_use`, and volume and mute that stay on telnet and HTTP.

## Capabilities

### New Capabilities

- `heos-protocol`: the HEOS CLI lines without IO: framing, commands, answers, events and values.
- `heos-client`: the async client of one HEOS device: connections, commands, state and changes.
- `heos-in-avr`: the HEOS player of a receiver, opened and used through an `Avr` (feature `heos`).

### Modified Capabilities

None.

## Impact

- Protocol: the HEOS CLI on TCP port 1255, as the HEOS CLI Protocol Specification 1.16 and 1.17
  describe it. Behavior that the specification does not describe comes from a tested receiver: the
  IP address in the player list, a negative position sent without a sign after AirPlay starts, an
  item without text when AirPlay starts, `&` sent as it is in payload text, one player for all
  zones, no event when the HEOS Favorites change (PR #1, `17d6c1b` (PR #2), `9382b9d`, and the crate
  docs of `denon-marantz-heos-proto` and `denon-marantz-heos`).
- Receivers: only receivers with `CommApiVers` 0301 or higher have HEOS; on others the status
  is "not supported" and nothing is sent.
- Crates: `denon-marantz-heos-proto` (serde, serde_json, thiserror; all MIT or Apache-2.0) and
  `denon-marantz-heos` (tokio, tracing, serde, thiserror, the shared crate). The feature `heos`
  of `denon-marantz` turns them on; it is off by default.
- No new dependencies. No breaking change.
