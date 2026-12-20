# Design

## Context

This is a backfill: the design describes the code as it is. See proposal.md for the scope.

Current State Analysis, measured at commit `aad53f3` (`main`):

Protocol crate `denon-marantz-heos-proto` (no IO):

- `src/decoder.rs` (165 lines): `MAX_LINE` = 256 KiB (`:6`), `LineDecoder::decode` (`:32-59`),
  `emit` strips one `\r` and skips empty lines (`:63-68`).
- `src/command.rs` (760 lines): `Command` with 35 commands (`:22-230`), `name` (`:235-273`),
  `write` (`:278-286`), `validate` (`:293-343`), `PlayInput` with `push_encoded` (`:411-419`),
  `PlayStream` with the URL last and as given (`:420-424`). The doc comment at `:17-19` lists
  the commands that are not in the crate.
- `src/message.rs` (197 lines): `Message::get` (`:44-49`), `decode` of `%26`, `%3D`, `%3d`,
  `%25` (`:102-127`), `push_encoded` (`:130-142`).
- `src/response.rs` (587 lines): `Response::parse` (`:51-59`), `status` (`:92-101`),
  `now_playing` (`:163-174`), `Failure` (`:190-206`), `ErrorCode` with 17 codes and `Other`
  (`:261-296`).
- `src/event.rs` (320 lines): `Event` with 11 typed events and `Unknown` (`:12-78`), `parse`
  (`:83-126`).
- `src/types.rs` (615 lines): ids (`:17-66`), `SourceId` constants (`:68-103`), `Player`
  (`:186-218`), `NowPlaying` and `is_empty` (`:250-354`), `QueueItem`, `BrowseItem`.
- `src/de.rs` (191 lines): numbers from JSON numbers or strings (`:39-104`), texts (`:107-190`).
- `src/controls.rs` (101 lines): `Controls::for_media` (`:51-67`). `src/lib.rs:66`: `PORT`.

Client crate `denon-marantz-heos`:

- `src/client.rs` (640 lines): `REQUEST_CAPACITY` = 64 (`:21`), `HeosConfig` (`:36-84`) and its
  default (`:86-101`) and `check` (`:110-125`), `Heos::connect_with` (`:205-237`), `send`
  (`:344-354`), the playback, queue, Favorites and quick select calls (`:357-472`), `refresh`
  (`:479-483`), `shutdown` (`:489-491`), `close` (`:503-508`), `request` refuses calls without a
  connection (`:527-535`), `Drop` (`:562-568`).
- `src/worker.rs` (1053 lines): `MAX_QUEUED` = 256 (`:38`), `MAX_PROGRESS_MS` (`:44`),
  `PLAYERS_WAIT_MAX` = 30 s (`:48`), `Worker::run` with the refused-register wait (`:262-314`),
  `reconnect` (`:320-344`), `Session::run` closes gracefully only on shutdown (`:458-464`),
  `serve` (`:468-548`), `write_next` with the busy hold and the dropped-caller check
  (`:552-614`), `on_timer` with timeout, now playing reads, players retry and heartbeats
  (`:651-706`), `on_answer` (`:725-777`), `hold` (`:781-796`), `extend_deadline` (`:800-807`),
  `apply` (`:811-879`), `on_event` (`:891-958`), `log_line` and `LogError` (`:963-986`).
- `src/state.rs` (923 lines): `CHANGE_CAPACITY` and `EVENT_CAPACITY` = 256 (`:13-16`),
  `PlayerState` (`:34-70`), `Position` (`:76-124`), `position_at` (`:165-180`), `current_media`
  (`:194-200`), `Change` (`:220-249`), `set_players` (`:329-359`), `set_play_state`
  (`:366-388`), `set_now_playing` (`:392-409`).
- `src/error.rs` (426 lines): `Error` (`:41-118`), the `is_*` checks (`:123-211`), `is_busy`
  (`:215-220`). `src/log.rs:11-14`: the `heos` span.

HEOS in `denon-marantz` (feature `heos`):

