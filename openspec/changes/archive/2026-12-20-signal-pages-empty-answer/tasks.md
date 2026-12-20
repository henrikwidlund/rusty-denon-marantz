# Tasks

## 1. Count only an answer with values

- [x] 1.1 `crates/denon-marantz/src/avr.rs`: the helper gives the `Answered0300` set
  (`update_signal_and_settings_with_answered`), `Answered0300::is_empty`
- [x] 1.2 `refresh_signal_pages_in` in `crates/denon-marantz/src/avr/start.rs`: the answer counts
  only when not empty, a page only when it was read
- [x] 1.3 Test `refresh_signal_pages_does_not_count_an_answer_without_values` in
  `crates/denon-marantz/tests/start.rs` (fails without 1.2)

## 2. Docs

- [x] 2.1 Rustdoc of `Avr::refresh_signal_pages`: an answer with only error items or no items has
  nothing that can be read
- [x] 2.2 README and docs/ARCHITECTURE.md: no change; they do not say when the method fails
- [x] 2.3 No fuzz target changes: no parser changes
- [x] 2.4 No `CHANGELOG.md` entry: the first release is not out, and its entries do not say when
  the method fails

## Workflow follow-up

- No pull request: the code is in commit `441f316` on `main`; archived after it was pushed.
