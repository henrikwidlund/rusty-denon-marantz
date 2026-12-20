# Design

## Context

This is a backfill: the design describes the code as it is. See proposal.md for the scope.

Current State Analysis, measured at commit `aad53f3` (`main`):

- HTTP client: `HttpConfig` (`crates/denon-marantz/src/http.rs:52`) with `Default` (`:168`),
  `web_interface()` (`:115`), `description()` (`:132`), `check` (`:146`) and `web_interface_scheme`
  (`:97`). `HttpClient::new` (`:206`) builds a hyper client with up to 3 idle connections per host
  (`:242`). `get` (`:307`), `command` (`:361`), `wait_turn` (`:374`), `limited` (`:395`), `exchange`
  (`:425`), `request` with the connect tries (`:461`, `FIRST_CONNECT_PAUSE` 50 ms and
  `LAST_CONNECT_PAUSE` 250 ms at `:78`, `:81`), `classify` (`:499`) and `classify_body` (`:547`).
  `Error::is_not_sent` (`crates/denon-marantz/src/error.rs:589`). HTTPS:
  `crates/denon-marantz/src/http/tls.rs:11` (ring provider, any certificate).
- Pacing: `Pacing` and `Adaptive` (`crates/denon-marantz/src/pacer.rs:23`, `:65`, defaults at
  `:82`), `wait_if` (`:207`), `record_latency` (`:228`), `SLOW_ANSWER` 2 s (`:12`). Command order:
  `Priority` (`crates/denon-marantz/src/priority.rs:14`), `command` (`:66`), `read` (`:77`).
- AppCommand reads in `crates/denon-marantz/src/avr.rs`: `UPDATE_COMMANDS` (13 queries, `:78`),
  `UPDATE_COMMANDS_WITHOUT_TONE` (`:95`), `APPCOMMAND0300_COMMANDS` (6, `:103`),
  `appcommand0300_commands` and `asks_appcommand0300` (`:248`, `:274`), `settings_request` (`:151`),
  `read_settings_request` (`:207`), `update` (`:1616`), `refresh` (`:1651`),
  `update_with_appcommand` (`:2962`), `update_signal_and_settings` (`:3035`), `read_appcommand0300`
  (`:3122`), `read_settings` (`:3205`), `update_http_only` (`:3259`), the free `read_appcommand`
  (`:3305`) and `read_status_pages` (`:3369`), `update_now_playing` (`:2000`). Answer matching:
  `Response::parse`, `parse_at_most` and `matched`
  (`crates/denon-marantz-proto/src/appcommand/response.rs:36`, `:55`, `:98`); settings request and
  parts: `write_settings_request`, `settings_parts_of_command`
  (`crates/denon-marantz-proto/src/appcommand/settings.rs:607`, `:687`).
- Missing sources: `MissingSources` (`avr.rs:972`) with `all_web_pages` (`:1038`) and `BitOr`;
  `assemble` (`:3740`, stored sources at `:3759`) uses stored missing sources only with `known`;
  `may_lack_tone_control` (`:1344`). `HttpReads` (`:1079`), `Info::http_reads` (`:810`),
  `http_reads_without` (`:824`), `Avr::http_reads` (`:1463`), `Info::hdmi_output_over_http`
  (`:758`).
- Web interface: `PROBE_PORTS`, `PROBE_PATH`, `PAGES`, `WebPages`, `probe_ports`,
  `WebInterface::client`, `probe`, `probe_error`
  (`crates/denon-marantz/src/avr/web_interface.rs:23`, `:27`, `:31`, `:99`, `:217`, `:292`, `:328`,
  `:378`). In `avr.rs`: the `update_*` reads (`update_speaker_details` at `:1707` and the six after
  it), `web_interface` with the flag rules (`:2132`), `read_web_interface` with the second try and
  the missing sets (`:2177`), `read_page` (`:2214`). `PageStatus`, `SkipReason` and
  `of_answer_error` are in `crates/denon-marantz/src/details.rs:31`, `:10`, `:68`. The page parsers
  are in `crates/denon-marantz-proto/src/` (`speaker_tables.rs`, `speaker_extras.rs`,
  `input_pages.rs`, `settings_availability.rs`, `video_menu.rs`, `general_menu.rs`,
  `system_settings.rs`, `signal_pages.rs`).
