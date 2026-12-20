# Design

## Context

This is a backfill: the design describes the code as it is. See proposal.md for the scope.

Current State Analysis, measured at commit `aad53f3` (`main`):

- Line format, no IO, in `denon-marantz-proto`:
  - Paths below are in `crates/denon-marantz-proto/src/`. `LineDecoder` splits at CR with
    `MAX_LINE` 8192 (`telnet/decoder.rs:4`, `:10`).
  - `Message::parse` (`telnet/event.rs:168`) gives zone, event and text. `DuplicateFilter`
    (`telnet/event.rs:244`) keeps the last value of 25 groups (`DUPLICATE_PREFIXES`, `:211`).
  - `Command::write_line` (`telnet/command.rs:207`) with `MAX_LINE_LEN` 135 (`:29`), the zone
    volume rule `zone_volume` (`:327`) and the text check `check_text` (`:395`). The volume code is
    `Volume`'s `Display` (`crates/denon-marantz-proto/src/volume.rs:208`).
  - The query table `QUERIES` has 153 entries (`telnet/query.rs:918`); `NSFRN ?` is at `:986`.
    `QueryGroup` (`:620`), `DEFAULT_ORDER` (`:668`), `START_ORDER` (`:684`), `SignalPart` (`:715`),
    `after_appcommand_queries` (`:760`), `LIST_QUERIES` with 10 entries (`:782`), `is_list_end`
    (`:820`), `answer_shape` (`:881`).
  - `AnswerTracker` (`telnet/answers.rs:39`, `line` at `:106`), `answered_query` (`:329`),
    `answer_prefix` (`:368`).
  - The three optional signal values (`telnet/probe.rs:98`), `SignalMisses` (`:132`) with
    `LIMIT` 3 (`:139`).
- The connection, in `crates/denon-marantz/src/telnet.rs` (5093 lines):
  - `TelnetConfig` with its defaults and `check` (`:72`, `:194`, `:224`). Bounds:
    `EVENT_CAPACITY` 256 (`:44`), `REQUEST_CAPACITY` 64 (`:47`), `MAX_QUEUED` 256 (`:54`).
  - `Telnet::connect`, `disconnect`, `send`, `sync`, `ask_wait`, `refresh_wait`, `request`
    (`:860`, `:910`, `:920`, `:958`, `:992`, `:1025`, `:1082`). `Drop for Task` only sends the stop
    (`:1100`); `StatusGuard` resets the status (`:1112`).
  - `Absent` changes `Info::absent` and the query lists together (`:555`; `line` `:604`, `missed`
    `:624`).
  - `Queue` (`:1185`): `write_time` and `unheld_write_time` (`:1712`, `:1718`) with
    `MAX_QUERY_WAIT` 1 s (`:1182`); `answer_line` (`:1752`) with `ANSWER_SETTLE` 0.3 s (`:1586`);
    `miss_time` (`:1870`) with `PASS_SETTLE` 1 s (`:1595`); `record_misses` (`:1935`);
    `push_user` (`:2053`); `wait_for_asked` (`:2101`); `refresh` (`:2206`); `add` (`:2274`).
    `is_quiet_miss` is the `DC?` rule (`:1301`).
  - `SignalHint` (`:1362`): `line` (`:1401`), `is_hint` (`:1456`), `check_line` (`:1473`),
    `take_check` (`:1496`). `SIGNAL_CHECK` with 7 queries (`:1535`), `SIGNAL_CHECK_MISSES` 3
    (`:1554`), `SIGNAL_CHECK_JITTER` 0.5 s (`:1560`), `SIGNAL_AGAIN` 1 s (`:1563`).
  - `Worker::run` (`:2304`) logs `telnet connected` and `telnet connection lost` (`:2328`,
    `:2344`) and the warning at the second silent end (`:2348`). `reconnect` (`:2368`),
    `session` (`:2395`, keep-alive query `:2416`, graceful close only on a stop `:2501`),
    `write_next` (`:2508`), `add_source_queries` (`:2560`), `check_signal` (`:2596`),
    `handle_line` (`:2645`), `open` (`:2698`).
- The public calls in `crates/denon-marantz/src/avr.rs`: `watch_absent` (`:1439`),
  `telnet_connect` (`:2251`), `telnet_disconnect` (`:2261`), `telnet_status` (`:2389`),
  `telnet_send` (`:2421`), `telnet_refresh_now_playing` (`:2449`), `telnet_sync` (`:2721`),
  `telnet_refresh` (`:2751`), `telnet_ask` (`:2778`), `telnet_ask_wait` (`:2827`),
  `telnet_refresh_wait` (`:2863`), `telnet_refresh_group` (`:2948`), `telnet_events` (`:2958`),
  `is_telnet_connected` (`:3248`). `refresh_signal` and `refresh_signal_pages` are in
  `crates/denon-marantz/src/avr/start.rs:863` and `:903`.