- `src/heos_link.rs` (1298 lines): `HeosPlayerStatus` (`:28-51`), `RETRY_WAITS` (`:54-60`),
  `HeosRetry` (`:82-130`), `Retries::next` with fast tries and the one warning (`:164-183`),
  `HeosFailure` (`:189-225`), `heos_in_use` (`:237-244`), `HeosPlayer` (`:262-598`),
  `HeosLink::open` (`:704-782`), `close` (`:785-812`), `addresses` (`:834-853`),
  `HeosOwner::connect_in_background` (`:885-944`), `Match::find` (`:1046-1060`), `watch_player`
  (`:1066-1113`), `all_changes` (`:1141-1153`).
- `src/avr.rs`: `Info::has_heos` (`:616`), the `heos_*` methods (`:2283-2382`), the builder
  setters (`:3612`, `:3624`) and checks (`:3668-3678`), `heos_owner` (`:3727-3736`).
- `src/avr/start.rs`: `StartOptions::heos` (`:105`), `HeosStart` (`:157`), `start_heos`
  (`:650-660`). `denon-marantz-proto/src/spec.rs:135-151`: `CommApiVers` 0301 or higher is
  `SpecGeneration::Current`, the only generation with HEOS.

Tests: `denon-marantz-heos-proto/tests/device_lines.rs` and `allocations.rs` with recorded lines
of a tested receiver; `denon-marantz-heos/tests/client.rs` and `queue_and_modes.rs` with a fake
HEOS device; `denon-marantz/tests/heos.rs` with a fake receiver and a fake HEOS device. Fuzz
targets `heos_stream` and `heos_message`.

## Goals / Non-Goals

**Goals:**

- Playback, what plays, the position, the queue, HEOS Favorites and quick selects of a receiver
  with HEOS, with a state that stays right across reconnects.
- No wait of the start depends on HEOS.
- Nothing a device sends can panic the client or grow memory without a bound.

**Non-Goals:**

- Volume and mute over HEOS for a receiver (see `heos-in-avr` and ADR 0018). The protocol crate
  has the commands for other HEOS devices.
- Group membership, sign-in, service browsing, playlists, adding to the queue, and the other
  commands the doc comment of `Command` lists.
- Discovery of HEOS devices. A program passes the host.
- A typed volume event. Volume events stay `Event::Unknown` (not chosen, see ADR 0018).

## Decisions

### Public API

```rust
// denon_marantz_heos_proto (no IO)
pub struct LineDecoder;  // decode(&mut self, data: &[u8], on_line: impl FnMut(&str))
pub enum Command<'a> { GetPlayers, GetPlayState { pid }, SetPlayState { pid, state }, /* ... */ PlayStream { pid, url } }
impl Command<'_> { pub fn write(&self, out: &mut String) -> Result<(), Error>; pub fn validate(&self) -> Result<(), Error> }
pub struct Response<'a>; // parse(line), command(), status() -> Status, event(), payload::<T>(), now_playing()
pub enum Event<'a> { PlayerStateChanged { pid, state }, NowPlayingProgress { pid, progress }, /* ... */ Unknown { name, message } }
pub const PORT: u16 = 1255;

// denon_marantz_heos
impl Heos {
    pub async fn connect_with(host: impl Into<String>, config: HeosConfig) -> Result<Self, Error>;
    pub fn changes(&self) -> broadcast::Receiver<Change>;
    pub fn with_player<T>(&self, pid: PlayerId, read: impl FnOnce(&PlayerState) -> T) -> Option<T>;
    pub async fn send(&self, command: Command<'_>) -> Result<Answer, Error>;
    pub async fn close(self);
}

// denon_marantz, feature `heos`
impl Avr {
    pub async fn heos_connect(&self) -> Result<(), Error>;
    pub fn watch_heos_status(&self) -> watch::Receiver<HeosPlayerStatus>;
    pub fn heos(&self) -> Option<HeosPlayer>;
    pub fn heos_changes(&self) -> broadcast::Receiver<heos::Change>;
}
```

Usage: `if let Some(player) = avr.heos() { player.play_pause().await?; }` after
`watch_heos_status` gives `Ready`. No breaking change: this records the API at `aad53f3`.

### One task owns both connections

