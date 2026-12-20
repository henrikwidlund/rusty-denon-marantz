# Design

## Context

Current State Analysis at `66842fb`:

- `Error::InvalidJson` (`crates/denon-marantz-heos-proto/src/error.rs:59`) has the `Display` text
  "invalid JSON: {what}". `what` is the serde_json message, which can quote a value of the line
  (for example `invalid type: string "Private Song", expected a sequence`).
- `LogError` (`crates/denon-marantz-heos/src/worker.rs:976`) hides `what` without `sensitive-logs`.
  It is used by the 5 debug lines of the worker for answers and events that are not valid.
- 4 log lines show the error with its plain `Display` text: the connect tries of the HEOS start in
  `crates/denon-marantz/src/heos_link.rs:170`, `:177` and `:180` (warn), and the reconnect in
  `worker.rs:340`. A connect fails with this error when the first read of the players is not valid
  (the `Invalid` arm of `PlayersError`, `worker.rs:163`).
- The test `logs_hide_the_text_of_an_answer_that_is_not_valid`
  (`crates/denon-marantz-heos/tests/client.rs:1222`) covers the worker lines only.

## Goals / Non-Goals

**Goals:**

- No log line of the library and no `Display` text of a JSON error quotes the line, without
  `sensitive-logs`.

**Non-Goals:**

- The texts of `Error::Failed`: they come from the HEOS error message (an error code and its text),
  not from a value of the program or the account.

## Decisions

- Change the `Display` text in the protocol crate, so that every log line and every program that
  logs the error gets the safe text. `LogError` shows `what` with `sensitive-logs`, so the worker
  lines keep the full text that the logging capability asks for with the feature.
- Alternative: a public log wrapper in `denon-marantz-heos`, used at the 4 log sites. Rejected: a
  program that logs the error it gets still logs the text, and each new log site must remember the
  wrapper.
- Alternative: a private copy of `LogError` in `heos_link.rs`. Rejected: two copies of one rule,
  and the reconnect line stays open.

Public API: no type or signature changes. The `Display` text of `InvalidJson` changes. Features:
none needed; `sensitive-logs` of `denon-marantz-heos` (turned on by `sensitive-logs` of
`denon-marantz`) shows `what` in the worker lines. Not listed as breaking: no release yet.

Bounds: none.

## Risks / Trade-offs

The change touches the HEOS connection logs (a risky surface).

- [A developer loses the parser message in a log without `sensitive-logs`] → The line and column
  stay; the `what` field has the message, and `sensitive-logs` logs it in the worker lines.
- [The connect logs keep no parser message even with `sensitive-logs`] → Accepted; the worker debug
  line of the same answer has it.

No parser changes, so no fuzz target changes.

## Migration Plan

Verification target: the unit test of the `Display` text in `error.rs` and the two log tests in
`crates/denon-marantz-heos/tests/client.rs` (one without and one with `sensitive-logs`), with the
full CI check set (all feature sets). No manual test with a real receiver.
