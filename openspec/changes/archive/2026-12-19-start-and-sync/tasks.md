# Tasks

Backfill: the code exists at `aad53f3`. The tasks record what was checked.

## 1. The start

- [x] 1.1 `crates/denon-marantz/src/avr/start.rs`: `StartOptions`, `Started`, the waits, the stop, the report, the background order and the video page rules; verified by the unit test in `start.rs` and the tests in `crates/denon-marantz/tests/start.rs`
- [x] 1.2 `crates/denon-marantz/src/avr.rs` (start entry): the `AppCommand0300.xml` requests and `AvrBuilder::background_pause`; verified by the order and settings tests in `crates/denon-marantz/tests/start.rs`

## 2. Integration

- [x] 2.1 Spec `start` matches the code at `aad53f3`; `openspec validate --changes --strict` and `--specs --strict` pass
- [x] 2.2 No `CHANGELOG.md` entry: no behavior changes

## Workflow follow-up

- Archived on adoption day as part of the OpenSpec backfill.
