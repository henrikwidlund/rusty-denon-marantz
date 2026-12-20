# Design

## Context

This is a backfill: the design describes the code as it is. See proposal.md for the scope.

Current State Analysis, measured at commit `aad53f3` (`main`):

- The start is in `crates/denon-marantz/src/avr/start.rs` (1078 lines):
  - `StartOptions` (`:34`) with `DEFAULT_TELNET_WAIT` 10 s (`:126`); `TelnetStart` (`:131`),
    `HeosStart` (`:157`), `StartPages` (`:182`), `TelnetSync` (`:195`), `InfoCheck` (`:219`),
    `StartReport` (`:236`).
  - `StartGuard` sets and clears the running flag and gives `Error::StartRunning` (`:278`).
  - `Started` (`:305`) with `info_check` (`:333`), `basic_synced` (`:355`), `stop` (`:399`),
    `stopper` (`:406`) and `all_synced` (`:426`); `StartStopper` (`:469`); the report of a
    stopped start, `stopped_report` (`:486`).
  - `Avr::start` and `start_with` (`:504`, `:554`) run `start_in` (`:559`): `update`, then
    `start_telnet` (`:622`) and `start_heos` (`:650`), then a task with `finish_reads` (`:666`)
    and, after the report, the slow settings.
  - `finish_reads`: the check of stored values, the video page, the `AppCommand0300.xml`
    requests (up to two), the pages in `read_start_pages` (`:940`), `ask_for_signal` (`:741`),
    then the fast settings. `VideoPage` decides what follows the video page (`:1002`).
- In `crates/denon-marantz/src/avr.rs`: `APPCOMMAND0300_FIRST` lists the three commands of the
  first `AppCommand0300.xml` request (`:290`); `update_signal_and_settings_in_parts` sends up to two
  requests (`:3079`); the default `background_pause` of 250 ms (`:1369`) and its setter (`:3441`).
- The first telnet list comes from `after_appcommand_queries`
  (`crates/denon-marantz-proto/src/telnet/query.rs:760`) and `Queries::extra_start_queries`
  (`crates/denon-marantz/src/telnet.rs:753`). The start wait is `Telnet::sync_start`
  (`crates/denon-marantz/src/telnet.rs:973`); misses before it are kept in `Queue::start_missed`.
- Tests: 96 in `crates/denon-marantz/tests/start.rs` with a fake receiver for HTTP and a fake
  telnet port, and one unit test for `VideoPage` in `start.rs`.

## Goals / Non-Goals

**Goals:**

- Record the start order, the waits, the report and the stop, with their numbers.

**Non-Goals:**

- How each page and `AppCommand0300.xml` are read and parsed, and the retry of a failed page: see
  the web-interface and appcommand-and-status-pages capabilities.
- What the check of stored values compares: see the receiver-identification capability.
- The HEOS connect of the start and its tries: see the heos-in-avr capability.
- The telnet pacing and the answer rules that `all_synced` uses: see the
  telnet-queries-and-pacing capability.

## Decisions

### The start returns after one HTTP read

See ADR 0006. The zones are in the state after one HTTP read (`Avr::update`: an `AppCommand.xml`
request, which an `AvrX` whose device information lists no queries sends once more without tone
control when the answer is an error, or the status pages of older receivers), so a caller can use
the state and send commands at once (doc of `Avr::start_with`). The start also waits for the telnet
connect. After it, the telnet queries, the other HTTP reads and HEOS run in the background.

### A fixed background order

See ADR 0006. The video page first, because it gives HDR, the color space and the pixel depth, which
callers need soon (`61eda5f`, comment at `avr/start.rs:681-682`). `AppCommand0300.xml` in up to two
requests: the audio signal and the channels first, so that they come soon, and the Audyssey, video
signal and HDMI values in the second request (doc of `APPCOMMAND0300_FIRST`, `61eda5f`). The
availability pages after them. The channels page only when `AppCommand0300.xml` did not give the
channels, because the page has none for a stream of objects and would clear them (`eacf727` for the
start; `c7cf4c7` for `refresh_signal_pages`).

### Telnet asks only what HTTP does not give

