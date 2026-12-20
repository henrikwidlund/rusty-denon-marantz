# Design

## Context

This is a backfill: the design describes the code as it is. See proposal.md for the scope.

Current State Analysis, measured at commit `aad53f3` (`main`):

- The device information and the generation, in `crates/denon-marantz-proto/src/`:
  - `SpecGeneration::of` and `of_version` (`spec.rs:126`, `:135`), `supports` (`:173`),
    `allows_line` (`:194`) and `network_presets` (`:203`). The generations of each feature are in
    the `generations` table (`:97`).
  - `ValueRange` (`capabilities.rs:18`), `DeviceRanges::check` (`:211`), the one pass that reads
    features and ranges (`parse`, `:363`; features are `None` without the LFE entry),
    `DeviceFeatures` (`:632`) and `Query::listed_in` (`:773`).
  - `quick_select_slots` (`zone_settings.rs:40`) with `MAX_QUICK_SELECT` 6 (`:18`) and
    `DEFAULT_QUICK_SELECTS` 5 (`:22`).
  - `TunerInfo` is read in `device_info.rs:343`; a block without a `Control` value gives
    `Unknown`.
- `Info`, in `crates/denon-marantz/src/avr.rs` (4940 lines): the fields `reported_quick_selects`
  (`:405`), `zones` and `zone_count` (`:416`, `:421`), `features` and `ranges` (`:427`, `:431`),
  `absent` (`:465`, not serialized). `set_zone_count` (`:542`), `has_dab` (`:609`), `has_heos`
  (`:616`), `has_signal_check` (`:624`), `spec_generation` (`:633`), `supports` (`:640`),
  `offers` (`:651`), `offers_toggle` (`:660`), `offers_command` (`:686`), `offers_line`
  (`:714`), `has_zone` (`:722`), `quick_select_slots` (`:741`), `allows_quick_select` (`:749`).
  The rule of `offers` is the copyable `Offered` (`:4063`, `has_zone` at `:4117`).
- The `Avr` calls: `set_absent` (`avr.rs:1405`), `watch_absent` (`:1439`), `tuner_info`
  (`:1450`), `Avr::zone` (`:2629`), `AvrBuilder::absent` (`:3583`). The telnet connection raises
  `reported_quick_selects` before it tells the change (`telnet.rs:593`, called at `:2670`).
- `Avr::setting_status` (`status.rs:129`) and the rule loop `status_of` (`status.rs:169`), with
  the rules of `BLOCK_RULES` (`crates/denon-marantz-proto/src/effects.rs:110`).
- The probe, in `crates/denon-marantz/src/avr/probe.rs`: `FirmwareIds` (`:28`), `Probe` (`:70`),
  `absent_after` (`:142`), `Avr::firmware` (`:166`), `Avr::telnet_probe` (`:223`), `sort_values`
  (`:291`). The conditions are in `crates/denon-marantz-proto/src/telnet/probe.rs`:
  `silence_proves_absent` (`:53`), `silence_can_prove_absent` (`:72`), `silent_while_present`
  (`:78`), `OPTIONAL_SIGNAL` (`:98`). `QuerySet` and its serde form are in `telnet/query_set.rs`.
- Tests: unit tests in `spec.rs` (8), `capabilities.rs` (8), `zone_settings.rs` (11),
  `device_info.rs` (13), `telnet/probe.rs` (6), `telnet/query_set.rs` (3), `status.rs` (6),
  `avr/probe.rs` (6) and `avr.rs` (28); the whole probe through the `Avr` in
  `crates/denon-marantz/tests/telnet.rs`. Fuzz target: `device_xml` (the parser of
  `Deviceinfo.xml` and the description).

## Goals / Non-Goals

**Goals:**

- One rule, for the library and the caller, for what a receiver has.
- A probe that never marks a present value absent from silence alone, and never writes.

**Non-Goals:**

- When telnet sends the queries and how it matches answers: see the `telnet` change and the
  `telnet-queries-and-pacing` capability. The probe uses those waits.
- How telnet counts the misses of the three optional signal values: see the `signal-tracking`
  capability. This change records only that they are the only signal values that can be absent.
