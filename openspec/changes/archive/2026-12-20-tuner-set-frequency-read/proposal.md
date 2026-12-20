# Proposal

## Why

A program that sets a tuner frequency or a lettered preset over HTTP does not see the new band and
frequency in the state until some other read happens. This also hits `TunerControl::set_frequency`,
and `TunerControl::select_preset` on receivers that use the lettered form. The receiver sends no
events over HTTP, so the state stays wrong for an unknown time. The other analog tuner commands
(frequency up and down, band, preset, preset up and down) already read the tuner page after the
command. The two commands were left out by mistake, and the backfill wrote this down as the
requirement "A set frequency and a lettered preset are not read back" in the commands-over-http
capability.

## What Changes

- `TunerCommand::Frequency` and `TunerCommand::LetteredPreset` sent over HTTP read the tuner band
  and frequency after the command, as the other analog tuner commands do.
- The requirement "A set frequency and a lettered preset are not read back" is removed. A new
  requirement lists which tuner commands read the tuner page.

Not a breaking change: no public API changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `commands-over-http`: the exception for a set frequency and a lettered preset is removed; a new
  requirement names the tuner commands that read the tuner page.

## Impact

- Code: the read bits after a command in `crates/denon-marantz/src/command.rs` (`Reads::after`) and
  its unit test. Docs: the rustdoc of `Avr::http_send` and the README part on reads after commands.
- Protocols: no new line or request. The commands (`TFAN`, `TPAN` in the lettered form) and the
  tuner page read exist already and are in the protocol specs that the http-access change names.
- Receivers: those with an analog tuner, over HTTP, both brands. The lettered preset form is for
  older receivers, for example Marantz of 2011 and some Denon of 2011 to 2013. The tuner page is
  read only while the main zone plays the tuner. A receiver with no tuner never reads the page, as
  today.
- Dependencies: none.
