# Tasks

The phases touch different files and do not depend on each other, except phase 6.

## 1. CommApiVers as a number

- [x] 1.1 `comm_api_number` in `crates/denon-marantz-proto/src/spec.rs`, with rustdoc;
  `SpecGeneration::of` calls it; export from `denon-marantz-proto` and `denon-marantz`
- [x] 1.2 `DeviceInfo::comm_api_number` in `crates/denon-marantz-proto/src/device_info.rs` and
  `Info::comm_api_number` in `crates/denon-marantz/src/avr.rs`, with rustdoc
- [x] 1.3 Unit tests: `0301`, ` 300 `, `300` and `+301` give the number; `none`, an empty text,
  `abc` and `70000` give `None`; `SpecGeneration::of` agrees with
  `of_version(comm_api_number(..))`; the two methods

## 2. Busy answer of a HEOS device

- [x] 2.1 `Error::is_busy` in `crates/denon-marantz-heos/src/error.rs`, with rustdoc that names
  `is_transient` and `is_rejected`; `Error::is_transient` calls it
- [x] 2.2 Unit test: true for error 13 and 16, false for other failures, no connection and a full
  queue; the tests with the fake HEOS device assert `is_busy` for a busy answer

## 3. Shared pages of two sets

- [x] 3.1 `WebPages::intersection`, `BitAnd` and `BitAndAssign` in
  `crates/denon-marantz/src/avr/web_interface.rs`, with rustdoc; the type doc names `&`
- [x] 3.2 Unit test: shared pages, no shared page, `ALL`, `EMPTY`, `&` and `&=`

## 4. Text of an item

- [x] 4.1 `NowPlaying::has_text` in `crates/denon-marantz-heos-proto/src/types.rs`, with rustdoc;
  `NowPlaying::is_empty` calls it
- [x] 4.2 Unit test: each text alone gives true; blank texts give false; an item with only an
  image URL has no text and is not empty

## 5. Position in whole seconds

- [x] 5.1 Remove `Position::secs_at` from `crates/denon-marantz-heos/src/state.rs`
- [x] 5.2 The unit test checks `Position::ms_at` while the player plays, during a pause and at
  the length limit

## 6. Docs and checks

- [x] 6.1 `CHANGELOG.md`: `comm_api_number`, `Error::is_busy`, `WebPages::intersection` and
  `NowPlaying::has_text`
- [x] 6.2 README: the busy note of the HEOS client names `Error::is_busy`
- [x] 6.3 No docs/ARCHITECTURE.md change: no change to how the crates work together
- [x] 6.4 No fuzz target changes: no parser changes
- [x] 6.5 No manual test with a real receiver: no new line or request
- [x] 6.6 The verification lines of the project context pass

## Workflow follow-up

- Archive after the pull request has merged to `main`, and name the pull request here.