On a receiver with `AppCommand`, telnet asks first for the quick select, the toggles, the sound
modes, the Dirac Live slots and filter and the signal values that only telnet gives, which HTTP does
not give, and after the pages only for the signal values that the pages did not give. The extended
colorimetry comes last, so that its answer is for the signal in the state (`103f96a`,
`avr/start.rs:764-765`). Each query of this list is asked once.

### The waits are optional

The values come as events anyway (README "Waits after the start", `9aa1a60`; doc of
`Started::all_synced`, `465206a`). `basic_synced` and `all_synced` are there for a caller that
wants to know when the reads are done, and they give the report (same sources).

### A stop is explicit

Dropping `Started` does not stop the start, so a caller that does not wait can drop it (doc of
`Started::all_synced`, `465206a`). `stop` and `StartStopper` end the start, also while a page
hangs (`91013ed`). The start task holds the `Avr` until it ends, and with the `telnet` feature
`Started` holds it too. A caller stops the start so that the `Avr` can be dropped and close its
connections (`crates/denon-marantz/README.md`, section "Close"; ADR 0006, "Negative / costs").

### Public API (no change)

```rust
impl Avr {
    pub async fn start(self: &Arc<Self>) -> Result<Started, Error>;
    pub async fn start_with(self: &Arc<Self>, options: StartOptions) -> Result<Started, Error>;
}
impl Started {
    pub async fn info_check(&mut self) -> &InfoCheck;
    pub async fn basic_synced(&mut self) -> &StartReport;
    pub async fn all_synced(&mut self) -> &StartReport;
    pub fn stop(&self);
    pub fn stopper(&self) -> StartStopper;
}
impl AvrBuilder { pub const fn background_pause(self, pause: Duration) -> Self; }

let mut started = avr.start_with(StartOptions::new().telnet_wait(Duration::from_secs(20))).await?;
let report = started.all_synced().await;
```

Feature `http`; the telnet parts need `telnet`, the HEOS part `heos`. Not a breaking change: this
backfill changes no code.

## Risks / Trade-offs

Failure Mode Analysis (task lifecycle, HTTP and web interface reads, the telnet connection):

- [The telnet port does not answer] → the start waits for the telnet connect time limit, reports
  `TelnetStart::Failed`, and reads the settings over HTTP where the receiver lists them, as the
  start spec says.
- [The web interface refuses the connection] → no other page is asked; the error is in the report.
- [The web interface accepts but hangs] → the video page and one more page are asked, each within
  the page time limit, and then no more.
- [The network of the caller becomes ready only during the start] → a video page that could not be
  sent is read again after the other pages.
- [The receiver does not answer some start queries] → they count as not answered after 2 s and are
  in `telnet_not_answered`; the telnet wait of `all_synced` ends after `telnet_wait` at the latest.
- [The telnet connection ends during `all_synced`] → `TelnetSync::Lost`.
- [A page hangs and the caller wants to go on] → `Started::stop` ends the start at its next await.
- [A second start while one runs] → `Error::StartRunning`, nothing is read.
- [The caller drops the start future] → no connection stays open.
- [The start task panics] → `basic_synced` and `all_synced` panic with it.

Bounds:

| Bound | Value | When exceeded |
|---|---|---|
| Telnet wait of `all_synced` | 10 s (`StartOptions::telnet_wait`) | `TelnetSync::NoAnswer` with the open queries |
| `AppCommand0300.xml` requests of the start | up to 2 for the signal, plus up to 2 for the settings without telnet | — |
| Retries of a page with a server error or an unreadable body (see web-interface) | 1 | the page status is reported |
| Background pause after a command | 250 ms | the query or read is sent |
| Starts at a time for one `Avr` | 1 | `Error::StartRunning` |

## Migration Plan

Nothing to migrate. Verification target: the tests in `crates/denon-marantz/tests/start.rs` with
the fake receiver and the fake telnet port (they need `telnet`), and the `VideoPage` unit test.
The tests run with all features; the feature sets of `openspec/config.yaml` are checked with
clippy, check and doc tests.

## Open Questions

None.