- Commands over HTTP: `Avr::send` (`avr.rs:2483`), `Avr::http_send` (`:2581`); `COMMAND_PATH`,
  `encode_checked`, `http_path`, `Reads::after` (`crates/denon-marantz/src/command.rs:14`, `:28`,
  `:39`, `:99`). Reads after commands: `FollowUpRead`
  (`crates/denon-marantz/src/avr/follow_up.rs:62`), `useful` (`:202`), `start` (`:222`, reads
  without the pause), `spawn` (`:266`), `run` (`:399`), `read_with` (`:464`), `read` (`:510`),
  `note_missing` (`:585`), `read_tuner_page` (`:612`).
- Tests: 23 in `crates/denon-marantz/tests/http.rs`, 46 in `tests/http_commands.rs`, the HTTP parts
  of the 93 in `tests/avr.rs` and of the 96 in `tests/start.rs`, all with fake receivers; unit tests
  in `http.rs`, `pacer.rs`, `priority.rs`, `command.rs`, `avr/follow_up.rs` and
  `avr/web_interface.rs`. Fuzz targets: `appcommand_response`, `status_page`, `web_interface_pages`
  and `now_playing`.

## Goals / Non-Goals

**Goals:**

- Record the HTTP client, the reads over `AppCommand`, status pages and the web interface, the
  commands over HTTP and the reads after them, with every bound.

**Non-Goals:**

- When the start and the signal tracking read which pages: see the start and signal-tracking
  capabilities.
- How values change the state: see the receiver-state capability.
- What the receiver lists in `Deviceinfo.xml` and what it offers: see the receiver-capabilities
  capability.
- The log rules: see the logging capability.

## Decisions

### One state: telnet is live, HTTP fills

Telnet is the live source; HTTP fills the values that telnet does not report, and sends commands
when telnet is not open. `Avr::send`, the typed controls and `refresh` pick the way; `telnet_*`
calls use telnet, and `http_send` and the `update_*` reads use HTTP. Some HTTP reads skip values
that telnet reports while it is open: the settings reads, and the reads of Audyssey and the HDMI
output after commands. See ADR 0004.

### Functions without a telnet command go as remote keys

While telnet is open, a function that has no telnet command is sent as a remote key over telnet, not
over HTTP. See ADR 0005.

### Commands go before reads

Commands get the next HTTP slot, and reads wait a short pause after them
(`AvrBuilder::background_pause`), so that the receiver does the command first (README, `d464e4e`).
The http-client-and-pacing requirement "Commands over HTTP go before reads" lists the reads that do
not wait for the pause or for the commands. A read that has started is not stopped (README): a
stopped read would leave a broken request on the receiver (reconstructed; not written down at the
time).

### Adaptive pacing by default, fixed pacing for the web interface

The default pacing follows the answer time of the receiver; the web interface is read with a fixed
spacing (`ac2661e`, `f3de4f9`). The receiver answers `AppCommand` requests at very different
speeds, and other clients use it too, while the web interface pages are short (reconstructed; not
written down at the time).

### A source is marked missing only after a clear sign

A 404 is proof: it marks a file or page as missing. Two 500 answers are a weaker sign, because a
busy receiver can give them too: a page counts only after both tries of one read gave 500 and the
page was never read, and it is kept in its own set, `web_pages_failed`, so that a caller can choose
to store it only after more than one connect (`4cb0edc`). A missing web interface needs two
connects with refused probes, the second with the stored flag passed with `AvrBuilder::known`
(`2702377`).

### A read follows a typed HTTP command

