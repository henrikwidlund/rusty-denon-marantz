# Proposal

## Why

A program that controls a receiver needs setters that are hard to misuse: a wrong number, a zone
that the receiver does not have, or a command that the receiver would ignore must fail before it is
sent, with an error that says why. The rules of the typed controls were written in many places: the
code, the rustdoc and the commit messages. This backfill records them as capabilities, measured at
`aad53f3`.

## What Changes

- Backfill of existing behavior, measured at `aad53f3`. No code changes.
- `zone-and-sound-controls`: when a setter returns, the zone check, the number checks, whole dB in
  zone 2 and zone 3, source and sound mode selection, the group of a reported sound mode, remote
  keys by brand, tone control, Audyssey and Dirac Live under a Dirac filter, the Auro block,
  steps at a limit, commands in the reported form, toggles, and raw commands.
- `device-video-tuner-controls`: the device setters with their number and brand checks, the
  guarded factory reset, the video setters, the tuner number checks, the form of the preset
  numbers, preset gaps, tuner requests, and finding a tuner.

## Capabilities

### New Capabilities

- `zone-and-sound-controls`: typed setters for each zone and for the sound, tone, Audyssey and
  Dirac Live settings.
- `device-video-tuner-controls`: typed setters for the whole receiver, the video settings and the
  tuner, and the tuner probe.

### Modified Capabilities

None.

## Impact

- Protocol: the telnet commands of the Denon and Marantz protocol specifications of all
  generations, sent on telnet or over `formiPhoneAppDirect.xml`. Proof of each text: the
  specifications, captures of a tested receiver, and the confirmed command list of a widely used
  app; see ADR 0012. Texts from a specification only are listed in the README under "Not tested"
  (PR #11). Rules beyond the specifications, with their commit: whole
  dB in zone 2 and zone 3 (`5a807be`), Neural:X and Virtual:X in the DTS Surround group
  (`e896ce0`), steps at the limit (`10c8839`), the tone control block (`7ec320e`), the Auro block
  (`041cc6e`), the preset gaps (`4d5e3b6`).
- Code: the control types in `crates/denon-marantz/src/` (`zone_control.rs`, `sound_control.rs`,
  `tone_control.rs`, `audyssey.rs`, `dirac.rs`, `device_control.rs`, `video_control.rs`,
  `tuner_control.rs`, `tuner_probe.rs`), `Avr::send`, `toggle` and `toggle_from` in `avr.rs`,
  and the command texts in `crates/denon-marantz-proto/src/`.
- No new dependencies. No breaking change.