- TCP, in `crates/denon-marantz-shared/src/tcp.rs`: `connect` (`:23`), `write_all` (`:38`),
  `CLOSE_LIMIT` 1 s (`:57`), `close` (`:65`), `KEEPALIVE_TIME` 10 s (`:148`), `USER_TIMEOUT`
  25 s on Linux and Android (`:152`), `configure` (`:160`), `with_probes` 5 s and 3 probes
  (`:186`). The request helpers of the tasks are in `crates/denon-marantz-shared/src/task.rs`.
  `clippy.toml` blocks the direct connect, write, flush and shutdown calls.
- Users of the TCP helpers: telnet, the HEOS worker (`crates/denon-marantz-heos/src/worker.rs:461`,
  `:623`, `:1009`) and `probe_tuner_on` (`crates/denon-marantz/src/tuner_probe.rs:49`).
- Tests: 104 unit tests in `telnet.rs`, 188 in `crates/denon-marantz/tests/telnet.rs` with a fake
  telnet port that checks each close by the client; in the proto crate 12 (decoder), 16 (event),
  14 (command), 35 (query), 25 (answers) and 6 (probe); 8 in `tcp.rs`. Fuzz targets:
  `telnet_stream` (decoder, parser, filter and state in chunks), `telnet_state` (parser and
  state), `telnet_answers` (answer tracker and the query lookups) and `command_text` (command lines
  with caller text).

## Goals / Non-Goals

**Goals:**

- Record the telnet line format, the connection, the pacing and answer rules, the signal hints and
  checks, and the shared TCP rules, with their numbers.

**Non-Goals:**

- How each line changes the state: see the receiver-state capability.
- Which values a receiver offers, `Info::absent` as a whole, and the probe: see the
  receiver-capabilities and telnet-probe capabilities. This change owns only how telnet counts
  the misses of the three optional signal values.
- The signal page parsers and the page reads: see the web-interface capability.
- The typed setters: see the zone-and-sound-controls and device-video-tuner-controls capabilities.
- When HEOS opens and closes its connections: see the heos-client capability. This change owns the
  close rule that HEOS uses.
- The text of the warning after silent connections and the log rules: see the logging capability.

## Decisions

### Pacing defaults stay safe for several clients

See ADR 0007. 50 ms between lines and 50 ms of quiet answers before a query. Callers may lower
them.

### Waits follow the answer to each query

See ADR 0008, which gives the reasons against a marker query. Each written query is open until
its answer (`fdce4e3`); an answer passes the open queries written before it (`8eaea39`).

### Signal changes are found inside the library

See ADR 0009. Hints after `MS`, `SSINFAISSIG` and a changed sample rate; by default a check
every 5 s plus a random wait of up to 0.5 s (`TelnetConfig::signal_check`, `None` turns it off) on
`CommApiVers` 0301 or higher (`Info::has_signal_check`) while the state shows the main zone on.

### Telnet and HEOS TCP go through one timed helper

See ADR 0016. Connect, write and close have time limits; a stop closes without a reset; a lost
connection is dropped at once.

### Connections come back by themselves

See ADR 0017. The reconnect waits grow from 0.5 s to 30 s; TCP keepalive finds a lost receiver in
about 25 s. The keep-alive query stays as a second check: while sent data waits for an
acknowledgment, keepalive may not run, and on systems other than Linux and Android the query
usually finds the lost receiver first (doc of `TelnetConfig::keep_alive`, `89fadf2`).

### Queries are proven and read only

See ADR 0012. `NSFRN ?` keeps its space. `Ask::Raw` is for queries of the protocol specs only.

### A silent receiver gets a warning, not a work-around

See ADR 0013. Two silent connections in a row log a warning (`aad53f3`). There is no fallback to
HTTP and no faster check; ADR 0013 gives the reason.

### Public API (no change)