- How `Deviceinfo.xml` is fetched, and how `Info` is built and stored between runs: see the
  `discovery-and-identify` change.
- The setters that use these checks: see the `controls` change.

## Decisions

### Public API

```rust
// denon_marantz (feature `http` for the Avr calls)
impl Info {
    pub fn spec_generation(&self) -> SpecGeneration;
    pub fn supports(&self, feature: SpecFeature) -> bool;
    pub fn has_heos(&self) -> bool;
    pub fn offers(&self, query: Query) -> bool;
    pub fn offers_toggle(&self, toggle: Toggle) -> bool;
    pub fn offers_command(&self, zone: Zone, command: &Command<'_>) -> bool;
    pub fn offers_line(&self, line: &str) -> bool;
    pub const fn quick_select_slots(&self) -> u8;
    pub fn allows_quick_select(&self, slot: u8) -> bool;
}
impl Avr {
    pub fn set_absent(&self, absent: QuerySet);
    pub fn watch_absent(&self) -> watch::Receiver<QuerySet>;            // feature `telnet`
    pub async fn telnet_probe(&self, limit: Duration) -> Result<Probe, Error>; // feature `telnet`
    pub fn firmware(&self) -> FirmwareIds;
    pub fn setting_status(&self, feature: Feature) -> SettingStatus;
}
impl Probe {
    pub fn absent_after(&self, stored: QuerySet) -> QuerySet;
    pub fn firmware_changed(&self, now: &FirmwareIds) -> Option<bool>;
}
```

No breaking change: this records the API at `aad53f3`.

### What the documents do not say counts as present

See ADR 0010. A missing list, an unknown generation or an unknown zone count removes only its own
filter; the other sources still filter (README "What the receiver offers"). A wrong "absent" hides a
working control (`ebec57a` fixed such a case for the quick selects). A wrong "present" costs one
query without an answer (reconstructed; not written down at the time).

### Absent values need proof

See ADR 0011. The probe proves the order with the power query last, checks the zones and the sound
mode at both ends, and leaves out the values that are often silent. The caller stores the set.

### The probe sends only read queries

See ADR 0012. It sends only the query texts of the query table and the power query (`ZM?` or `PW?`).

### Quick selects

The listed count can be lower than what the receiver accepts, so a listed count from 1 to 4 counts
as 5; a listed 0 uses no default, so only the quick selects that telnet reports count (`cd4739a`). A
quick select that telnet reports raises the count up to 6 (`cd4739a`); `Info` keeps it, and the
telnet connection raises it, since `ebec57a`.

### Setting status

`setting_status` uses the same `BLOCK_RULES` as the typed controls, so the caller sees the same
answer before a call as the control gives (ADR 0014; `93ea570`, doc of `Avr::setting_status`),
except the bass and treble changes, the tactile channel setters and the Auro setters. A bass or
treble change does not use the rule that tone control off blocks it: it turns tone control on first
and is refused by a rule only when it must do so while the state shows a Dirac filter (ADR 0014,
point 4). The tactile channel setters send without the check (ADR 0014), and so do the Auro setters
on a receiver whose device information does not offer the Auro-Matic preset: `setting_status` gives
`Unsupported` there, and the setters send without the sound mode check.

## Risks / Trade-offs

Failure Mode Analysis (parsers of the device information, the probe):

- [`Deviceinfo.xml` is wrong for a model] → a value or a control is lost until someone reports it;
  the README lists the rules that no receiver test has checked.
- [`Deviceinfo.xml` is broken or huge] → the HTTP client limits the size of an answer (see the
  `http-access` change), and the fuzz target `device_xml` covers the parser.
- [The receiver is busy during the probe] → a value without an answer goes to `unknown` unless the
  order is proven; the stored set keeps what an earlier probe found.
- [A power line of another client ends the probe early] → rare; the value can be marked absent.
  Documented at `Probe::complete`; the caller can probe again.
- [The firmware changes] → `firmware_changed` tells the caller to probe again.
- [A stored set from a newer library] → unknown texts are skipped.

## Migration Plan

Nothing to migrate. Verification target: the specs match the code at `aad53f3`, and
`openspec validate --specs --strict` passes.

## Open Questions

None.
