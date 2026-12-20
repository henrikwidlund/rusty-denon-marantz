# Design

## Context

This is a backfill: the design describes the code as it is. See proposal.md for the scope.

Current State Analysis, measured at commit `aad53f3` (`main`):

Crate layout and features:

- Root `Cargo.toml`: six members under `crates/`, `edition = "2024"` (`:8`), `rust-version =
  "1.100"` (`:9`), `license = "MIT"` (`:10`), workspace lints (`:41-66`: `unsafe_code` and
  `non_ascii_idents` forbidden, `missing_docs`, `unwrap_used`, `pedantic`, `nursery` and `cargo`
  warn), `profile.embedded` (`:73`).
- `crates/denon-marantz/Cargo.toml`: features `:15-37` (default `telnet`, `http`, `discovery`;
  `telnet`, `https`, `discovery` and `heos` turn on `http`; `mdns` turns on `discovery`;
  `sensitive-logs` turns on `denon-marantz-heos?/sensitive-logs`; `serde` turns on
  `denon-marantz-proto/serde`), `exclude = ["/tests"]` (`:13`).
- `crates/denon-marantz-proto/Cargo.toml`: feature `serde` (`:20`), `exclude` of tests and
  benches (`:14`). `crates/denon-marantz-heos-proto/Cargo.toml:14`: the same `exclude`.
  `crates/denon-marantz-heos/Cargo.toml`: feature `sensitive-logs` (`:18`), `exclude` (`:13`).
  `denon-marantz-discovery` and `denon-marantz-shared` have no features.
- `crates/denon-marantz/src/lib.rs`: modules gated by feature (`:90-136`), re-exports
  (`:138-208`). `crates/denon-marantz-shared/src/lib.rs:1-3`: "The API is not stable".
- `clippy.toml` (15 lines): 11 disallowed methods (TCP connects of tokio and std; untimed writes,
  flush and shutdown of tokio). `deny.toml` (38 lines): license list, NCSA for `libfuzzer-sys`
  only, crates.io only.
- `.github/workflows/ci.yml` (257 lines): `lint` (`:22`, fmt, clippy, the feature loop at
  `:58`, docs, fuzz crate fmt and clippy at `:82-83`), `test` (`:85`, Linux and Windows on x64
  and arm64, the macOS jobs commented out, the `logs_hide` and `https` named tests at
  `:142-145`), `msrv` (`:147`), `embedded` (`:174`, aarch64 Linux), `coverage` (`:203`, 90 %
  of lines), `publish-dry-run` (`:233`). `audit.yml`: cargo audit and cargo deny for both lock
  files. `fuzz.yml`: each target for 60 s every week. `release.yml`: a tag on `main` with a
  passed CI run.
- `fuzz/Cargo.toml`: its own `[workspace]`, `publish = false`, depends on the three protocol
  crates; 14 targets. `scripts/update-locks.sh` (103 lines) updates both lock files and gives
  each one only the crates it has (`e742084`); as a maintenance tool it has no requirement.

Errors and config checks:

- `crates/denon-marantz/src/error.rs` (1023 lines): `ToneBlocker` (`:34`), `ConfigRule` with 18
  rules (`:58-103`) and texts (`:108-142`), `Error` with 37 variants, two of them for `heos`
  (`:157-350`), `request` (`:387-440`), the `is_*` helpers (`:460-652`). Without `heos`, a
  `Never` type takes the place of the HEOS error (`:352-381`).
- `crates/denon-marantz-heos/src/error.rs` (426 lines): `ConfigRule` (`:11`), `Error` (`:41`),
  helpers (`:123-211`).
- `crates/denon-marantz-proto/src/error.rs` (276 lines): `Argument` with 45 values (`:8-101`),
  `Error` (`:166-237`), `is_invalid_input` (`:243`). `crates/denon-marantz-heos-proto/src/error.rs`
  (121 lines): `Argument` (`:6`), `Error` (`:45`).
- Config checks: `TelnetConfig::check` (`telnet.rs:224`), `HttpConfig::check` (`http.rs:146`),
  `Pacing::check` and `Adaptive::check` (`pacer.rs:41`, `:103`), `DiscoveryConfig::check`
  (`discovery.rs:126`), `FollowUpRead::check` (`avr/follow_up.rs:93`), `HeosConfig::check`
  (`denon-marantz-heos/src/client.rs:110`), `HeosRetry::check` (`heos_link.rs:121`). Callers:
  `AvrBuilder::connect_in` (`avr.rs:3652-3678`), `discover_until` (`discovery.rs:339`), the
  mDNS searches (`discovery/mdns.rs:103`, `:160`), `identify_on` (`identify.rs:96`),
  `HttpClient::with_scheme` (`http.rs:226`), `Pacer::new` (`pacer.rs:166`),
  `Heos::connect_with` (`client.rs:206`).
