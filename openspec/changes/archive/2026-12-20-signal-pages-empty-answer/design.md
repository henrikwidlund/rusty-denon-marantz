# Design

## Context

Current State Analysis at `66842fb`:

- `refresh_signal_pages_in` (`crates/denon-marantz/src/avr/start.rs:908`) sets
  `answered = matches!(appcommand0300, Ok((PageStatus::Read, _)))` (`start.rs:914`) and returns
  `Ok` when `answered`, or the video or channels page has values (`start.rs:925`). A channels page
  skipped with `SkipReason::AlreadyRead` has values by `PageStatus::has_values`.
- `read_appcommand0300` (`crates/denon-marantz/src/avr.rs:3122`) gives `PageStatus::Read` for every
  answer that parses (`avr.rs:3184`), with the commands whose items are not error items
  (`Answered0300`). `update_signal_and_settings_with_channels` (`avr.rs:3049`) keeps only whether
  the channels were in it.
- The rustdoc of `Avr::refresh_signal_pages` (`start.rs:901`) says `Error::NothingRead` comes "if
  all answered with nothing that can be read"; the living spec says an answer that parses counts as
  read, also with no values.
- Tests: `refresh_signal_says_when_nothing_was_read` (`crates/denon-marantz/tests/start.rs:1869`)
  covers a receiver with no `AppCommand0300.xml`;
  `refresh_signal_pages_keeps_the_channels_when_an_answer_leaves_them_out` (`start.rs:1582`)
  covers the skip of the channels page. No test has an answer without values.

## Goals / Non-Goals

**Goals:**

- `refresh_signal_pages` returns `Ok` only when it read a page or an item that is not an error item.

**Non-Goals:**

- The status that `Avr::update_signal_and_settings` and the start give for such an answer. They
  stay `PageStatus::Read`; a change there would touch the start and the telnet values that an
  answer replaces.
- When the channels page is read.

## Decisions

- The helper gives the `Answered0300` set instead of one bool, renamed
  `update_signal_and_settings_with_answered`; `Answered0300::is_empty` says that no item had values.
  `refresh_signal_pages_in` counts the answer only when the set is not empty, and counts a page only
  when its status is `PageStatus::Read`. The skip rule of the channels page is not changed.
- Alternative: `read_appcommand0300` gives `PageStatus::Unreadable` for such an answer. Rejected:
  it also changes the start, `update_signal_and_settings` and the handling of telnet values, which
  is more risk for a fix of one method.
- Alternative: keep the code and change the rustdoc. Rejected: the caller cannot see that nothing
  was read, and does not try again.

Public API: no signature changes. `Avr::refresh_signal_pages` (feature `http`) can return
`Err(Error::NothingRead)` in a case where it returned `Ok`. Not a breaking change in the types.

Bounds: none.

## Risks / Trade-offs

The change touches the `AppCommand0300.xml` and web interface reads (a risky surface).

- [A caller that treats every error as a lost receiver acts on `NothingRead`] → The rustdoc already
  names `NothingRead` for this case; it is not an unreachable error (`Error::is_unreachable` is
  false).
- [The channels page stays unread after an empty answer] → As today: reading it could clear the
  channels of a stream of objects. The next answer with values reads them.

No parser changes, so no fuzz target changes.

## Migration Plan

Verification target: the new test `refresh_signal_pages_does_not_count_an_answer_without_values` in
`crates/denon-marantz/tests/start.rs` with the fake receiver, and the existing signal page tests,
with the full CI check set (all feature sets). No manual test with a real receiver.
