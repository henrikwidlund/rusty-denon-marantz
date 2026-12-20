# Tasks

This backfill records the behavior at `aad53f3`. The code exists; the tasks check that the specs
match it. Groups 1 and 2 touch disjoint files.

## 1. Receiver capabilities

- [x] 1.1 Check the generation, `supports`, `has_heos` and network preset requirements against `crates/denon-marantz-proto/src/spec.rs`; verify with its unit tests
- [x] 1.2 Check the features, ranges and quick select requirements against `capabilities.rs` and `zone_settings.rs` in `crates/denon-marantz-proto/src/`; verify with their unit tests and `crates/denon-marantz/tests/telnet.rs`
- [x] 1.3 Check the `offers`, zone, absent and tuner requirements against `Info` in `crates/denon-marantz/src/avr.rs` and `device_info.rs`; verify with the unit tests of `avr.rs` and `device_info.rs`
- [x] 1.4 Check the setting status requirements against `crates/denon-marantz/src/status.rs`; verify with its unit tests
- [x] 1.5 Check that the fuzz target `device_xml` covers the parser of `Deviceinfo.xml`; verify with `cargo clippy --locked --manifest-path fuzz/Cargo.toml --all-targets`

## 2. Telnet probe

- [x] 2.1 Check the probe, set, condition and never-absent requirements against `crates/denon-marantz/src/avr/probe.rs` and `crates/denon-marantz-proto/src/telnet/probe.rs`; verify with their unit tests and the `probe_` tests of `crates/denon-marantz/tests/telnet.rs`
- [x] 2.2 Check the `QuerySet` storage requirement against `telnet/query_set.rs`; verify with its unit tests and the `serde` feature

## 3. Integration

- [x] 3.1 Specs `receiver-capabilities` and `telnet-probe` match the code at `aad53f3`; `openspec validate --changes --strict` and `--specs --strict` pass
- [x] 3.2 No `CHANGELOG.md` entry: no behavior changes

## Workflow follow-up

- Archived on adoption day as part of the OpenSpec backfill.
