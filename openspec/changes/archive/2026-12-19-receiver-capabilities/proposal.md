# Proposal

## Why

Denon and Marantz receivers differ by model, brand and year. A program that controls one must know
which controls to show, which values to expect and whether a setting can change now. The library
knows this from the device information, the protocol spec generation, and probes of the receiver,
but the rules were written in many places: the code, the rustdoc, the README and the commit
messages. This backfill records them as capabilities, measured at `aad53f3`.

## What Changes

- Backfill of existing behavior, measured at `aad53f3`. No code changes.
- `receiver-capabilities`: the spec generation from `CommApiVers` and the brand, `supports`,
  `has_heos`, the `offers` family, the features and ranges of `Deviceinfo.xml` and the range
  checks, the quick select count, the zones, `Info::absent` and how the caller sets it, the tuner
  of the device information, the network audio presets of a generation, and `setting_status`.
- `telnet-probe`: the probe of the values that a receiver lacks, its conditions, its result sets,
  the values that silence never proves absent, the set to store after a probe, the firmware ids
  and the stored form of a set of queries.

## Capabilities

### New Capabilities

- `receiver-capabilities`: what a receiver has and what can change now, before anything is sent.
- `telnet-probe`: finding the values that a receiver lacks on telnet, with proof, for storage.

### Modified Capabilities

None.

## Impact

- Protocol: `Deviceinfo.xml` (`CommApiVers`, the listed `AppCommand` queries, features, ranges,
  zones, quick selects and tuner), and the telnet queries of the query table, which come from the
  Denon and Marantz protocol specifications of each generation. The probe sends only the query
  texts of the query table and the power query (see ADR 0012). Rules beyond the documents, with
  their commit: four listed quick selects that accept five (`cd4739a`), a tuner that is only linked
  (`2e1c692`), the digital codec that is often silent (`c980014`), and the three optional signal
  values that a probe may mark absent (`e26a873`).
- Code: `Info` and its methods in `crates/denon-marantz/src/avr.rs`, `status.rs`,
  `crates/denon-marantz/src/avr/probe.rs`, and in `crates/denon-marantz-proto/src/` the files
  `spec.rs`, `capabilities.rs`, `zone_settings.rs`, `device_info.rs`, `telnet/probe.rs` and
  `telnet/query_set.rs`.
- No new dependencies. No breaking change.