One task holds the command connection and the event connection in one `select!` loop, keeps the
state, and serves the requests in order (`1f37e93`, PR #1). A lost connection ends both, and the
task connects both again. An event is copied for `Heos::events` only when there is a subscriber
(`send_event`, `crates/denon-marantz-heos/src/state.rs:320-325`).

### A missing answer ends the session

The CLI answers in order and has no request id. After a timeout, a late answer would be taken
for the answer to the next command, so the session ends and the client connects again (the doc
of `HeosConfig::command_timeout`).

### A command is sent again once after a busy answer

Error 13 and 16 mean that the device is busy. The command is written once more after
`busy_retry`, before the waiting commands, so the order stays (`9b32010`, `4aac0b9`).

### The Avr opens HEOS in the background

The start returns after its HTTP read and the telnet connect, if any, without a wait for HEOS; HEOS
is opened by a task, and a failed first connect is tried again with `HeosRetry` (`f7c799c`,
`ffa2ffc`, `1a6f3e2`, `e4b87aa`). See ADR 0018. Fast tries in the first 3 s
(`HeosRetry::fast_window`, every 50 ms by `fast_interval`, both defaults) cover a network that is
not ready right after a wake-up (doc of `HeosRetry::fast_window`, `1a6f3e2`).

### The player of the receiver is matched by address, then serial number

`player/get_players` lists every HEOS player that the device knows. On a tested receiver each
player has its address (the field is not in the specification; doc of `Player::ip`). A host name
of the receiver can resolve to another address family than the one HEOS lists, so the serial
number is the fallback (`660bc83`, doc of `Avr::heos`).

### Bounds

| Bound | Default | When exceeded |
|---|---|---|
| Line length | 256 KiB | the line is dropped |
| Requests that wait for the task | 64 | the caller waits |
| Commands that wait to be written | 256 | `Error::QueueFull` at once |
| Answer time | 15 s | `Error::Timeout`, the session ends |
| Slow answer time | 60 s after the write | `Error::Timeout`, the session ends |
| Busy retry | 1 more send after 250 ms | the caller gets `Error::Failed` |
| Idle time before a heartbeat | 30 s | second idle time on events: the session ends |
| Reconnect wait | 1 s doubling to 600 s | stays at 600 s |
| Players read again | `reconnect_min` doubling to 30 s | stays at 30 s |
| Changes and events per subscriber | 256 | the subscriber gets `Lagged` |
| Position or length | 2147483647 ms | the progress event is skipped |
| Start retry waits | 1, 2, 5, 10, 30 s | the last wait repeats |
| Fast start tries | 50 ms within 3 s | normal waits |
| Graceful close | 1 s | the connection is dropped |

## Risks / Trade-offs

Failure Mode Analysis (HEOS connection, task lifecycle, parsers of device input):

- [The device stops answering a command] → `command_timeout`; the session ends so that no late
  answer is mixed up.
- [The device sends a line without end] → the decoder drops it at 256 KiB.
- [The device sends invalid JSON or wrong types] → the line is skipped with a debug log;
  optional values become `None`; the fuzz targets `heos_stream` and `heos_message` cover it.
- [The device refuses change events] → reconnect with a wait that doubles per refusal.
- [The device is silent on the event connection] → heartbeat, then reconnect.
- [The device is busy] → one more send; then the caller decides with `is_transient`.
- [A caller sends very many commands] → 256 wait, the rest get `QueueFull`.
- [A slow subscriber] → it lags and reads the state again; the task never waits for it.
- [A caller drops a future] → the command is not written.
- [The `Avr` is dropped while HEOS connects] → the start task is aborted and the client is shut
  down in the background.
- [A host name resolves to IPv6 and HEOS lists IPv4] → the serial number matches; without it the
  status stays "waiting for player". Documented, not fixed by a guess (ADR 0013).
- [A link-local IPv6 host with a zone] → not supported; documented (`777c8e2`).

## Migration Plan

Nothing to migrate: this change records the behavior at `aad53f3`. Verification target: the unit
tests of both HEOS crates, the recorded device lines in `device_lines.rs` and `allocations.rs`,
the fake HEOS device in `denon-marantz-heos/tests`, the fake receiver and fake HEOS device in
`denon-marantz/tests/heos.rs`, the fuzz targets `heos_stream` and `heos_message`, all with all
features, and the feature sets `heos` and `telnet,heos` of `denon-marantz` in the CI loop. The
`logs_hide` tests of `denon-marantz-heos` run without `sensitive-logs`.

## Open Questions

None.
