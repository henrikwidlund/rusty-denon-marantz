# Tasks

## 1. Error text

- [x] 1.1 `Display` of `InvalidJson` in `crates/denon-marantz-heos-proto/src/error.rs` shows only
  the line and column; the rustdoc of the variant and of `what` says that `what` can quote the line
- [x] 1.2 Unit test in `error.rs`: the text has no quote of the line, `what` has it (fails without
  1.1)

## 2. Logs

- [x] 2.1 `LogError` in `crates/denon-marantz-heos/src/worker.rs` shows `what` with `sensitive-logs`
- [x] 2.2 Tests in `crates/denon-marantz-heos/tests/client.rs`: the debug and trace logs hide the
  text without `sensitive-logs`, and the debug log shows it with the feature

## 3. Docs

- [x] 3.1 README and docs/ARCHITECTURE.md: no change; the README says that `sensitive-logs` adds
  the text of JSON errors to the HEOS debug logs, which stays true
- [x] 3.2 No fuzz target changes: no parser changes
- [x] 3.3 `CHANGELOG.md`: the `denon-marantz-heos-proto` entry says that the text of
  `Error::InvalidJson` shows only its line and column

## Workflow follow-up

- No pull request: the code is in commit `ed525f4` on `main`; archived after it was pushed.
