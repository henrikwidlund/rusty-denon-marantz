# Proposal

## Why

The text of a HEOS JSON error can show personal data in the logs without the `sensitive-logs`
feature. The error keeps the serde_json message, and that message can quote a value of the line,
for example a player name or a title. The library logs the error in four places that do not hide
this text: the connect tries of the HEOS start (one of them at warn level) and the reconnect of the
HEOS client. A first read of the players with a value of the wrong type makes the connect fail with
this error. A program that logs an error it gets from a HEOS call has the same problem. The project
rule is that the library never logs personal data without `sensitive-logs`.

## What Changes

- The `Display` text of `denon_marantz_heos_proto::Error::InvalidJson` shows only the line and the
  column: "invalid JSON at line 1, column 14". The `what` field keeps the full serde_json message.
- The debug lines of the HEOS client for a JSON error show the `what` text only with
  `sensitive-logs`, as today.

The `Display` text changes, which a program could match on. The crates are not released, so this is
not listed as a breaking change. No type or signature changes.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `heos-protocol`: a new requirement says that the text of a JSON error does not quote the line.

## Impact

- Code: `crates/denon-marantz-heos-proto/src/error.rs` (the `Display` text) and `LogError` in
  `crates/denon-marantz-heos/src/worker.rs`. The log lines in
  `crates/denon-marantz/src/heos_link.rs` and `worker.rs` stay as they are and get the safe text.
- Protocols: none. No new line, command or request.
- Receivers: all with HEOS.
- Dependencies: none.
