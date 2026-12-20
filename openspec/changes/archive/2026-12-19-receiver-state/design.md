# Design

## Context

This is a backfill: the design describes the code as it is. See proposal.md for the scope.

Current State Analysis, measured at commit `aad53f3` (`main`):

- The state, with no IO, in `crates/denon-marantz-proto/src/state.rs` (4541 lines). Paths below
  are in `crates/denon-marantz-proto/src/`.
  - The module doc (`state.rs:1-14`) gives the rules for unknown and unreadable values.
  - `Setting` (`state.rs:56`, non-exhaustive), `Change` (`:204`, zone and setting, no value),
    `ZoneState` (`:213`, the source rules in the doc of `source` at `:258-272`) and
    `DeviceState` (`:315`).
  - `State::new(single_zone)` (`:558`) picks `PW` or `ZM` for the main zone power.
    `connection_started` (`:573`) forgets unfinished `CV` and sound mode lists.
    `take_follow_ups` (`:584`) gives the changes that a change causes. `main_playing_kind` is at
    `:602`.
  - `apply_source_name` (`:618`) has the order of the source name rules. `apply_message`
    (`:659`) applies a telnet event; zone 2 and zone 3 lines change only zone values.
    `apply_command` (`:790`) applies the line that a command writes. `apply_field` (`:1000`)
    applies an `AppCommand` value. `source_change` (`:1808`) clears now playing after a new
    main source; `source_names_change` (`:1827`) searches the HTTP source names again.
    `normalize_sound_mode` (`:1999`) and `volume_from_answer` (`:2027`) hold the text rules.
- Helpers in the same crate:
  - `NowPlaying` (`now_playing.rs`): `apply_net_audio_line` (`:137`) and `apply_hd_radio`
    (`:154`) read the `NSE` and `HD` texts.
  - `Volume::from_telnet` (`volume.rs:166`): `--`, `99`, `990` and `995` are the lowest volume;
    other texts that start with `99`, such as `991`, are not a volume (`from_telnet_clamped`, test
    at `volume.rs:299`).
  - `Source::from_name` (`source.rs:237`), `Source::is_same` (`:279`), and `playing_kind` from
    the source table (`:88`).
  - `SourceList` (`source_list.rs:69`); `update_at` (`:238`) leaves out `SOURCE` and keeps at most
    `MAX_SOURCES` 64 entries (`lib.rs:53`).
  - `Setting::quiet_changes` (`effects.rs:43`).
  - With feature `serde`, `Source` is stored as its display name and read with
    `Source::from_name` (`serde_text.rs:41`).
- The `Avr` side, in `crates/denon-marantz/src/`:
  - `Channels` (`channels.rs`) holds a `watch` of the state and a `broadcast` of the changes with
    `CHANGE_CAPACITY` 256 (`:8`). `modify` sends each change, then the follow-ups.
  - `Avr::state`, `changes`, `snapshot` and `with_state` (`avr.rs:1560`, `:1569`, `:1576`,
    `:1583`).
  - While telnet is open, a blank Audyssey or HDMI output value of an `AppCommand0300` answer
    does not clear a telnet value (`read_appcommand0300`, `avr.rs:3122`; Audyssey in `35e5f6b`,
    HDMI output in `8b4bff3`). Blank tone control values never clear (`blank_is_unknown: false`,
    `crates/denon-marantz-proto/src/appcommand/commands.rs:90`).
- Tests: 83 unit tests in `state.rs`; 7 in `source.rs`, 12 in `source_list.rs`, 11 in `volume.rs`,
  11 in `sound_mode.rs`, 10 in `effects.rs`, 8 in `now_playing.rs`, 1 in `channels.rs`, and 3 in
  `crates/denon-marantz-proto/tests/state_values.rs`. The `Avr` tests in
  `crates/denon-marantz/tests/avr.rs` and `telnet.rs` check the changes through the `Avr`.
- Fuzz targets: `telnet_state` (lines and HTTP source names into the state; ranges of names,
  levels and quick selects; toggles applied with `apply_command`; zone lines change no receiver
  value), `telnet_stream`, `appcommand_response`, `status_page`, `web_interface_pages`,
  `now_playing` (status pages and `NSE` lines into the state) and `sound_mode_list`.

## Goals / Non-Goals

**Goals:**

- Record how each source of values changes the one state, and what a program sees as changes.
- Record the text rules that make one value from telnet and from HTTP compare equal.

**Non-Goals:**

- The line format of telnet, the queries and when they are sent: see the `telnet` change.
- The HTTP reads and when they run: see the `http-access` change.
- Signal miss counting and signal hints: see the `signal-tracking` capability.
- What a receiver offers and `Info::absent`: see the `receiver-capabilities` capability.
- The setters: see the `controls` change.

