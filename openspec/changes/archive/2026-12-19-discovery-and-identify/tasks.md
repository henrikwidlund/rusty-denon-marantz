# Tasks

Backfill: the code exists at `aad53f3`. The tasks record what was checked. Groups 1 and 2 touch
disjoint files.

## 1. Discovery

- [x] 1.1 `crates/denon-marantz-discovery/src/ssdp.rs`, `mdns.rs`: search requests, answer and location parsing, the mDNS address choice; verified by the 18 unit tests of the crate and the fuzz targets `ssdp` and `mdns_address`
- [x] 1.2 `crates/denon-marantz/src/discovery.rs`, `discovery/mdns.rs`: SSDP search, location policy, kept devices, bounds, sort, `discover_until`, mDNS search and the join; verified by the 21 unit tests in these files and the 17 tests in `crates/denon-marantz/tests/discovery.rs`

## 2. Identification and ids

- [x] 2.1 `crates/denon-marantz/src/identify.rs`, `crates/denon-marantz-proto/src/device_info.rs`, `device_description.rs`, `brand.rs`, `zone.rs`: candidate ports, type proof, description, brand; verified by the 18 tests in `crates/denon-marantz/tests/identify.rs`, the unit tests of the proto files and the fuzz target `device_xml`
- [x] 2.2 `crates/denon-marantz/src/avr.rs` (builder, connect, `Info`, `verify`), `avr/start.rs` (`info_check`), `ids.rs`, `crates/denon-marantz-shared/src/host.rs`: host forms, update method, stored values, ids; verified by the tests in `crates/denon-marantz/tests/avr.rs` and `tests/start.rs` and the 7 unit tests in `ids.rs`

## 3. Integration

- [x] 3.1 Specs `discovery` and `receiver-identification` match the code at `aad53f3`; `openspec validate --changes --strict` and `--specs --strict` pass
- [x] 3.2 No `CHANGELOG.md` entry: no behavior changes

## Workflow follow-up

- Archived on adoption day as part of the OpenSpec backfill.
