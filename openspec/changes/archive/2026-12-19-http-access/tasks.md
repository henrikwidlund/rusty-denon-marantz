# Tasks

Backfill: the code exists at `aad53f3`. The tasks record what was checked.

## 1. HTTP client and pacing

- [x] 1.1 `crates/denon-marantz/src/http.rs`, `http/tls.rs`, `pacer.rs`, `priority.rs`, `error.rs`: limits, errors, `is_not_sent`, connect tries, pacing, command order, HTTPS; verified by the 23 tests in `crates/denon-marantz/tests/http.rs` and the unit tests of these files

## 2. AppCommand and status pages

- [x] 2.1 `crates/denon-marantz/src/avr.rs` (update, refresh, signal and settings, now playing, `MissingSources`, `http_reads`) and `crates/denon-marantz-proto/src/appcommand/`: queries, answer matching, missing sources; verified by the HTTP tests in `crates/denon-marantz/tests/avr.rs` and `tests/start.rs` and the fuzz targets `appcommand_response`, `status_page` and `now_playing`

## 3. Web interface

- [x] 3.1 `crates/denon-marantz/src/avr/web_interface.rs`, the `update_*` reads in `avr.rs`, `details.rs` and the page parsers in `crates/denon-marantz-proto/src/`: pages, port probe, missing flags and pages, retry, results; verified by the 6 unit tests in `web_interface.rs`, the web interface tests in `tests/avr.rs` and `tests/start.rs`, and the fuzz target `web_interface_pages`

## 4. Commands over HTTP

- [x] 4.1 `crates/denon-marantz/src/command.rs`, `avr/follow_up.rs`, `Avr::send` and `Avr::http_send` in `avr.rs`: wire path, query refusal, reads after commands; verified by the 46 tests in `crates/denon-marantz/tests/http_commands.rs` and the unit tests in `command.rs` and `follow_up.rs`

## 5. Integration

- [x] 5.1 Specs `appcommand-and-status-pages`, `commands-over-http`, `http-client-and-pacing` and `web-interface` match the code at `aad53f3`; `openspec validate --changes --strict` and `--specs --strict` pass
- [x] 5.2 No `CHANGELOG.md` entry: no behavior changes

## Workflow follow-up

- Archived on adoption day as part of the OpenSpec backfill.