## Decisions

### Public API

```rust
// denon_marantz_proto (no IO)
pub struct State; // new(single_zone), zone(zone) -> &ZoneState, device() -> &DeviceState,
                  // apply_message, apply_field, apply_command, connection_started,
                  // take_follow_ups, main_playing_kind
pub struct Change { pub zone: Option<Zone>, pub setting: Setting }
pub enum Setting { Power, Volume, Muted, Source, SoundMode, /* ... */ DiracSlot(u8) }
impl Setting { pub const fn quiet_changes(self, zone: Option<Zone>) -> &'static [Query] }

// denon_marantz, feature `http`
impl Avr {
    pub fn state(&self) -> watch::Receiver<State>;
    pub fn changes(&self) -> broadcast::Receiver<Change>;
    pub fn snapshot(&self) -> State;
    pub fn with_state<T>(&self, read: impl FnOnce(&State) -> T) -> T;
}
```

No breaking change: this records the API at `aad53f3`.

### One state, filled from every source

Telnet events, `AppCommand` answers, status pages and web interface pages all go through
`Channels::modify`, so every source tells its changes the same way (doc of `Channels`, `53cc29f`).
See ADR 0004 for why telnet keeps the state live and HTTP fills what telnet does not send.

### A change names the setting, not the value

A `Change` names the setting and the zone, and the subscriber reads the value from the state
(doc of `Change`, `state.rs:200-201`). A slow subscriber that gets `Lagged` loses only the list of
what changed: the state is still right (doc of `Avr::changes`). A `Change` without the value is
small and needs no allocation (reconstructed; not written down at the time).

### Telnet keeps the last value; HTTP replaces it

The module doc of `state.rs` (`state.rs:7-11`) gives the rule: a telnet event that cannot be read is
ignored, an `AppCommand` answer is a full snapshot (with the exceptions of the receiver-state
requirement "An HTTP answer is a full snapshot of its values"), and a signal text that cannot be
read makes the value unknown. A telnet event that the library cannot read is most likely a form of a
newer model, and the last value stays right until the next event; a signal that cannot be read must
not show an old format (reconstructed; not written down at the time). A main zone `PS` setting or an
`SSTTR` setting whose name or value the library does not know is kept as text in
`SoundSettings::other`, except the cases of the receiver-state requirements "Some sound setting
events are not kept as text" and "The sound settings that the state reads are not kept as text"; a
known value of that name removes the text, for `EFF`, `SWL` and `DIL` only a known number
(`SoundSettings::apply`, `crates/denon-marantz-proto/src/sound_settings.rs:211-232`). The names that
the state reads into its own values, such as `DYNEQ`, do not go there: they keep the last value
(`State::apply_sound_setting`, `crates/denon-marantz-proto/src/state.rs:1127-1201`).

### Source names

The receiver gives the name that the user gave a source over HTTP and the telnet name over telnet
(`0fe2a6f`). The state keeps the source itself, so that one source compares equal from both paths
(doc of `Source`, `fa21b33`). `SourceList::shown_name` gives the name to show. When a name fits
more than one source, the stored source can be wrong; the doc says so.

### Follow-up changes

A change that a line or an answer causes in another value (cleared now playing, a source found by
new names) comes after the change of that line or answer, in one `modify` call, so that a subscriber
sees the cause first (reconstructed; not written down at the time). On the rename path,
`source_names_change` clears now playing inside `source_change` before it adds the `Source`
follow-up, so the order there is `Sources`, `NowPlaying`, `Source` (`state.rs:1844`-`:1850`, test
at `:4067`).

## Risks / Trade-offs

Failure Mode Analysis (parsers of receiver input and the change channel):

- [A receiver sends a line the library cannot read] → the value stays; no panic. The fuzz
  targets `telnet_stream` and `telnet_state` cover it.
- [A receiver sends an unreadable `AppCommand` value] → the value becomes `None`; the fuzz target
  `appcommand_response` covers the parser.
- [A list without its end line] → the next connection forgets it; the earlier list stays.
- [Too many sources] → the list stops at 64 entries.
- [A slow subscriber] → `Lagged`; the state is still right. The sender never waits.
- [A user name that is the name of another source] → the stored source can be wrong. Documented.
- [Another client renames a source] → the source of a zone is searched again by its HTTP name.

## Migration Plan

Nothing to migrate. Verification target: the specs match the code at `aad53f3`, and
`openspec validate --specs --strict` passes.

## Open Questions

None.
