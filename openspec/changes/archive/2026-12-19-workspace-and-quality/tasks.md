# Tasks

This backfill records the behavior at `aad53f3`. The code exists; the tasks check that the specs
match it. Groups 1, 2 and 3 touch disjoint files.

## 1. Crate layout and features

- [x] 1.1 Check the crate, feature and platform requirements against the root `Cargo.toml`, `crates/*/Cargo.toml` and the crate docs in `crates/*/src/lib.rs`; verify with the feature loop of the CI job `lint`
- [x] 1.2 Check the lint, dependency and lock file requirements against `clippy.toml`, `deny.toml`, `fuzz/Cargo.toml`, `scripts/update-locks.sh` and `.github/workflows/`; verify with the CI jobs `lint`, `msrv`, `embedded` and `publish-dry-run` and the audit workflow

## 2. Errors and config checks

- [x] 2.1 Check the error and helper requirements against the four `error.rs` files; verify with their unit tests
- [x] 2.2 Check the config check requirements against each `check` and its callers; verify with the config tests in `telnet.rs`, `http.rs`, `pacer.rs`, `discovery.rs`, `avr/follow_up.rs`, `heos_link.rs`, `crates/denon-marantz/tests/heos.rs` and `denon-marantz-heos/src/client.rs`
- [x] 2.3 Check the overflow requirement against `crates/denon-marantz-shared/src/time.rs`; verify with its unit tests

## 3. Logging

- [x] 3.1 Check the span requirements against both `log.rs` files and `Avr::in_span`; verify with the span tests in `crates/denon-marantz/tests` and `crates/denon-marantz-heos/tests`
- [x] 3.2 Check the `sensitive-logs` and warning requirements against `telnet.rs`, `heos_link.rs`, `identify.rs`, `avr.rs` and `denon-marantz-heos/src/worker.rs`; verify with the `logs_hide` tests in CI without `sensitive-logs`

## 4. Integration

- [x] 4.1 Specs `crate-layout-and-features`, `errors-and-config-checks` and `logging` match the code at `aad53f3`; `openspec validate --changes --strict` and `--specs --strict` pass
- [x] 4.2 No `CHANGELOG.md` entry: no behavior changes

## Workflow follow-up

- Archived on adoption day as part of the OpenSpec backfill.
