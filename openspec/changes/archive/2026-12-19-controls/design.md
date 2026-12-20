# Design

## Context

This is a backfill: the design describes the code as it is. See proposal.md for the scope.

Current State Analysis, measured at commit `aad53f3` (`main`):

- The `Avr` entry points, in `crates/denon-marantz/src/avr.rs`: `Avr::send` (`:2483`, telnet when
  open, else HTTP), `toggle` (`:2505`), `toggle_from` (`:2526`), `http_send` (`:2581`, a query
  gives `QueryNeedsTelnet`), `zone` (`:2629`, `NoSuchZone`), `tone`, `audyssey`, `sound`,
  `device`, `tuner` and `video` (`:2639`-`:2674`), `dirac` (`:2685`, `DiracNotSupported`).
  `telnet_send` (`:2421`) and `http_send` both call `encode_checked`
  (`crates/denon-marantz/src/command.rs:28`), which checks the text and `Info::ranges` and maps
  the errors (`Error::from_command`, `error.rs:656`).
- The controls, in `crates/denon-marantz/src/`:
  - `ZoneControl` (`zone_control.rs:63`): the setters, the sound mode zone check, the key
    presses and the macros for one-value settings.
  - `SoundControl` (`sound_control.rs:38`): the Auro check, `set_mdax` (`:148`),
    `set_subwoofer` (`:164`) and the center width forms (`:183`). The forms come from
    `SoundSettings::subwoofer_value` and `mdax_value`
    (`crates/denon-marantz-proto/src/sound_settings.rs:274`, `:285`).
  - `ToneControl` (`tone_control.rs:25`): `set_enabled` (`:41`) and `change` (`:127`), which
    turns tone control on first.
  - `Audyssey` (`audyssey.rs:25`) and `Dirac` (`dirac.rs:16`); the slot name search is
    `DeviceState::dirac_filter_named` (`crates/denon-marantz-proto/src/state.rs:521`).
  - `DeviceControl` (`device_control.rs:71`) with the reset key (`RESET_KEY_LIFETIME` 60 s,
    `:19`; `reset_key` `:330`, `factory_reset` `:343`).
  - `VideoControl` (`video_control.rs:22`), `TunerControl` (`tuner_control.rs:24`, the preset
    form rule `preset_form` at `:368`) and `probe_tuner` (`tuner_probe.rs:42`).
- The protocol crate: the sound mode codes and groups (`sound_mode.rs:290`, `guess_from_raw`
  `:331`), `SoundModeGroup::from_list_name` (`sound_mode_list.rs:74`), the zone volume rule
  (`telnet/command.rs:327`), the whole dB rule for the volume limit, the power on volume and the
  fixed volume (`zone_settings.rs:333`), the tuner presets (`tuner.rs:164`) and the lettered
  preset texts (`tuner.rs:656`).
- Tests: `crates/denon-marantz/tests/http_commands.rs` (46 tests), `tests/avr.rs`,
  `tests/telnet.rs` and `tests/tuner_probe.rs` (9); unit tests in `device_control.rs` (4),
  `sound_control.rs` (1), `tuner_probe.rs` (1), and in the proto crate `sound_mode.rs` (11),
  `sound_mode_list.rs` (17), `tuner.rs` (15) and `telnet/command.rs`. Fuzz targets:
  `command_text` (command lines with caller text), `telnet_state` (toggles applied with
  `apply_command`) and `sound_mode_list` (list lines, `from_list_name` and group codes).

## Goals / Non-Goals

**Goals:**

- Typed setters that check numbers, zones, brands and text before anything is sent.
- Refuse a command that the state shows the receiver would ignore, with an error that names why.

**Non-Goals:**

- The line format, pacing and queueing of commands: see the `telnet` change.
- The HTTP command path and the reads after a command: see the `http-access` change.
- What a receiver offers (`Info::offers_command`) and `setting_status`: see the
  `receiver-capabilities` change.
- HEOS playback controls: see the `heos` change.

## Decisions

### Public API

```rust
// denon_marantz, feature `http`
impl Avr {
    pub fn zone(&self, zone: Zone) -> Result<ZoneControl<'_>, Error>;
    pub const fn tone(&self) -> ToneControl<'_>;
    pub const fn audyssey(&self) -> Audyssey<'_>;
    pub fn dirac(&self) -> Result<Dirac<'_>, Error>;
    pub const fn sound(&self) -> SoundControl<'_>;
    pub const fn device(&self) -> DeviceControl<'_>;
    pub const fn video(&self) -> VideoControl<'_>;
    pub const fn tuner(&self) -> TunerControl<'_>;
    pub async fn send(&self, zone: Zone, command: Command<'_>) -> Result<(), Error>;
    pub async fn toggle(&self, toggle: Toggle) -> Result<Command<'static>, Error>;
    pub async fn toggle_from(&self, state: &State, toggle: Toggle) -> Result<Command<'static>, Error>;
}
pub async fn probe_tuner(host: &str, timeout: Duration) -> TunerInfo; // feature `telnet`
```

Usage: `avr.zone(Zone::Zone2)?.set_volume_db(-40.0).await?`. No breaking change: this records the
API at `aad53f3`.

### Setters return when the command is written

See ADR 0015. No setter waits for an echo; the new value comes in `Avr::changes`.

### Refuse what the receiver would ignore

See ADR 0014. The checks use the state and the same `BLOCK_RULES` as `setting_status`. When the
state does not know the deciding value, the command is sent. `Avr::send` sends a command
without these checks.

### Commands in the reported form

Some settings have two command forms by model (`PSMDAX MID` or `MED`, `PSSWR` or `CVSW`, `PSCEN`
or `PSCEW`). The setter uses the form that the receiver reported. Before a report, center width
sends both forms and the receiver drops the one it does not know (doc of
`SoundControl::set_center_width`, `25c6ffa`).

### The factory reset key

A factory reset cannot be undone (doc of `DeviceControl::factory_reset`). A key that is fresh,
single use and not copyable makes a reset by mistake, for example from a retry loop, unlikely
(reconstructed; not written down at the time). The key came with the reset setter in `60ac0ab`.

### The preset form

Older receivers use lettered (`A1`) or numbered (`01`) presets by model, so the generation does
not tell. The setter needs a reported form or a form from the caller there, and refuses to guess
(doc of `TunerControl::select_preset`, `3b9712e`, `7c6df8b`).

## Risks / Trade-offs

Failure Mode Analysis (command text from callers, state checks):

- [A caller passes text with a control character or a too long name] → `InvalidCommand`; the fuzz
  target `command_text` covers the encoder.
- [The state is old when a block check runs] → a command can be refused or sent wrongly until
  the receiver reports the change; the caller can use `Avr::send`.
- [A step at a limit] → sent anyway; the receiver ignores it.
- [The receiver ignores a command] → the setter returns `Ok`; documented on each control.
- [A probe of the tuner while the source is not the tuner] → `Unknown`, never `Absent`.

## Migration Plan

Nothing to migrate. Verification target: the specs match the code at `aad53f3`, and
`openspec validate --specs --strict` passes.

## Open Questions

None.