- `crates/denon-marantz-shared/src/time.rs` (45 lines): `after` and `from_now` with a 30-year
  fallback (`:8-22`). `heos_link.rs:133-138`: the same rule for the start retries.

Logging:

- `crates/denon-marantz/src/log.rs:11-14` and `crates/denon-marantz-heos/src/log.rs:11-14`:
  error-level spans `avr` and `heos` with `id` and `host`, target the crate name.
- `avr.rs:2232`: `Avr::in_span` for the public reads; `avr.rs:3646-3647`: the connect in the
  span.
- `sensitive-logs`: `telnet.rs:1820`, `telnet.rs:2657-2660`,
  `denon-marantz-heos/src/worker.rs:963-986`.
- Warnings: `telnet.rs:2346-2353` (silent receiver), `heos_link.rs:180`, `avr.rs:3884`,
  `identify.rs:199`. The stable texts: `telnet.rs:2327-2328` and `:2343-2344`.
- `tracing` has no default features (`b58ebef`); in `denon-marantz`, it is a dependency of the
  `http` feature only (`75f3e4f`). The protocol crates and the shared crate do not depend on it.

## Goals / Non-Goals

**Goals:**

- A program builds only the parts it uses, and every supported feature set builds.
- An error tells the caller what to do: retry, fix the value, wait for a value, or give up.
- A wrong setting fails before anything reaches the receiver.
- Logs show what happened per receiver without personal data by default.

**Non-Goals:**

- A stable API for `denon-marantz-shared`.
- A log subscriber or a log format: the program chooses them.
- Error codes for each request; the helpers group errors by what the caller does.

## Decisions

### Public API

```rust
// denon_marantz
pub enum Error { Timeout { request, limit, sent }, Network { request, source, sent }, /* ... */ Heos(heos::Error) }
impl Error {
    pub fn request(&self) -> Option<&str>;
    pub const fn is_not_sent(&self) -> bool;
    pub const fn is_transient(&self) -> bool;
    pub const fn is_invalid_input(&self) -> bool;
    // is_timeout, is_network, is_unreachable, is_not_connected, is_blocked, is_state_unknown,
    // is_not_possible, is_unsupported, is_invalid_config, is_rejected, is_status,
    // is_forbidden, is_invalid_response
}
pub enum ConfigRule { TelnetZeroTime, /* ... */ HeosRetryZeroTime } // as_str() gives the text
```

Usage: `if error.is_not_sent() { send it again }`. No breaking change.

### Separate crates for the protocols

The protocol crates have no IO; see ADR 0002. The HEOS crates are separate and optional; see ADR
0018.

### One license

All crates are MIT; see ADR 0003.

### Config checks up front, with typed rules

Every entry point that takes a config checks it before it sends anything, `check()` is public on
all configs, and the configs are non-exhaustive (`3dbec0f`). A program starts from the default
and sets fields, so a new field is not a breaking change (README: the configs "can get new fields
in later versions").

### Huge times count as no limit

A time added to an `Instant` with `+` panicked for `Duration::MAX` in a background task
(`beeed97`). The shared `time` module adds with `checked_add` and falls back to about 30 years
(`fcdd0a5`).

### Logs in a span per receiver

A program with several receivers needs to tell their lines apart (reconstructed; not written down at
the time). Each `Avr` and each HEOS client has an error-level span with an id and the host
(`8f525fe`, `bf7ca82`, `d826fa8`). The span has the error level so that a filter for the whole crate
turns it on at every level (README, `8f525fe`).

### Low allocations with maintained parsers

See ADR 0020.

## Risks / Trade-offs

- [A feature set stops building] → the CI loop checks 11 feature sets of `denon-marantz`.
- [A new direct TCP call without a time limit] → clippy blocks it (`57ec939`,
  `3a1e1df`, `5bc51fc`, `3d824cb`).
- [A dependency with a license outside the list] → cargo deny fails in the audit workflow.
- [Personal data in logs] → the `logs_hide` tests run without `sensitive-logs` in CI.
- [A config time of `Duration::MAX`] → counts as no limit; no panic.
- [The macOS test jobs are turned off] → CI does not build or test on macOS, although the
  changelog lists macOS as a platform. A fault there shows only on a computer of a developer.
- [Error-level spans] → a filter for one module only, such as `denon_marantz::telnet`, does not
  turn on the span; the README says so.

## Migration Plan

Nothing to migrate: this change records the behavior at `aad53f3`. Verification target: the CI
jobs `lint` (with the feature loop), `test`, `msrv`, `embedded`, `coverage` and
`publish-dry-run`; the audit workflow; the unit tests of the error helpers and config checks;
the span tests in `crates/denon-marantz/tests` and `crates/denon-marantz-heos/tests`; the
`logs_hide` tests without `sensitive-logs`.

## Open Questions

None.
