# ADR 0025 — Logs use a span per receiver and leave out personal data without `sensitive-logs`

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-21                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | commits `8f525fe`, `64b9804`, `bf7ca82`, `d826fa8`, `3a1e1df`; files `crates/denon-marantz/src/log.rs`, `crates/denon-marantz-heos/src/log.rs`, `.github/workflows/ci.yml`, `README.md` ("Logging", "Log spans") |

## Context

The crates log with `tracing`. One program can control several receivers, and its logs then mix
the lines of all of them. Users send logs when something does not work, and a log can hold what
the receiver sends: titles of what plays, the name of the HEOS account, and the full text of
telnet lines and HEOS messages (doc of `log_line` in the HEOS worker; comment at the trace of
telnet lines in `telnet.rs`).

## Decision

**Each receiver logs in its own span** (`8f525fe`). The connect, the HTTP requests, the telnet task,
the HEOS connection, the start, the check of stored values, the reads after commands and the
public reads of an `Avr` log in an `avr` span (`bf7ca82`, `d826fa8`). A HEOS client logs in a
`heos` span. Each span has the host and an `id` that is unique among the spans of its kind in the
process. The spans have the error level and the crate name as target, so a filter for the whole
crate turns them on at every level (README "Log spans"). Tests check the span of each log path
(`64b9804`, `bf7ca82`, `d826fa8`).

**Personal data is logged only with the feature `sensitive-logs`**, which is off by default:
titles, HEOS account names and the full text of messages (`openspec/config.yaml`). Tests check
that the logs hide them without the feature, and CI runs these tests without it (`3a1e1df`; the step
of `ci.yml` that runs the `logs_hide` tests without the feature).

Reason for the spans: a choice of 2026-11-25: "Small change, costs nothing when logging is off.
Logs from several receivers stay apart." For the error level, a choice of the same day: "Span is on
whenever any log level of the crate is on, so warnings also carry the id."

Reason for the tests and the CI step: a choice of 2026-12-02 ("Add tests + CI step").

Reason (reconstructed) for `sensitive-logs`: logs are often shared, for example in an issue, so
they must not hold the user's personal data unless the user turns it on.

Alternatives considered:

- **Spans at the info or debug level.** Rejected (choices of 2026-11-25): a filter at a higher
  level would turn the span off, and warnings would lose the id.
- **No spans.** Rejected (a choice of 2026-11-25): the logs of several receivers would not stay
  apart.

## Consequences

- The logs of one receiver can be found by its host and `id`.
- A filter for one module only, for example `denon_marantz::telnet`, does not turn the spans on
  (README "Log spans").
- Free functions such as `discover` and `identify` log without a span when user code calls them.
- A log without `sensitive-logs` can be too short to debug a problem with a title or a message
  text; the user then turns the feature on.
