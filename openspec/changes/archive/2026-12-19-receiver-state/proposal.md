# Proposal

## Why

A program that controls a receiver must show what the receiver does: power, volume, source, sound
mode, the signal and many settings, for each zone. The receiver reports these values in several
forms: telnet events, `AppCommand` answers, status pages and web interface pages. The rules that
turn them into one typed state, and the rules for the changes that a program sees, were written in
many places: the code, the rustdoc and the commit messages. This backfill records them as a
capability, measured at `aad53f3`.

## What Changes

- Backfill of existing behavior, measured at `aad53f3`. No code changes.
- `receiver-state`: one state per receiver, values that are unknown until reported, one change
  for each changed value with the follow-up changes after it, the bound of the change channel,
  unreadable text from telnet and from HTTP, power by zone, volume and sound mode texts, how a
  source name becomes a source, the source list, now playing after a source change, the channel
  list, values that the receiver changes without telling, and a copy of the state with sent
  commands.

## Capabilities

### New Capabilities

- `receiver-state`: the typed state of a receiver and its changes, filled from telnet and HTTP.

### Modified Capabilities

None.

## Impact

- Protocol: the telnet events of the Denon and Marantz protocol specifications of all generations,
  the `AppCommand.xml` and `AppCommand0300.xml` answers, the status pages of older receivers and
  the web interface pages. Rules that the specifications do not give, with their commit: the
  old lowest volume codes (`2cd9805`), the blank sound mode (`7b41d64`), zone lines and
  unfinished lists (`dab6dcf`), `SOURCE` in the source list (`8beb169`), the cleared now playing
  (`0d91421`), and the blank Audyssey values (`35e5f6b`) and HDMI output values (`8b4bff3`).
- Code: `crates/denon-marantz-proto/src/state.rs` and its helpers (source, source list, volume,
  sound mode, effects), and the change channel of `crates/denon-marantz/src/channels.rs`.
- No new dependencies. No breaking change.