The receiver sends no events over HTTP. So a typed command over HTTP makes a read of the values it
sets where an HTTP read has them. A set tuner frequency and a lettered preset get no read (see the
commands-over-http capability). Commands close in time can share one read, and a late value can be
read again. Other typed commands, such as a favorite, and raw and key commands get no read, except
the settings reads that their line matches. Answers with an error status get no read, and most
commands for a zone that HTTP does not read get none either. A request that failed after it may have
reached the receiver is followed by a read too, because the receiver may have run it (`4034b44`,
`06d4ede`, `9e9ec80`, `7b41d64`; README "Without telnet").

### Commands return when the request is answered

An HTTP command returns when the receiver answered the request. The answer does not say whether the
receiver did the command. See ADR 0015.

### Error kinds and limits

All requests have time and size limits, and the errors are typed so that a caller can tell "not
sent" from "may have run" (doc of `Error::is_not_sent`, `53b40c6`). See ADR 0016 (HTTP keeps the
hyper connector), ADR 0019 and ADR 0020.

## Risks / Trade-offs

Failure Mode Analysis (HTTP client, parsers of receiver input):

- [The receiver does not answer, or answers slowly] → every request has a time limit; adaptive
  pacing slows down; an answer of 2 s or more does not count.
- [A huge or malformed answer] → the size limit (4 MiB, 256 KiB for the web interface); the XML
  parser; fuzz targets for the `AppCommand` answers, the status pages, the web interface pages and
  what plays.
- [A busy receiver mixes the answer of another client's request into ours] → `AppCommand0300` items
  are matched by name, and unknown names are skipped (`0b5339d`); `AppCommand.xml` answers need the
  exact count.
- [A command runs twice] → a request that was sent is never sent again; only a connect that failed
  is tried again.
- [A random server error on a page] → one more try; a page is marked missing only after two HTTP 500
  answers in one read and no read before.
- [A receiver without the web interface makes each read wait] → a one-second connect limit; after
  two connects with refused probes, the second with the stored flag, no page is asked.
- [Many commands from a held key cause very many reads] → commands close in time can share one read,
  so by default a held key does not cause one read per command. The requests of the read wait while
  a command waits or runs, but not for the pause after commands. The commands-over-http capability
  has the rules, the doc of `FollowUpRead` the exact timing.
- [An HTTP read clears a value that telnet reported] → blank Audyssey and HDMI output values do not
  clear telnet values; while telnet is open, the reads after commands skip Audyssey and the HDMI
  output, and the settings reads are skipped.

Bounds:

| Bound | Value | When exceeded |
|---|---|---|
| Request time (default) | 15 s, connect 2 s | `Error::Timeout` |
| Answer size (default) | 4 MiB | `Error::ResponseTooLarge` |
| Web interface request | 5 s, connect 1 s, 256 KiB | `Error::Timeout` or `ResponseTooLarge` |
| Idle connections | 3 per host, closed after 30 s | a new connection is built |
| Adaptive rate | 5 to 100 requests per second, starts at 25 | kept in range |
| Fixed web interface spacing | 50 ms | the request waits |
| Pause after commands for reads | 250 ms | the read waits |
| Connect tries | `connect_retry`, pauses 50 to 250 ms | the last error is returned |
| Wait before the read after commands | `FollowUpRead::quiet` 500 ms, `longest_wait` 2 s | the read is due |
| Reads of late values | `FollowUpRead::retries` 3, `retry_every` 1.5 s | the value is not read again |
| Settings on one web interface page | 64 | the rest is skipped |
| Tries of a web interface page | 2, the channel level page 1 | the last result counts |

## Migration Plan

Nothing to migrate. Verification target: the tests with fake receivers and the unit tests named
above, which CI runs with all features; clippy, the build checks and the doc tests, which CI runs
for each feature set of its loop, among them `http`, `https`, `telnet` and `serde`; the fuzz targets
named above. The HTTP reads and commands ran on a tested receiver; receivers without `AppCommand`,
receivers without the web interface and HTTPS are tested with fake receivers only (README, "Not
tested").

## Open Questions

None.