```rust
impl Avr {
    pub async fn telnet_connect(&self) -> Result<(), Error>;          // feature telnet
    pub async fn telnet_disconnect(&self);
    pub fn telnet_status(&self) -> watch::Receiver<TelnetStatus>;
    pub fn telnet_events(&self) -> broadcast::Receiver<TelnetEvent>;
    pub async fn telnet_send(&self, zone: Zone, command: Command<'_>) -> Result<(), Error>;
    pub async fn telnet_sync(&self) -> Result<Vec<Cow<'static, str>>, Error>;
    pub async fn telnet_ask(&self, what: &[Ask<'_>]) -> Result<(), Error>;
    pub async fn telnet_ask_wait(&self, what: &[Ask<'_>], limit: Duration)
        -> Result<AskWait, Error>;
    pub async fn telnet_refresh_wait(&self, extra: &[Ask<'_>], limit: Duration)
        -> Result<AskWait, Error>;
    pub fn watch_absent(&self) -> watch::Receiver<QuerySet>;
    pub async fn refresh_signal(&self) -> Result<(), Error>;            // feature http
}

let wait = avr
    .telnet_ask_wait(&[Ask::Query(Query::DiracFilter)], Duration::from_secs(3))
    .await?;
if !wait.unanswered.is_empty() { /* ask once more */ }
```

Not a breaking change: this backfill changes no code.

## Risks / Trade-offs

Failure Mode Analysis (the telnet connection, its pacing and answer tracking, task lifecycle,
parsers of receiver input):

- [The receiver sends a line without CR forever] → the decoder drops it after 8192 bytes.
- [The receiver sends bytes that are not UTF-8] → replaced by U+FFFD; the fuzz target
  `telnet_stream` checks that nothing panics.
- [Another client asks many values] → its answers do not delay the queries of this connection, and
  they update the state as any line does.
- [A line that the receiver sent by itself looks like the answer to a later query] → older queries
  are passed, but an answer to an older query within 1 s takes the pass back.
- [A list comes between answers to later queries] → its lines do not take passes away.
- [The receiver never answers a query] → it counts as not answered after 2 s; a signal check query
  is left out after three misses in a row.
- [A caller sends faster than the receiver reads] → at most 256 lines wait; then `QueueFull`.
- [The receiver hangs on telnet] → no data for twice the keep-alive time ends the connection; two
  such ends in a row log a warning.
- [The receiver is gone without a close] → on most systems TCP keepalive or the send time limit
  fail the connection in about 25 s; else the keep-alive query finds it within twice `keep_alive`.
- [A disconnect after the last command] → the graceful close reads until the receiver closes, at
  most 1 s, so the command is not lost by a reset (`3a1e1df`).
- [The `Avr` is dropped without a disconnect] → the task closes in the background while the
  runtime runs.
- [A video change sends no line] → the 5 s check on `CommApiVers` 0301 or higher; older receivers
  depend on hints and on `refresh_signal`.
- [A receiver lacks HDR, FRL or the extended colorimetry] → three proven misses mark it absent; a
  line of the value removes the mark.

Bounds:

| Bound | Value | When exceeded |
|---|---|---|
| Line length of a received line | 8192 bytes | the line is dropped |
| Line length of a command | 135 bytes with CR | the command is refused |
| Events for a slow subscriber | 256 | `Lagged`, the oldest are lost |
| Requests that wait for the task | 64 | the caller waits |
| Lines of callers that wait | 256 | `Error::QueueFull` |
| Connect time limit | 2 s | `Error::Timeout`, not sent |
| Write time limit | 2 s | the connection ends |
| Keep-alive time | 30 s, then 30 s more | the connection counts as lost |
| Reconnect wait | 0.5 s doubled, at most 30 s | stays at 30 s |
| Command interval, query interval, query quiet | 50 ms each | the line waits |
| Longest wait of a query for quiet answers | 1 s | the query is written |
| Answer quiet | 2 s | the query counts as not answered |
| Pass settle | 1 s, at most answer quiet | the pass stays |
| Answer settle | 0.3 s | with no open query, the answers count as complete |
| `telnet_sync` limit | the keep-alive time | timeout error |
| Power-on hold | 0.5 s | the next line is written |
| Signal hint wait | 0.3 s to 1.2 s, random | the signal is asked |
| Second video read | 1 s | once only |
| Signal check | every 5 s plus up to 0.5 s | — |
| Check misses in a row | 3 | the query is left out until a line for it comes or the connection opens again |
| Optional signal misses in a row | 3 | the value goes to `Info::absent` |
| TCP keepalive | 10 s idle, 5 s probes, 3 probes; 25 s user timeout | the connection fails |
| Graceful close | 1 s | the socket is closed |

## Migration Plan

Nothing to migrate. Verification target: the unit tests named above, the tests with the fake
telnet port in `crates/denon-marantz/tests/telnet.rs`, and the fuzz targets `telnet_stream`,
`telnet_state`, `telnet_answers` and `command_text`. The tests run with all features; the feature
sets of `openspec/config.yaml` are checked with clippy, check and doc tests.

## Open Questions

None.
