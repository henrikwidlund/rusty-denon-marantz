# Design

## Context

Current State Analysis at `8203005`:

- `SpecGeneration::of` (`crates/denon-marantz-proto/src/spec.rs:126`) parses the trimmed
  `CommApiVers` text as `u16` inline (`spec.rs:128`) and calls `SpecGeneration::of_version`
  (`spec.rs:135`). The text is public as `DeviceInfo::comm_api_version`
  (`crates/denon-marantz-proto/src/device_info.rs:19`) and `Info::comm_api_version`
  (`crates/denon-marantz/src/avr.rs:384`). 0 public functions give the number.
- The HEOS client error has 11 public `is_*` helpers (`crates/denon-marantz-heos/src/error.rs`).
  `Error::is_transient` (`error.rs:166`) finds a busy answer with the private function
  `is_busy(failure)` (`error.rs:215`), which the worker also uses for the busy retry.
- `WebPages` (`crates/denon-marantz/src/avr/web_interface.rs:99`) has `intersects`
  (`web_interface.rs:126`) and `union` (`web_interface.rs:138`), and the operators `|`
  (`web_interface.rs:162`) and `|=` (`web_interface.rs:170`). It has 0 ways to get the shared
  pages.
- `NowPlaying::is_empty` (`crates/denon-marantz-heos-proto/src/types.rs:347`) checks 5 texts:
  song, station, album, artist and image URL. It has 2 callers in the client crates
  (`crates/denon-marantz-heos/src/worker.rs:858`, `crates/denon-marantz/src/heos_link.rs:243`).
- `Position` (`crates/denon-marantz-heos/src/state.rs`) has `ms_at` (`state.rs:93`), `secs_at`
  (`state.rs:110`) and `duration_secs` (`state.rs:121`). `secs_at` has 0 callers outside its unit
  test (4 calls, `state.rs:614-641`).

## Goals / Non-Goals

**Goals:**

- One rule in the library for the `CommApiVers` number, the busy answer, the shared pages and
  the text of an item, so that a program does not repeat them.
- No rounding rule for whole seconds in the library.

**Non-Goals:**

- `is_busy` on the error of `denon-marantz`. It carries the HEOS error, and a program reads it
  from there.
- A change of what counts as an empty item or as a transient error.
- A typed version value in place of the `CommApiVers` text.

## Decisions

**A free function plus methods for the number.** `comm_api_number` is next to `SpecGeneration` in
the proto crate, and `SpecGeneration::of` calls it, so the generation and the number always follow
the same rule. `DeviceInfo::comm_api_number` and `Info::comm_api_number` call it for the stored
text. Alternative: only the methods. Rejected: a program that has the text from another place (a
stored value, a log) would repeat the rule.

**`Error::is_busy` is a method on the error and uses the private function.** The worker keeps the
private function, because it holds a failure and not an error. Alternative: make the private
function public. Rejected: the other helpers are methods of `Error`, and a caller holds an
`Error`.

**`intersection` next to `union`, with `&` and `&=`.** `WebPages` already has `|` and `|=` for
`union`, so the operators for the shared pages match.

**`has_text` leaves the image URL out, `is_empty` keeps it.** `is_empty` is `!has_text()` and a
blank image URL, so its result does not change and the two callers need no change.

**`secs_at` is removed, not changed to round down.** `ms_at` already gives the value with the
length limit, and `duration_secs` gives the length in whole seconds. Alternative: keep `secs_at`
and round down. Rejected: it has no caller, and the right rounding depends on what the program
shows.

Public API:

```rust
// denon-marantz-proto, also exported by denon-marantz. No feature.
pub fn comm_api_number(text: &str) -> Option<u16>;
impl DeviceInfo<'_> {
    pub fn comm_api_number(&self) -> Option<u16>;
}

// denon-marantz, feature `http`.
impl Info {
    pub fn comm_api_number(&self) -> Option<u16>;
}
impl WebPages {
    pub const fn intersection(self, other: Self) -> Self;
}
impl std::ops::BitAnd for WebPages { /* ... */ }
impl std::ops::BitAndAssign for WebPages { /* ... */ }

// denon-marantz-heos.
impl Error {
    pub const fn is_busy(&self) -> bool;
}

// denon-marantz-heos-proto.
impl NowPlaying<'_> {
    pub fn has_text(&self) -> bool;
}

assert_eq!(comm_api_number(" 0301 "), Some(301));
if avr.info().comm_api_number().is_some_and(|number| number >= 301) { /* ... */ }
let both = missing.web_pages & WebPages::of(VIDEO_SIGNAL_PATH);
if error.is_busy() { /* the device answered; try later */ }
if now_playing.has_text() { /* show the texts */ }
let secs = position.ms_at(Instant::now()) / 1000;
```

Breaking change: `Position::secs_at` is removed. The other items only add API.

Bounds: none. The change adds no queue, time limit, retry or interval.

## Risks / Trade-offs

The change touches no risky surface: no connection, pacing, read, task or parser changes.
`NowPlaying::is_empty` is used on the HEOS event path, and its result does not change.

- [`is_empty` changes its result and a player shows an empty item] → `is_empty` is defined by
  `has_text` and the image URL; the unit tests keep each old case and add the item with only an
  image URL.
- [`SpecGeneration::of` and `comm_api_number` drift apart] → `of` calls `comm_api_number`; a unit
  test compares both for each case.
- [A program used `secs_at`] → The crates are not published, and the changelog never listed it.

No parser changes, so no fuzz target changes.

## Migration Plan

A program that called `Position::secs_at` divides `Position::ms_at` by 1000 with the rounding it
wants.

Verification target: unit tests in the changed files (`spec.rs`, `device_info.rs`, `avr.rs`,
`web_interface.rs`, `error.rs` and `state.rs` of the HEOS client, `types.rs`) and the tests with
the fake HEOS device (`crates/denon-marantz-heos/tests/client.rs`), with the full CI check set
(all feature sets). Manual test with a real receiver: not needed; the change adds no
line or request.
