//! Telnet connection on port 23: live events from the receiver, and commands.
//!
//! `Avr::telnet_connect` opens the connection and keeps it open in a
//! background task. The task reads events into the state, sends commands and
//! queries, sends a query when the connection is idle, and connects again when
//! the connection is lost.
//!
//! Commands from the caller go first. The queries that fill the state after a
//! connect are background work: they wait for the commands and for a short
//! pause after the last one. Writes keep a minimum time between them.

use std::borrow::Cow;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, PoisonError, RwLock};
use std::time::Duration;

use denon_marantz_proto::telnet::{
    AnswerLine, AnswerTracker, DEVICE_POWER_QUERY, DuplicateFilter, Event, EventZone, LineDecoder,
    MAIN_ZONE_POWER_QUERY, Message, Oldest, Query, QueryGroup, QuerySet, SignalMisses, SignalPart,
    answer_prefix, answered_query, group_queries, queries, query_for_text, signal_queries,
};
use denon_marantz_proto::{
    Brand, DAB_QUERIES, HD_RADIO_QUERIES, Power, Setting, SoundModeUse, TUNER_QUERIES, Zone,
};
use denon_marantz_shared::host::UrlHost;
use denon_marantz_shared::task::{
    Refuse, drop_requests, refusing_requests, set_if_changed, until_stopped,
};
use denon_marantz_shared::tcp::{self, ConnectError};
use denon_marantz_shared::time;
use tokio::io::AsyncReadExt;
use tokio::net::TcpStream;
use tokio::sync::{Mutex, Notify, broadcast, mpsc, oneshot, watch};
use tokio::task::JoinHandle;
use tokio::time::Instant;
use tracing::{Instrument, Span};

use crate::avr::{Info, Offered};
use crate::channels::Channels;
use crate::error::{ConfigRule, Error};

/// Events that a slow subscriber can fall behind before it loses some.
const EVENT_CAPACITY: usize = 256;

/// Requests that wait for the task. A caller that sends more waits.
const REQUEST_CAPACITY: usize = 64;

/// Bytes read at once.
const READ_BUFFER: usize = 2048;

/// The most lines from callers that wait to be sent. A line beyond it gets
/// [`Error::QueueFull`]. A waiting keep-alive query counts too.
const MAX_QUEUED: usize = 256;

/// Telnet port of the receivers.
pub(crate) const TELNET_PORT: u16 = 23;

/// Settings of the telnet connection.
///
/// Start from `TelnetConfig::default()` and set the fields you need:
///
/// ```
/// use denon_marantz::TelnetConfig;
///
/// let mut config = TelnetConfig::default();
/// config.port = 2323;
/// assert!(config.check().is_ok());
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct TelnetConfig {
    /// Port of the receiver.
    pub port: u16,
    /// Time allowed to open the connection.
    pub connect_timeout: Duration,
    /// Time allowed to write one command.
    pub write_timeout: Duration,
    /// Time without data after which a query is sent to keep the connection
    /// alive. If there is still nothing after the same time again, the
    /// connection counts as lost. TCP keepalive often finds a receiver that
    /// is gone in about 25 s, before this. While sent data waits for an
    /// acknowledgement, keepalive may not run. On Linux and Android, a send
    /// time limit then finds it in about 25 s. On other systems, this timer
    /// usually finds it first. When two connections in a row end by this
    /// timer, with no data in between, a warning is logged: the receiver may
    /// need a restart.
    pub keep_alive: Duration,
    /// Time to wait before the first try to connect again. It doubles with
    /// each failed try up to [`TelnetConfig::reconnect_max`]. After a
    /// connection that the task opened again and that lasted less than
    /// [`TelnetConfig::stable_after`], the first wait is twice the wait before
    /// that connection. [`Avr::telnet_connect`](crate::Avr::telnet_connect)
    /// does not end a wait sooner than this time after the loss or the last
    /// try.
    pub reconnect_min: Duration,
    /// Longest time to wait between two tries to connect again.
    pub reconnect_max: Duration,
    /// Time that a connection must last so that the wait before the next try
    /// starts again at [`TelnetConfig::reconnect_min`]. After a network
    /// restart, a receiver accepts and resets connections for a few seconds.
    /// Above zero, the waits grow over such short connections up to
    /// [`TelnetConfig::reconnect_max`], so a receiver that does this for a
    /// long time does not get a new connection every `reconnect_min`. But
    /// when a receiver does this for only a few seconds, the task then
    /// connects later. The first connection of the task always counts as long
    /// enough. The default is zero: every connection counts as long enough.
    pub stable_after: Duration,
    /// Shortest time between a write and the next command from the caller.
    /// Receivers need at least 50 ms, and buffer commands that come faster.
    /// The query that keeps the connection alive waits behind the commands.
    /// If it waits longer than [`TelnetConfig::keep_alive`], a connection
    /// that works can count as lost. So keep this time, multiplied by the
    /// 256 lines that can wait, below [`TelnetConfig::keep_alive`].
    pub command_interval: Duration,
    /// Shortest time between a write and the next query that fills the state.
    /// A receiver answers a query with several events, so queries are sent
    /// slower than commands. Then a command does not wait in the receiver
    /// behind many queries.
    pub query_interval: Duration,
    /// Time without a line of an answer that a query waits for. The receiver
    /// answers in order, so a command that is sent while it still answers
    /// queries is answered late. Only lines that answer a written query count,
    /// and lines that belong to such an answer and come within 0.3 s after
    /// it. Lines that answer no query of this connection do not count. A
    /// query does not wait longer than one second after the last write or, if
    /// that is later, after it was added.
    pub query_quiet: Duration,
    /// Time without an answer after which a written query counts as not
    /// answered, see [`Avr::telnet_sync`](crate::Avr::telnet_sync) and
    /// [`Avr::telnet_ask_wait`](crate::Avr::telnet_ask_wait). Some receivers
    /// never answer some queries. The time counts from the write of the query.
    /// The receiver answers in order, so when a query that was written later
    /// is answered, the time does not wait for more answers. But the query
    /// stays open until 1 s after that answer, or this time after it if this
    /// time is shorter. The receiver also sends lines by itself, and such a
    /// line can look like the answer to a later query. An answer to an older
    /// query, but not a line of a list, shows that: then the queries written
    /// after that older query count as queries with no later answer. For
    /// those, the time counts from the last answer if that is later than the
    /// write, because the receiver can be slow. It must be below
    /// [`TelnetConfig::signal_check`] when that is set.
    pub answer_quiet: Duration,
    /// Shortest wait before the video signal is asked after a hint. Some
    /// receivers do not send video signal changes. When the signal changes,
    /// they send a line that starts with `MS` (the sound mode, also a quick
    /// select) or `SSINFAISSIG`, also with the same value, or a new audio
    /// sample rate (`SSINFAISFSV`). After the first such line, the video
    /// signal and channel queries are sent after a random wait between this
    /// and [`TelnetConfig::signal_wait_max`]. The random wait makes it less
    /// likely that several clients ask at the same time. Answers to queries of
    /// this connection are not hints.
    ///
    /// A line with a known input resolution in the meantime, for example the
    /// answer to a query of another client, leaves out the video queries. If
    /// that client asked only for the resolution, the other values can stay
    /// old. When the answer has no input resolution yet, the video queries
    /// are sent once more after 1 s. The exact rules are in the
    /// signal-tracking spec of the repository
    /// (`openspec/specs/signal-tracking/spec.md`). Some changes send none of
    /// these lines, see [`TelnetConfig::signal_check`].
    pub signal_wait_min: Duration,
    /// Longest wait before the signal is asked after a hint, see
    /// [`TelnetConfig::signal_wait_min`].
    pub signal_wait_max: Duration,
    /// Time between checks of the signal while the main zone is on. Some
    /// receivers do not send all changes of the audio and video signal. A
    /// check asks the input resolution, HDR, audio signal, sample rate, sound
    /// and channels. A query is left out when its line came since the last
    /// check and this connection did not ask for it, for example because
    /// another client asked. If the resolution or HDR changed, all video
    /// signal queries are sent. If another client asked only for the
    /// resolution, the other video values can stay old. Only receivers with
    /// `CommApiVers` 0301 or higher get checks, see
    /// [`Info::has_signal_check`](crate::Info::has_signal_check). The main
    /// zone counts as on when the state says so, for example after its power
    /// line came. The video queries are left out while a video read is due
    /// or waits for its write or its answers. A query that was not answered
    /// three times in a row is left out until a line for it comes. It must be
    /// above [`TelnetConfig::answer_quiet`], so that a query usually counts as
    /// not answered before the next check. A random wait of up to 0.5 s is
    /// added to each wait before a check. `None` turns the checks off. The
    /// default is 5 s.
    pub signal_check: Option<Duration>,
    /// The groups of queries that fill the state after a connect, in the order
    /// that they are sent. A group that is left out stays empty until the
    /// receiver reports a change, or until it is fetched with
    /// [`Avr::telnet_refresh_group`](crate::Avr::telnet_refresh_group). The
    /// default is [`QueryGroup::START_ORDER`]. [`QueryGroup::DEFAULT_ORDER`]
    /// has all groups. A start of a receiver that was read with `AppCommand`
    /// asks its own list first, and then the groups here that are not in
    /// [`QueryGroup::START_ORDER`].
    ///
    /// Each time `PSSWR ?` gets no answer, the connection asks `CV?`, if the
    /// receiver offers it and the groups do not have it: some receivers
    /// report the subwoofer there as `CVSW ON` or `CVSW OFF`. If
    /// [`Info::absent`] has [`Query::Subwoofer`], `CV?` takes the place of
    /// `PSSWR ?` in each list of group queries, with the same conditions. If
    /// the groups have `CV?`, refresh [`QueryGroup::Sound`] to read the
    /// subwoofer of such receivers again.
    pub query_groups: &'static [QueryGroup],
    /// Time after a power-on command in which no other line is written. A
    /// receiver that wakes up from standby ignores lines that come too soon.
    /// It applies to [`Command::DevicePowerOn`](crate::Command::DevicePowerOn)
    /// and [`Command::PowerOn`](crate::Command::PowerOn) when the state does
    /// not say that a zone is on. HTTP requests are not held.
    /// [`Command::Raw`](crate::Command::Raw) does not start the hold, but its
    /// line waits for a hold that runs. The hold ends when the connection
    /// ends. The protocol asks for 1 s. Zero turns it off. It must not be
    /// above [`TelnetConfig::keep_alive`]. The default is 0.5 s.
    pub power_on_hold: Duration,
}

impl Default for TelnetConfig {
    fn default() -> Self {
        Self {
            port: TELNET_PORT,
            connect_timeout: Duration::from_secs(2),
            write_timeout: Duration::from_secs(2),
            keep_alive: Duration::from_secs(30),
            reconnect_min: Duration::from_millis(500),
            reconnect_max: Duration::from_secs(30),
            stable_after: Duration::ZERO,
            command_interval: Duration::from_millis(50),
            query_interval: Duration::from_millis(50),
            query_quiet: Duration::from_millis(50),
            answer_quiet: Duration::from_secs(2),
            signal_wait_min: Duration::from_millis(300),
            signal_wait_max: Duration::from_millis(1200),
            signal_check: Some(Duration::from_secs(5)),
            query_groups: QueryGroup::START_ORDER,
            power_on_hold: Duration::from_millis(500),
        }
    }
}

impl TelnetConfig {
    /// The wait after `wait` to connect again: twice as long, up to
    /// [`TelnetConfig::reconnect_max`].
    fn doubled_wait(&self, wait: Duration) -> Duration {
        wait.saturating_mul(2).min(self.reconnect_max)
    }

    /// Checks the settings. [`AvrBuilder::connect`](crate::AvrBuilder::connect)
    /// does this too.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] if a setting is not valid. The
    /// [`ConfigRule`](crate::ConfigRule) in it names the broken rule.
    pub fn check(&self) -> Result<(), Error> {
        let times = [
            self.connect_timeout,
            self.write_timeout,
            self.keep_alive,
            self.reconnect_min,
            self.answer_quiet,
        ];
        if times.iter().any(Duration::is_zero) {
            return Err(Error::InvalidConfig(ConfigRule::TelnetZeroTime));
        }
        if self.reconnect_min > self.reconnect_max {
            return Err(Error::InvalidConfig(ConfigRule::TelnetReconnectMinAboveMax));
        }
        if self.power_on_hold > self.keep_alive {
            return Err(Error::InvalidConfig(
                ConfigRule::TelnetPowerOnHoldAboveKeepAlive,
            ));
        }
        if self.signal_wait_min > self.signal_wait_max {
            return Err(Error::InvalidConfig(
                ConfigRule::TelnetSignalWaitMinAboveMax,
            ));
        }
        if self
            .signal_check
            .is_some_and(|every| every <= self.answer_quiet)
        {
            return Err(Error::InvalidConfig(
                ConfigRule::TelnetSignalCheckNotAboveAnswerQuiet,
            ));
        }
        Ok(())
    }
}

/// State of the telnet connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TelnetStatus {
    /// There is no connection. A task that is running tries to connect again.
    Disconnected,
    /// The connection is open.
    Connected,
}

impl TelnetStatus {
    /// The connection is open.
    pub(crate) fn is_connected(self) -> bool {
        self == Self::Connected
    }
}

/// An event from the receiver, as it was sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TelnetEvent {
    /// Zone of the event.
    pub zone: EventZone,
    /// Event.
    pub event: Event,
    /// Text after the event.
    pub parameter: Box<str>,
}

/// What to ask a receiver for on telnet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Ask<'a> {
    /// A value that the library knows. The query depends on the brand.
    Query(Query),
    /// The queries of a group, as [`Avr::telnet_refresh_group`] sends them:
    /// without the queries of values that the receiver does not offer. A
    /// group can then have no query. A wait does not wait for the queries
    /// that the current sound mode does not answer, see [`AskWait::waited`].
    ///
    /// [`Avr::telnet_refresh_group`]: crate::Avr::telnet_refresh_group
    Group(QueryGroup),
    /// A query as text, for example `PSDYNEQ ?`, for a query that the library
    /// does not know, such as one of an older or a newer model. It must end
    /// with `?`, have no control character and be at most 134 bytes long.
    Raw(&'a str),
}

/// The result of [`Avr::telnet_ask_wait`](crate::Avr::telnet_ask_wait) and
/// [`Avr::telnet_refresh_wait`](crate::Avr::telnet_refresh_wait).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct AskWait {
    /// The queries that it waited for, each once, in the order of the asked
    /// list. A query with no text before its `?` is not waited for.
    /// A query of the refresh or of an [`Ask::Group`] is not waited for if
    /// the receiver does not answer it in the current sound mode, see
    /// [`SoundModeUse::answers`]. If no query of this list was answered,
    /// `unanswered` has all of them, except a `DC?` that counted as not
    /// answered. [`AskWait::none_answered`] tells if none was answered.
    pub waited: Vec<Cow<'static, str>>,
    /// The queries that were not answered, each once. `DC?` (digital codec)
    /// is left out when it counts as not answered: many receivers that have
    /// the value do not answer it. A `DC?` that is still open at the time
    /// limit is given.
    /// [`query_for_text`](denon_marantz_proto::telnet::query_for_text) gives
    /// the [`Query`](denon_marantz_proto::telnet::Query) of a known text.
    pub unanswered: Vec<Cow<'static, str>>,
    /// True if the time limit came first. `unanswered` then also has the
    /// queries that still wait for their write or their answer. These stay in
    /// the queue, and their answers can still come as events. It can be true
    /// with no unanswered query, when the limit came while it waited for more
    /// lines of an answer. False if each query was answered or counted as not
    /// answered after [`TelnetConfig::answer_quiet`].
    pub timed_out: bool,
    /// The waited queries that counted as not answered and that `unanswered`
    /// leaves out, each once: a `DC?` without an answer.
    pub quiet_missed: Vec<Cow<'static, str>>,
}

impl AskWait {
    /// True if it waited for at least one query and none of them was
    /// answered. A `DC?` that counted as not answered counts as such here,
    /// although `unanswered` leaves it out. With `timed_out`, a query that
    /// still waits for its write or its answer also counts as not answered.
    #[must_use]
    pub fn none_answered(&self) -> bool {
        !self.waited.is_empty()
            && self
                .waited
                .iter()
                .all(|query| self.unanswered.contains(query) || self.quiet_missed.contains(query))
    }
}

impl From<Query> for Ask<'_> {
    fn from(query: Query) -> Self {
        Self::Query(query)
    }
}

impl From<QueryGroup> for Ask<'_> {
    fn from(group: QueryGroup) -> Self {
        Self::Group(group)
    }
}

/// The error for a line that may have been written, at least in part, before
/// the connection ended.
fn maybe_written(host: &str) -> Error {
    send_error(
        host,
        std::io::Error::other("the connection ended while the line was sent"),
    )
}

/// The error for a line to `host` of which a part can have been written.
fn send_error(host: &str, source: std::io::Error) -> Error {
    Error::Network {
        request: format!("telnet send to {host}"),
        source: Box::new(source),
        sent: true,
    }
}

/// A line to send. The caller waits for `done`.
struct Outgoing {
    line: String,
    done: Option<oneshot::Sender<Result<(), Error>>>,
    /// A power-on command: the next write waits for
    /// [`TelnetConfig::power_on_hold`].
    hold: bool,
}

impl Outgoing {
    /// A line with no waiter and no hold, for example the keep-alive query.
    const fn internal(line: String) -> Self {
        Self {
            line,
            done: None,
            hold: false,
        }
    }

    /// Tells the caller that the line was not sent.
    fn fail(self) {
        if let Some(done) = self.done {
            let _ = done.send(Err(Error::NotConnected));
        }
    }
}

/// What the task is asked to do.
enum Request {
    Send(Outgoing),
    /// Ask the receiver for its state again.
    Refresh,
    /// Ask the receiver for one group of values.
    RefreshGroup(QueryGroup),
    /// Ask the receiver these queries.
    Queries(Vec<Cow<'static, str>>),
    /// Tell the caller when the receiver has answered the queries, or was
    /// quiet for too long, or at `deadline`, see [`SyncResult`].
    /// `start` is true for the wait of the start, see [`Queue::start_missed`].
    Synced {
        done: oneshot::Sender<Result<SyncResult, Error>>,
        deadline: Instant,
        start: bool,
    },
    /// Ask the receiver these queries, and tell the caller when they are
    /// answered, or count as not answered, or at `deadline`.
    AskWait {
        texts: AskTexts,
        mode: SoundModeUse,
        reply: AskReply,
        deadline: Instant,
    },
    /// As [`Request::Refresh`], then ask `extra`, and tell the caller as
    /// [`Request::AskWait`] does for the refresh queries and `extra`.
    RefreshWait {
        extra: AskTexts,
        mode: SoundModeUse,
        reply: AskReply,
        deadline: Instant,
    },
}

/// Query texts to ask, from [`Ask`] values or a refresh.
#[derive(Debug, Default)]
pub(crate) struct AskTexts {
    /// The query texts, in the order that they are asked.
    queries: Vec<Cow<'static, str>>,
    /// One value for each query: true if the caller named it with
    /// [`Ask::Query`] or [`Ask::Raw`], false if it comes from an
    /// [`Ask::Group`] or the refresh. See [`Queue::wait_for_asked`].
    named: Vec<bool>,
    /// Gets what the queue found out about the order, see [`OrderProof`].
    order_proof: Option<Arc<std::sync::Mutex<OrderOutcome>>>,
}

impl AskTexts {
    /// No queries, with room for `capacity` queries.
    pub(crate) fn with_capacity(capacity: usize) -> Self {
        Self {
            queries: Vec::with_capacity(capacity),
            named: Vec::with_capacity(capacity),
            order_proof: None,
        }
    }

    /// Returns true if there is no query.
    pub(crate) const fn is_empty(&self) -> bool {
        self.queries.is_empty()
    }

    /// The query texts.
    pub(crate) fn into_queries(self) -> Vec<Cow<'static, str>> {
        self.queries
    }

    /// Adds the queries of `other` at the end. `other` must have no order
    /// proof.
    fn append(&mut self, other: Self) {
        debug_assert!(other.order_proof.is_none());
        self.queries.extend(other.queries);
        self.named.extend(other.named);
    }

    /// Adds a query.
    pub(crate) fn push(&mut self, query: Cow<'static, str>, named: bool) {
        self.queries.push(query);
        self.named.push(named);
    }
}

/// How the task answers a caller that waits for asked queries.
struct AskReply {
    /// Gets the queries that the caller waits for, when the wait begins.
    waited: oneshot::Sender<Vec<Cow<'static, str>>>,
    /// Gets [`Asked::quiet_missed`], before the end of the wait.
    quiet_missed: oneshot::Sender<Vec<Cow<'static, str>>>,
    /// Gets the end of the wait.
    done: oneshot::Sender<Result<SyncResult, Error>>,
}

impl Refuse for Request {
    /// Fails only a [`Request::Send`]. The other requests are dropped.
    fn refuse(self) {
        if let Self::Send(outgoing) = self {
            outgoing.fail();
        }
    }
}

/// How a wait for the answers ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum SyncResult {
    /// No query waits for a write and none for its answer. For a wait for
    /// asked queries, only these queries count. Gives the queries that were
    /// not answered, without the ones of [`is_quiet_miss`], except for the
    /// wait of a probe.
    Done(Vec<Cow<'static, str>>),
    /// The time limit came first. Gives the queries that were open then: not
    /// answered, written without an answer yet, lists without their `END`
    /// line, and not written yet. For a wait for asked queries, only these
    /// queries count.
    TimedOut(Vec<Cow<'static, str>>),
}

/// The telnet connection of one receiver.
#[derive(Debug)]
pub(crate) struct Telnet {
    /// The host of the receiver.
    host: Box<str>,
    config: TelnetConfig,
    /// See [`AvrBuilder::background_pause`](crate::AvrBuilder::background_pause).
    background_pause: Duration,
    /// See [`Absent`].
    absent: Arc<Absent>,
    events: broadcast::Sender<TelnetEvent>,
    status: watch::Sender<TelnetStatus>,
    /// Set when the next event with the last value is a real change. The task
    /// then forgets the last values before it reads on.
    forget: Arc<AtomicBool>,
    /// See [`Retry`].
    retry: Arc<Retry>,
    /// The task, also one that is stopping. The lock lets only one connect or
    /// disconnect run at a time.
    task: Mutex<Option<Task>>,
    /// Span of the task logs.
    span: Span,
}

/// A call that asks the task to end its wait to connect again, see
/// [`Worker::reconnect`]. Only two points clear it: the loss of a connection,
/// so a call while connected does not count, and the start of a try, which
/// serves every call before it. So a call during a try counts for the wait
/// after it.
#[derive(Debug, Default)]
struct Retry {
    asked: AtomicBool,
    wake: Notify,
}

impl Retry {
    /// Asks for a try now, or after the try that runs.
    fn ask(&self) {
        self.asked.store(true, Ordering::Relaxed);
        self.wake.notify_waiters();
    }

    /// True if a call came since the last clear.
    fn is_asked(&self) -> bool {
        self.asked.load(Ordering::Relaxed)
    }

    fn clear(&self) {
        self.asked.store(false, Ordering::Relaxed);
    }
}

/// Changes [`Info::absent`] and the telnet queries together. Changed by
/// [`Telnet::set_absent`], and by the connection when it finds a value of
/// [`Query::is_optional_signal`] absent or present, see [`SignalMisses`].
/// The connection also raises [`Info::reported_quick_selects`] here.
#[derive(Debug)]
struct Absent {
    /// The value of [`Avr::info`](crate::Avr::info).
    info: Arc<RwLock<Arc<Info>>>,
    /// The groups of [`TelnetConfig::query_groups`].
    groups: &'static [QueryGroup],
    /// The queries for the current [`Info`]. The task reads the new value.
    queries: watch::Sender<Queries>,
    /// [`Info::absent`], for [`Telnet::watch_absent`].
    set: watch::Sender<QuerySet>,
    /// The misses of all connections of this [`Telnet`].
    misses: std::sync::Mutex<SignalMisses>,
    /// Held for each change, so that the channels get the changes in order.
    order: std::sync::Mutex<()>,
}

impl Absent {
    /// Changes [`Info::absent`] with `change`, and the queries if it
    /// changed.
    fn change(&self, change: impl FnOnce(&mut QuerySet)) {
        let _order = self.order.lock().unwrap_or_else(PoisonError::into_inner);
        // The lock of the info is not held while the channels change: a
        // caller can hold a borrow of a channel and read the info.
        let info = {
            let mut info = self.info.write().unwrap_or_else(PoisonError::into_inner);
            let mut absent = info.absent;
            change(&mut absent);
            if info.absent == absent {
                return;
            }
            Arc::make_mut(&mut info).absent = absent;
            Arc::clone(&info)
        };
        self.queries.send_replace(Queries::new(self.groups, &info));
        self.set.send_replace(info.absent);
    }

    /// Raises [`Info::reported_quick_selects`] to `names`, the length of the
    /// list of quick select names in the state.
    fn raise_quick_selects(&self, names: usize) {
        let reported = u8::try_from(names).unwrap_or(u8::MAX);
        let mut info = self.info.write().unwrap_or_else(PoisonError::into_inner);
        if info.reported_quick_selects < reported {
            Arc::make_mut(&mut info).reported_quick_selects = reported;
        }
    }

    /// A line came from the receiver. A line of a value of
    /// [`Query::is_optional_signal`] starts its count again, and removes the
    /// value from [`Info::absent`].
    fn line(&self, line: &str) {
        let Some(query) = Query::optional_signal_of_line(line) else {
            return;
        };
        self.misses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .line(query);
        if self.queries.borrow().offered.is_absent(query) {
            tracing::debug!(?query, "telnet value answered, not absent any more");
            self.change(|absent| {
                absent.remove(query);
            });
        }
    }

    /// The receiver handled `query` and sent no answer: a query that was
    /// written later was answered. Adds a value of
    /// [`Query::is_optional_signal`] to [`Info::absent`] after
    /// [`SignalMisses::LIMIT`] such misses in a row.
    fn missed(&self, query: Query) {
        let found = self
            .misses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .miss(query);
        if found && !self.queries.borrow().offered.is_absent(query) {
            tracing::debug!(?query, "telnet value not answered in a row, absent");
            self.change(|absent| {
                absent.insert(query);
            });
        }
    }
}

/// A running task.
#[derive(Debug)]
struct Task {
    shutdown: watch::Sender<bool>,
    requests: mpsc::Sender<Request>,
    handle: JoinHandle<()>,
}

impl Task {
    /// True while the task runs and is not told to stop.
    fn is_running(&self) -> bool {
        !self.handle.is_finished() && !*self.shutdown.borrow()
    }

    /// Tells the task to stop and waits until it ends. The task closes its
    /// connection first, which takes up to [`tcp::CLOSE_LIMIT`].
    async fn stop(&mut self) {
        self.shutdown.send_replace(true);
        if !self.handle.is_finished() {
            let _ = (&mut self.handle).await;
        }
    }
}

/// The queries that ask for the state of the receiver.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Queries {
    /// A receiver with only the main zone reports its power on the device
    /// power event.
    single_zone: bool,
    /// The groups that the connection fetches, in this order.
    groups: &'static [QueryGroup],
    /// Queries of values that the receiver does not offer are left out of
    /// the lists, see [`Info::offers`] and [`Queries::group_text`].
    offered: Offered,
    /// The tuner has DAB: the DAB queries go with the tuner queries.
    dab: bool,
    /// The receiver gets signal checks, see [`Info::has_signal_check`].
    signal_check: bool,
    /// See [`Queries::subwoofer_follow_up`].
    follow_up: Option<MissFollowUp>,
}

impl Queries {
    fn new(groups: &'static [QueryGroup], info: &Info) -> Self {
        let mut queries = Self {
            single_zone: info.single_zone(),
            groups,
            offered: info.offered(),
            dab: info.has_dab(),
            signal_check: info.has_signal_check(),
            follow_up: None,
        };
        queries.follow_up = queries.find_subwoofer_follow_up();
        queries
    }

    /// The brand of the receiver.
    const fn brand(self) -> Brand {
        self.offered.brand()
    }

    /// Returns false for a query of a value that the receiver does not
    /// offer, see [`Info::offers`].
    fn wanted(self, query: &str) -> bool {
        self.offered.offers_text(query)
    }

    /// The queries of `group` that the receiver offers, as
    /// [`Avr::telnet_refresh_group`](crate::Avr::telnet_refresh_group) sends
    /// them.
    pub(crate) fn group(self, group: QueryGroup) -> impl Iterator<Item = &'static str> {
        group_queries(self.brand(), group).filter_map(move |query| self.group_text(query))
    }

    /// The queries of the signal `part` that the receiver offers.
    pub(crate) fn signal(self, part: SignalPart) -> impl Iterator<Item = &'static str> + Clone {
        signal_queries(self.brand(), part).filter(move |query| self.wanted(query))
    }

    /// `CV?` after a miss of `PSSWR ?`: a receiver that does not answer
    /// `PSSWR ?` can switch the subwoofer with `CVSW` and report it in the
    /// `CV?` list. `None` if the receiver does not offer the channel levels,
    /// or if the fetched groups ask `CV?` anyway.
    const fn subwoofer_follow_up(self) -> Option<MissFollowUp> {
        self.follow_up
    }

    /// Finds the value of [`Queries::subwoofer_follow_up`].
    fn find_subwoofer_follow_up(self) -> Option<MissFollowUp> {
        let brand = self.brand();
        let missed = Query::Subwoofer.text(brand)?;
        let ask = Query::ChannelVolume.text(brand)?;
        let fetched = queries(brand, self.groups).any(|query| query == ask);
        (self.wanted(ask) && !fetched).then_some(MissFollowUp { missed, ask })
    }

    /// The text to send for `query` of a group, or `None` if the receiver
    /// does not offer it. If [`Info::absent`] has [`Query::Subwoofer`], the
    /// query of [`Queries::subwoofer_follow_up`] takes the place of
    /// `PSSWR ?`, as no miss can ask it.
    pub(crate) fn group_text(self, query: &'static str) -> Option<&'static str> {
        if self.wanted(query) {
            return Some(query);
        }
        self.subwoofer_follow_up()
            .filter(|follow_up| {
                follow_up.missed == query && self.offered.is_absent(Query::Subwoofer)
            })
            .map(|follow_up| follow_up.ask)
    }

    /// The queries of the configured groups that are not in the start order.
    /// The start asks these after its own list.
    pub(crate) fn extra_start_queries(self) -> Vec<&'static str> {
        let groups = self.groups;
        groups
            .iter()
            .enumerate()
            .filter(|(index, group)| {
                !QueryGroup::START_ORDER.contains(group) && !groups[..*index].contains(group)
            })
            .flat_map(|(_, group)| self.group(*group))
            .collect()
    }

    fn all(self) -> VecDeque<Cow<'static, str>> {
        std::iter::once(power_query(self.single_zone))
            .chain(queries(self.brand(), self.groups).filter_map(|query| self.group_text(query)))
            .map(Cow::Borrowed)
            .collect()
    }
}

impl Telnet {
    /// The task logs in `span`.
    pub(crate) fn new(
        config: TelnetConfig,
        background_pause: Duration,
        info: &Arc<RwLock<Arc<Info>>>,
        span: Span,
    ) -> Self {
        let current = Arc::clone(&info.read().unwrap_or_else(PoisonError::into_inner));
        Self {
            host: current.host.as_str().into(),
            config,
            background_pause,
            absent: Arc::new(Absent {
                info: Arc::clone(info),
                groups: config.query_groups,
                queries: watch::Sender::new(Queries::new(config.query_groups, &current)),
                set: watch::Sender::new(current.absent),
                misses: std::sync::Mutex::new(SignalMisses::default()),
                order: std::sync::Mutex::new(()),
            }),
            events: broadcast::Sender::new(EVENT_CAPACITY),
            status: watch::Sender::new(TelnetStatus::Disconnected),
            forget: Arc::new(AtomicBool::new(false)),
            retry: Arc::default(),
            task: Mutex::new(None),
            span,
        }
    }

    /// The queries for the current [`Info`]. One value gives lists that
    /// all use the same [`Info::absent`].
    pub(crate) fn queries(&self) -> Queries {
        *self.absent.queries.borrow()
    }

    /// Replaces [`Info::absent`]. The lists that are built from now on use
    /// it, also in a running task. Lists that were built before stay as they
    /// are.
    pub(crate) fn set_absent(&self, absent: QuerySet) {
        self.absent.change(|set| *set = absent);
    }

    /// See [`Avr::watch_absent`](crate::Avr::watch_absent).
    pub(crate) fn watch_absent(&self) -> watch::Receiver<QuerySet> {
        self.absent.set.subscribe()
    }

    /// The connection asks for this group after a connect.
    pub(crate) fn fetches(&self, group: QueryGroup) -> bool {
        self.query_groups().contains(&group)
    }

    /// The groups that the connection asks for after a connect.
    pub(crate) const fn query_groups(&self) -> &'static [QueryGroup] {
        self.config.query_groups
    }

    /// The flag of [`Telnet::forget_values`], for a task that has no
    /// [`Telnet`].
    pub(crate) fn forget_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.forget)
    }

    pub(crate) fn subscribe_events(&self) -> broadcast::Receiver<TelnetEvent> {
        self.events.subscribe()
    }

    pub(crate) fn watch_status(&self) -> watch::Receiver<TelnetStatus> {
        self.status.subscribe()
    }

    /// Returns true if the connection is open now.
    pub(crate) fn is_connected(&self) -> bool {
        self.status.borrow().is_connected()
    }

    /// Opens the connection and starts the task. Opens nothing if the task
    /// runs. While the task waits to connect again, ends that wait, see
    /// [`Worker::reconnect`]. Waits first for a task that is told to stop,
    /// for example by a disconnect that was dropped.
    ///
    /// `first` replaces the queries of the first session: the groups of the
    /// settings are not asked then, unless the caller put them in `first`. A
    /// session after a lost connection asks for the groups of the settings
    /// again.
    ///
    /// Returns true if this call opened the connection, and false if a task
    /// already runs. A running task does not use `first`.
    pub(crate) async fn connect(
        &self,
        channels: &Channels,
        first: Option<Vec<&'static str>>,
    ) -> Result<bool, Error> {
        let mut task = self.task.lock().await;
        if let Some(old) = task.as_mut() {
            if old.is_running() {
                self.retry.ask();
                return Ok(false);
            }
            // A task that stops sets its status when it ends. The new status
            // must come after it.
            old.stop().await;
        }
        let stream = open(&self.host, &self.config).await?;
        let (shutdown, shutdown_receiver) = watch::channel(false);
        let (requests, request_receiver) = mpsc::channel(REQUEST_CAPACITY);
        let worker = Worker {
            host: self.host.to_string(),
            config: self.config,
            background_pause: self.background_pause,
            queries: self.absent.queries.subscribe(),
            absent: Arc::clone(&self.absent),
            first: first.map(|queries| queries.into_iter().map(Cow::Borrowed).collect()),
            channels: channels.clone(),
            events: self.events.clone(),
            status: self.status.clone(),
            forget: self.forget.clone(),
            retry: Arc::clone(&self.retry),
        };
        // The connection is open when this returns, so a command can follow.
        set_if_changed(&self.status, TelnetStatus::Connected);
        // The task owns the guard from the start, so the status is reset also
        // if the runtime drops the task before it runs.
        let guard = StatusGuard(self.status.clone());
        let handle = tokio::spawn(
            worker
                .run(stream, request_receiver, shutdown_receiver, guard)
                .instrument(self.span.clone()),
        );
        *task = Some(Task {
            shutdown,
            requests,
            handle,
        });
        Ok(true)
    }

    /// Stops the task and closes the connection. Holds the lock until the
    /// task ends, so a new connect cannot run while the old task still sets
    /// its status.
    pub(crate) async fn disconnect(&self) {
        let mut task = self.task.lock().await;
        if let Some(running) = task.as_mut() {
            running.stop().await;
        }
        *task = None;
    }

    /// Sends one line. Returns when it is written, or when it cannot be sent.
    /// With `hold`, the next write waits for [`TelnetConfig::power_on_hold`].
    pub(crate) async fn send(&self, line: String, hold: bool) -> Result<(), Error> {
        let (done, written) = oneshot::channel();
        self.request(Request::Send(Outgoing {
            line,
            done: Some(done),
            hold,
        }))
        .await?;
        // The task ended while the line waited or was written.
        written
            .await
            .unwrap_or_else(|_| Err(maybe_written(&self.host)))
    }

    /// Asks the task to query the state of the receiver again.
    pub(crate) async fn refresh(&self) -> Result<(), Error> {
        self.request(Request::Refresh).await
    }

    /// Asks the task to query one group of values.
    pub(crate) async fn refresh_group(&self, group: QueryGroup) -> Result<(), Error> {
        self.request(Request::RefreshGroup(group)).await
    }

    /// Makes the task forget the last values that it saw, so that the next
    /// event with the old value is a real change. A page of the web interface
    /// has set values then. It does not wait, and it does nothing for a
    /// connection that opens later.
    pub(crate) fn forget_values(&self) {
        self.forget.store(true, Ordering::Relaxed);
    }

    /// Waits until no query waits for a write and each written query is
    /// answered, or counts as not answered after
    /// [`TelnetConfig::answer_quiet`]. Gives the queries that were not
    /// answered, without the ones of [`is_quiet_miss`]. It is an error if the
    /// connection ends first, or if this takes longer than the keep-alive
    /// time.
    pub(crate) async fn sync(&self) -> Result<Vec<Cow<'static, str>>, Error> {
        let limit = self.config.keep_alive;
        match self.wait_for_answers(limit, false).await? {
            SyncResult::Done(not_answered) => Ok(not_answered),
            SyncResult::TimedOut(_) => Err(Error::Timeout {
                request: "telnet answers".to_owned(),
                limit,
                sent: true,
            }),
        }
    }

    /// As `sync`, for the start, with another limit. Gives the open queries
    /// if the limit comes first. The queries that were not answered before
    /// this call count too.
    pub(crate) async fn sync_start(&self, limit: Duration) -> Result<SyncResult, Error> {
        self.wait_for_answers(limit, true).await
    }

    async fn wait_for_answers(&self, limit: Duration, start: bool) -> Result<SyncResult, Error> {
        let (done, answered) = oneshot::channel();
        let deadline = time::from_now(limit);
        self.request(Request::Synced {
            done,
            deadline,
            start,
        })
        .await?;
        answered.await.unwrap_or(Err(Error::NotConnected))
    }

    /// Asks these queries after the ones that wait, and waits until each of
    /// them is answered or counts as not answered, or until `limit`. See
    /// [`Avr::telnet_ask_wait`](crate::Avr::telnet_ask_wait).
    pub(crate) async fn ask_wait(
        &self,
        texts: AskTexts,
        mode: SoundModeUse,
        limit: Duration,
    ) -> Result<AskWait, Error> {
        self.wait_request(limit, |reply, deadline| Request::AskWait {
            texts,
            mode,
            reply,
            deadline,
        })
        .await
    }

    /// As [`Telnet::ask_wait`] for named queries. Also tells if the last
    /// query proves the order, see [`OrderProof`]. Its wait also gets the
    /// misses of [`is_quiet_miss`].
    pub(crate) async fn ask_wait_in_order(
        &self,
        mut texts: AskTexts,
        limit: Duration,
    ) -> Result<(AskWait, OrderOutcome), Error> {
        let outcome = Arc::new(std::sync::Mutex::new(OrderOutcome::default()));
        texts.order_proof = Some(outcome.clone());
        let wait = self.ask_wait(texts, SoundModeUse::of(None), limit).await?;
        let outcome = std::mem::take(&mut *outcome.lock().unwrap_or_else(PoisonError::into_inner));
        Ok((wait, outcome))
    }

    /// Asks the task to query the state of the receiver again, then `extra`,
    /// and waits for these queries as [`Telnet::ask_wait`] does. See
    /// [`Avr::telnet_refresh_wait`](crate::Avr::telnet_refresh_wait).
    pub(crate) async fn refresh_wait(
        &self,
        extra: AskTexts,
        mode: SoundModeUse,
        limit: Duration,
    ) -> Result<AskWait, Error> {
        self.wait_request(limit, |reply, deadline| Request::RefreshWait {
            extra,
            mode,
            reply,
            deadline,
        })
        .await
    }

    /// Passes the request that `request` makes, and waits for its answer
    /// until `limit`.
    async fn wait_request(
        &self,
        limit: Duration,
        request: impl FnOnce(AskReply, Instant) -> Request,
    ) -> Result<AskWait, Error> {
        let (waited, waiting) = oneshot::channel();
        let (quiet_missed, mut quiet) = oneshot::channel();
        let (done, answered) = oneshot::channel();
        let reply = AskReply {
            waited,
            quiet_missed,
            done,
        };
        self.request(request(reply, time::from_now(limit))).await?;
        // The task drops the senders if it does not take the request.
        let waited = waiting.await.map_err(|_| Error::NotConnected)?;
        let (unanswered, timed_out) = match answered.await.unwrap_or(Err(Error::NotConnected))? {
            SyncResult::Done(unanswered) => (unanswered, false),
            SyncResult::TimedOut(unanswered) => (unanswered, true),
        };
        Ok(AskWait {
            waited,
            unanswered,
            timed_out,
            // Sent before the end of the wait.
            quiet_missed: quiet.try_recv().unwrap_or_default(),
        })
    }

    /// Asks the task to send these queries after the ones that wait.
    pub(crate) async fn ask<Q: Into<Cow<'static, str>>>(
        &self,
        queries: impl IntoIterator<Item = Q>,
    ) -> Result<(), Error> {
        let queries = queries.into_iter().map(Into::into).collect();
        self.request(Request::Queries(queries)).await
    }

    /// Passes a request to the task. A request is refused while there is no
    /// connection: it would be sent late, after a connect.
    async fn request(&self, request: Request) -> Result<(), Error> {
        if !self.is_connected() {
            return Err(Error::NotConnected);
        }
        let requests = {
            let task = self.task.lock().await;
            task.as_ref()
                .filter(|task| task.is_running())
                .map(|task| task.requests.clone())
        };
        requests
            .ok_or(Error::NotConnected)?
            .send(request)
            .await
            .map_err(|_| Error::NotConnected)
    }
}

impl Drop for Task {
    /// Tells the task to stop when the value is dropped, for example with the
    /// `Avr`. The task is not aborted, so that it can close the connection.
    /// It sets the status to disconnected, then closes the connection in the
    /// background if one is open, which takes up to [`tcp::CLOSE_LIMIT`].
    fn drop(&mut self) {
        self.shutdown.send_replace(true);
    }
}

/// Sets the status to disconnected when the task ends, also if the runtime
/// drops the task.
struct StatusGuard(watch::Sender<TelnetStatus>);

impl Drop for StatusGuard {
    fn drop(&mut self) {
        set_if_changed(&self.0, TelnetStatus::Disconnected);
    }
}

/// Why a session ended.
enum End {
    Shutdown,
    Closed,
    Failed(std::io::Error),
    Silent,
}

impl std::fmt::Display for End {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shutdown => f.write_str("stopped"),
            Self::Closed => f.write_str("closed by the receiver"),
            Self::Failed(error) => write!(f, "read or write failed: {error}"),
            Self::Silent => f.write_str("no answer to the keep-alive query"),
        }
    }
}

struct Worker {
    host: String,
    config: TelnetConfig,
    background_pause: Duration,
    queries: watch::Receiver<Queries>,
    /// See [`Absent`].
    absent: Arc<Absent>,
    /// The queries of the first session, if they are not the ones of `queries`.
    first: Option<VecDeque<Cow<'static, str>>>,
    channels: Channels,
    events: broadcast::Sender<TelnetEvent>,
    status: watch::Sender<TelnetStatus>,
    forget: Arc<AtomicBool>,
    retry: Arc<Retry>,
}

/// Removes the queries with an answer prefix of `len` that `line` answers
/// from `missed`, and notes them as answered.
fn forget_late_answer(
    answers: &mut AnswerTracker,
    missed: &mut Vec<Cow<'static, str>>,
    line: &str,
    len: usize,
) {
    let mut index = 0;
    while let Some(query) = missed.get(index) {
        if answer_prefix(query).len() == len && answers.answers(query, line) {
            answers.late_answer(missed.remove(index));
        } else {
            index += 1;
        }
    }
}

/// True if `query` waits for its write in `background` or for its answer.
fn is_waiting(
    background: &VecDeque<Cow<'static, str>>,
    answers: &AnswerTracker,
    query: &str,
) -> bool {
    background.iter().any(|waiting| waiting == query) || answers.open().any(|open| open == query)
}

/// Longest time a query waits after the last write for the answers to end.
const MAX_QUERY_WAIT: Duration = Duration::from_secs(1);

/// Work that waits for a write.
struct Queue {
    /// Lines from the caller, and the keep-alive query.
    user: VecDeque<Outgoing>,
    /// Queries that fill the state.
    background: VecDeque<Cow<'static, str>>,
    /// When the last line was written.
    last_write: Option<Instant>,
    /// When the last line from the caller was written.
    last_user_write: Option<Instant>,
    /// No line is written before this, see [`TelnetConfig::power_on_hold`].
    held_until: Option<Instant>,
    /// When a line came that answers a written query, or that belongs to an
    /// answer and came within [`ANSWER_SETTLE`] after an answer. Lines that
    /// answer no query of this connection do not count.
    last_busy: Option<Instant>,
    /// When a query started to wait while nothing else waited.
    waiting_since: Option<Instant>,
    /// The written queries that are not answered yet.
    answers: AnswerTracker,
    /// The brand of the receiver.
    brand: Brand,
    /// When a line answered a query, or when the connection opened.
    last_answer: Instant,
    /// As `last_answer`, or when a query was written, or when a line came
    /// that belongs to a query that was answered, within [`ANSWER_SETTLE`]
    /// after the last answer.
    last_activity: Instant,
    /// Callers that wait until the queries are answered.
    waiters: Vec<Waiter>,
    /// Queries that were not answered while no wait of the start waited,
    /// since the connection opened or since the last such wait began. The
    /// start begins its wait after its pages, so a query can count as not
    /// answered before. A late answer removes its query. The queries of
    /// [`is_quiet_miss`] are not in it.
    start_missed: Vec<Cow<'static, str>>,
    /// For each query of [`SIGNAL_CHECK`], how often in a row it was not
    /// answered, up to [`SIGNAL_CHECK_MISSES`].
    check_misses: [u8; SIGNAL_CHECK.len()],
    /// Queries that were last added by the connection itself, not by the
    /// caller: hint reads, checks and other follow-up reads. A miss of such a
    /// query is not reported to the waits.
    own: Vec<&'static str>,
    /// See [`MissCounter`].
    miss_counter: Option<MissCounter>,
}

/// Gives the values of [`Query::is_optional_signal`] whose query the
/// receiver handled without an answer to [`Absent::missed`], before the
/// callers that wait are told. Only while the main zone is on, as for
/// [`Query::silence_proves_absent`] and the signal checks.
struct MissCounter {
    absent: Arc<Absent>,
    channels: Channels,
}

/// A caller that waits until the queries are answered.
struct Waiter {
    done: oneshot::Sender<Result<SyncResult, Error>>,
    /// Queries that were not answered while it waited, and got no late
    /// answer. For a wait for asked queries, only these queries.
    missed: Vec<Cow<'static, str>>,
    /// When it stops waiting and gets the open queries.
    deadline: Instant,
    /// The wait of the start.
    start: bool,
    /// The queries that it waits for. `None` waits for all queries.
    asked: Option<Asked>,
}

impl Waiter {
    /// Adds the queries in `missed` that it waits for. The queries from
    /// `shown` on are quiet misses: a probe gets them as misses, another
    /// wait for asked queries keeps them in [`Asked::quiet_missed`]. A query
    /// can be written twice: it is added once. A wait for asked queries gets
    /// only its own.
    fn add_missed(&mut self, missed: &[Cow<'static, str>], shown: usize) {
        // A probe must know each query without an answer.
        let probe = self
            .asked
            .as_ref()
            .is_some_and(|asked| asked.order_proof.is_some());
        if let Some(asked) = self.asked.as_mut().filter(|_| !probe) {
            for query in &missed[shown..] {
                if asked.remaining.contains(query) && !asked.quiet_missed.contains(query) {
                    asked.quiet_missed.push(query.clone());
                }
            }
        }
        let missed = if probe { missed } else { &missed[..shown] };
        for query in missed {
            let wanted = self
                .asked
                .as_ref()
                .is_none_or(|asked| asked.remaining.contains(query));
            if wanted && !self.missed.contains(query) {
                self.missed.push(query.clone());
            }
        }
    }
}

/// The power query of the main zone: `PW?` on a receiver with one zone,
/// else `ZM?`.
pub(crate) const fn power_query(single_zone: bool) -> &'static str {
    if single_zone {
        DEVICE_POWER_QUERY
    } else {
        MAIN_ZONE_POWER_QUERY
    }
}

/// What the queue found out about the order of the asked queries, see
/// [`OrderProof`].
#[derive(Debug, Default)]
pub(crate) struct OrderOutcome {
    /// True if the last asked query was written after all the others, no
    /// other write of its text waited for an answer then, and it was
    /// answered. Answers are matched by text, see
    /// [`Probe::complete`](crate::Probe::complete).
    pub(crate) proven: bool,
    /// Asked queries that were written again after the last asked query, for
    /// example by a refresh or a signal check. Their last write is not
    /// proven to be handled.
    pub(crate) late: Vec<Cow<'static, str>>,
}

/// Whether the receiver handled each asked query: the last asked query was
/// written after all the others and was answered. The receiver handles the
/// queries in the order of their writes.
struct OrderProof {
    /// Gets the result.
    outcome: Arc<std::sync::Mutex<OrderOutcome>>,
    /// The other asked queries that were not written yet.
    unwritten: Vec<Cow<'static, str>>,
    /// True if the last asked query was written after all the others and no
    /// other write of its text waited for an answer then.
    last_written: bool,
}

impl OrderProof {
    fn outcome(&self) -> std::sync::MutexGuard<'_, OrderOutcome> {
        self.outcome.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// True for the digital codec query. Many receivers that have the value do
/// not answer it, so a miss of it is not logged, and only the wait of a
/// probe gets it.
fn is_quiet_miss(query: &str) -> bool {
    query_for_text(query) == Some(Query::DigitalCodec)
}

/// A query that the connection asks by itself when another query counts as
/// not answered.
#[derive(Debug, Clone, Copy)]
struct MissFollowUp {
    /// The query without an answer.
    missed: &'static str,
    /// The query to ask then.
    ask: &'static str,
}

/// The queries of a caller that waits for these queries only, see
/// [`Request::AskWait`] and [`Request::RefreshWait`].
struct Asked {
    /// The queries that the caller asked.
    queries: Vec<Cow<'static, str>>,
    /// The asked queries that still wait for their write or their answer.
    /// A query leaves when it does not wait any more, and does not come back
    /// when it is asked again later.
    remaining: Vec<Cow<'static, str>>,
    /// When a line answered an asked query, or when they were asked.
    last_answer: Instant,
    /// As `last_answer`, or when a line of an asked query came within
    /// [`ANSWER_SETTLE`] after it.
    last_line: Instant,
    /// See [`OrderProof`]. The last query of `queries` is the one that
    /// proves the order.
    order_proof: Option<OrderProof>,
    /// The asked queries of [`is_quiet_miss`] that counted as not answered
    /// and got no late answer. Empty for the wait of a probe: it gets them
    /// as misses. At the deadline, a query that is still in `remaining` is
    /// removed, see [`Queue::end_late_waiters`].
    quiet_missed: Vec<Cow<'static, str>>,
    /// Gets `quiet_missed` when the wait ends.
    quiet_reply: oneshot::Sender<Vec<Cow<'static, str>>>,
}

impl Waiter {
    /// Ends the wait with its missed queries.
    fn end_done(mut self) {
        let missed = std::mem::take(&mut self.missed);
        self.end(SyncResult::Done(missed));
    }

    /// Ends the wait. A wait for asked queries gets its quiet misses first,
    /// see [`AskReply::quiet_missed`].
    fn end(self, result: SyncResult) {
        if let Some(asked) = self.asked {
            let _ = asked.quiet_reply.send(asked.quiet_missed);
        }
        let _ = self.done.send(Ok(result));
    }
}

/// When to ask the signal after a hint, see
/// [`TelnetConfig::signal_wait_min`], and when to check it, see
/// [`TelnetConfig::signal_check`].
#[derive(Debug, Default)]
struct SignalHint {
    /// When the signal queries are added.
    due: Option<Instant>,
    /// The parts that are asked at `due`.
    read: SignalRead,
    /// `due` is the second read after an answer without values.
    again_due: bool,
    /// The last read was the first one after a hint or a changed check
    /// answer, and asked the video signal.
    may_ask_again: bool,
    /// The last audio sample rate that the receiver sent by itself. It
    /// repeats it every few seconds.
    sample_rate: String,
    /// When the signal is checked next, see [`TelnetConfig::signal_check`].
    check_at: Option<Instant>,
    /// Time between checks.
    check_every: Duration,
    /// The lines of [`SIGNAL_CHECK`] that came since the last check, and that
    /// this connection did not ask for.
    fresh: [bool; SIGNAL_CHECK.len()],
    /// The answer prefix of the last video query of a check, while its
    /// answers did not come yet.
    checking: Option<&'static str>,
}

impl SignalHint {
    /// Checks the signal every `check_every` plus `jitter`, or never if it
    /// is `None`.
    fn new(now: Instant, check_every: Option<Duration>, jitter: Duration) -> Self {
        Self {
            check_at: check_every.map(|every| time::after(now, every.saturating_add(jitter))),
            check_every: check_every.unwrap_or_default(),
            ..Self::default()
        }
    }

    /// Checks a line from the receiver. `answer` says how the line belongs to
    /// the queries of this connection: only `Other` lines are hints. `wait`
    /// gives a random wait.
    fn line(
        &mut self,
        line: &str,
        answer: AnswerLine,
        now: Instant,
        wait: impl FnOnce() -> Duration,
    ) {
        // Only lines that the receiver sends by itself keep the sample rate.
        // A new sample rate in an answer to this connection is found when the
        // receiver repeats it.
        let hint = answer == AnswerLine::Other && self.is_hint(line);
        if answer == AnswerLine::Other
            && let Some(index) = signal_check_index(line)
        {
            self.fresh[index] = true;
        }
        match input_resolution(line).map(|value| matches!(value.trim(), "" | "---")) {
            // The answer to a check has only the resolution and HDR.
            Some(false) if answer == AnswerLine::Answer && self.checking.is_some() => {}
            Some(false) => {
                // Somebody asked, so the video values are new. The channels
                // are still asked.
                self.read.video = false;
                if !self.read.channels {
                    self.due = None;
                    self.again_due = false;
                }
                self.may_ask_again = false;
            }
            // The answer came before the receiver had the new values.
            Some(true) => {
                if answer == AnswerLine::Answer && self.may_ask_again {
                    self.may_ask_again = false;
                    if self.due.is_none() {
                        self.due = Some(time::after(now, SIGNAL_AGAIN));
                        self.read.video = true;
                        self.again_due = true;
                    }
                }
            }
            None if hint => {
                self.read = SignalRead {
                    video: true,
                    channels: true,
                };
                // Later hints of the burst do not move the time.
                if self.due.is_none() {
                    self.due = Some(time::after(now, wait()));
                    self.again_due = false;
                }
            }
            None => {}
        }
    }

    /// True for a line that starts with `MS` or `SSINFAISSIG`, or for a new
    /// audio sample rate.
    fn is_hint(&mut self, line: &str) -> bool {
        let Some(rate) = line.strip_prefix("SSINFAISFSV ") else {
            return line.starts_with("MS") || line.starts_with("SSINFAISSIG");
        };
        let rate = rate.trim();
        if self.sample_rate == rate {
            return false;
        }
        // The first value is no change.
        let changed = !self.sample_rate.is_empty();
        self.sample_rate.clear();
        self.sample_rate.push_str(rate);
        changed
    }

    /// Checks a line after the duplicate filter. `new` is true if the filter
    /// let it through. A changed answer to a check asks the video signal.
    fn check_line(&mut self, line: &str, answer: AnswerLine, new: bool, now: Instant) {
        let Some(last) = self.checking else {
            return;
        };
        if answer != AnswerLine::Answer
            || !SIGNAL_CHECK[..SIGNAL_CHECK_VIDEO]
                .iter()
                .any(|(_, prefix)| line.starts_with(prefix))
        {
            return;
        }
        if line.starts_with(last) || new {
            self.checking = None;
        }
        if new {
            self.read.video = true;
            self.due.get_or_insert(now);
        }
    }

    /// Takes the next check. Returns the queries of [`SIGNAL_CHECK`] whose
    /// line did not come since the last check. `jitter` is added to the next
    /// time.
    fn take_check(&mut self, now: Instant, jitter: Duration) -> [bool; SIGNAL_CHECK.len()] {
        self.check_at = Some(time::after(now, self.check_every.saturating_add(jitter)));
        // A check whose answers did not come has ended.
        self.checking = None;
        let ask = self.fresh.map(|fresh| !fresh);
        self.fresh = [false; SIGNAL_CHECK.len()];
        ask
    }

    /// Takes the due time and the parts to ask when the queries are added.
    const fn take_due(&mut self) -> SignalRead {
        let read = self.read;
        self.due = None;
        // A video read gives the same answers.
        if read.video {
            self.checking = None;
        }
        self.may_ask_again = read.video && !self.again_due;
        self.read = SignalRead {
            video: false,
            channels: false,
        };
        self.again_due = false;
        read
    }
}

/// The parts of the signal that a hint asks.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
struct SignalRead {
    /// The video signal.
    video: bool,
    /// The channels. Some receivers do not send the input channels by
    /// themselves when the audio signal changes.
    channels: bool,
}

/// The queries of a signal check, see [`TelnetConfig::signal_check`], and
/// the start of their answer lines. The video queries come first.
const SIGNAL_CHECK: [(&str, &str); 7] = [
    ("SSINFSIGRES ?", "SSINFSIGRES I"),
    ("SSINFSIGHDR ?", "SSINFSIGHDR I"),
    ("SSINFAISFSV ?", "SSINFAISFSV "),
    ("SYSDA ?", "SYSDA "),
    ("SYSMI ?", "SYSMI "),
    ("OPINFINS ?", "OPINFINS "),
    ("OPINFASP ?", "OPINFASP "),
];

/// The index in [`SIGNAL_CHECK`] of the query that `line` answers.
fn signal_check_index(line: &str) -> Option<usize> {
    SIGNAL_CHECK
        .iter()
        .position(|(_, prefix)| line.starts_with(prefix))
}

/// A query of [`SIGNAL_CHECK`] that was not answered this often in a row is
/// left out of the checks, until a line for it comes.
const SIGNAL_CHECK_MISSES: u8 = 3;

/// The number of video queries at the start of [`SIGNAL_CHECK`].
const SIGNAL_CHECK_VIDEO: usize = 2;

/// Longest random wait added to the time between signal checks.
const SIGNAL_CHECK_JITTER: Duration = Duration::from_millis(500);

/// Wait before the video signal is asked again after an answer without values.
const SIGNAL_AGAIN: Duration = Duration::from_secs(1);

/// The input resolution of a line, which every answer with the video values
/// has. Some receivers send `---` by themselves when the input signal is
/// lost, before the new values are known.
fn input_resolution(line: &str) -> Option<&str> {
    line.strip_prefix("SSINFSIGRES I")
        .or_else(|| line.strip_prefix("SYSDVIN "))
}

/// A random time from `min` to `max`.
fn random_wait(min: Duration, max: Duration) -> Duration {
    use std::hash::{BuildHasher, Hasher, RandomState};
    let span = u64::try_from(max.saturating_sub(min).as_millis()).unwrap_or(u64::MAX);
    // Each `RandomState` has other keys, so the result changes.
    let random = RandomState::new().build_hasher().finish();
    min + Duration::from_millis(random % span.saturating_add(1))
}

/// Time without a line of an answer after which the answers count as complete.
/// Some answers have more lines, for example `TR?`, without an end line. Such
/// a line counts only this long after the last answer, so that the events of
/// other clients, for example a volume ramp, cannot keep a wait going.
const ANSWER_SETTLE: Duration = Duration::from_millis(300);

/// Time that a query stays open after it was passed. A line that the
/// receiver sent by itself can look like the answer to a query that the
/// receiver has not handled yet. A slow receiver then still answers the
/// older queries: such an answer within this time cancels the pass. A line
/// of a list does not cancel it. A shorter [`TelnetConfig::answer_quiet`] is
/// used in its place. The docs of [`TelnetConfig::answer_quiet`] give this
/// value.
const PASS_SETTLE: Duration = Duration::from_secs(1);

impl Queue {
    fn new(background: VecDeque<Cow<'static, str>>, brand: Brand) -> Self {
        let now = Instant::now();
        Self {
            waiting_since: (!background.is_empty()).then_some(now),
            user: VecDeque::new(),
            background,
            last_write: None,
            last_user_write: None,
            held_until: None,
            last_busy: None,
            answers: AnswerTracker::new(brand),
            brand,
            last_answer: now,
            last_activity: now,
            waiters: Vec::new(),
            start_missed: Vec::new(),
            check_misses: [0; SIGNAL_CHECK.len()],
            own: Vec::new(),
            miss_counter: None,
        }
    }

    /// Adds queries that the connection asks by itself, see [`Queue::own`].
    fn add_own(&mut self, queries: impl IntoIterator<Item = &'static str>) {
        for query in queries {
            // A query that the caller still waits for stays the caller's.
            let own = self.own.contains(&query) || !self.is_waiting(query);
            self.add([query]);
            if own {
                self.own.push(query);
            }
        }
    }

    /// Notes that `query` was written at `now`. It waits for its answer. It
    /// also updates the order proofs of the waits, see [`OrderProof`].
    fn written(&mut self, query: Cow<'static, str>, now: Instant) {
        let answers = &self.answers;
        for asked in self
            .waiters
            .iter_mut()
            .filter_map(|waiter| waiter.asked.as_mut())
        {
            let Some(proof) = asked.order_proof.as_mut() else {
                continue;
            };
            if asked.queries.last() == Some(&query) {
                // An answer to an older write of the same text could prove the
                // order too early.
                let armed =
                    proof.unwritten.is_empty() && !answers.open().any(|open| *open == query);
                let mut outcome = proof.outcome();
                if !outcome.proven {
                    outcome.late.clear();
                    drop(outcome);
                    proof.last_written = armed;
                }
            } else if asked.queries.contains(&query) {
                if proof.last_written {
                    let mut outcome = proof.outcome();
                    if !outcome.late.contains(&query) {
                        outcome.late.push(query.clone());
                    }
                } else {
                    proof.unwritten.retain(|open| *open != query);
                }
            }
        }
        self.answers.written(query, now.into_std());
    }

    /// True if `query` waits for its write or for its answer.
    fn is_waiting(&self, query: &str) -> bool {
        is_waiting(&self.background, &self.answers, query)
    }

    /// Removes the queries that do not wait any more from the waits for
    /// asked queries.
    fn update_asked(&mut self) {
        let (background, answers) = (&self.background, &self.answers);
        for asked in self
            .waiters
            .iter_mut()
            .filter_map(|waiter| waiter.asked.as_mut())
        {
            asked
                .remaining
                .retain(|query| is_waiting(background, answers, query));
        }
    }

    /// A query waits for a write.
    fn has_query_work(&self) -> bool {
        !self.background.is_empty()
    }

    /// Runs `change`, and notes the time if it made work wait while none did.
    fn queue_work(&mut self, change: impl FnOnce(&mut Self)) {
        let was_idle = !self.has_query_work();
        change(self);
        if was_idle && self.has_query_work() {
            self.waiting_since = Some(Instant::now());
        }
    }

    /// When the next line may be written. `None` if there is nothing to write.
    ///
    /// A line from the caller waits for the command interval after the last
    /// write. A query waits for the query interval, and for the pause after
    /// the last line from the caller. It also waits until no line of an answer
    /// came for [`TelnetConfig::query_quiet`], see [`Queue::last_busy`], but
    /// not longer than [`MAX_QUERY_WAIT`] after the last write or, if that
    /// is later, after the query started to wait. No line is written before
    /// the hold after a power-on command ends.
    fn write_time(&self, config: &TelnetConfig, background_pause: Duration) -> Option<Instant> {
        let time = self.unheld_write_time(config, background_pause)?;
        Some(self.held_until.map_or(time, |held| time.max(held)))
    }

    /// [`Queue::write_time`] without the hold after a power-on command.
    fn unheld_write_time(
        &self,
        config: &TelnetConfig,
        background_pause: Duration,
    ) -> Option<Instant> {
        let after_last = |interval: Duration| {
            self.last_write
                .map_or_else(Instant::now, |written| time::after(written, interval))
        };
        if !self.user.is_empty() {
            Some(after_last(config.command_interval))
        } else if self.has_query_work() {
            let mut spaced = after_last(config.query_interval);
            if let Some(busy) = self.last_busy {
                let limit = self
                    .last_write
                    .max(self.waiting_since)
                    .map_or_else(Instant::now, |since| time::after(since, MAX_QUERY_WAIT));
                spaced = spaced.max(time::after(busy, config.query_quiet).min(limit));
            }
            let after_command = self
                .last_user_write
                .map(|written| time::after(written, background_pause));
            Some(after_command.map_or(spaced, |time| time.max(spaced)))
        } else {
            None
        }
    }

    /// Notes what a line from the receiver means for the written queries. The
    /// line of a late answer counts as an answer for the timing. Unless it also
    /// answers an open query, it is given as [`AnswerLine::Other`]: a missed
    /// query can stay in the lists for a long time, so the line may be one
    /// the receiver sent by itself, and it may be a hint.
    fn answer_line(&mut self, line: &str, now: Instant) -> AnswerLine {
        // First, so that `line` sees the late query as answered and does not
        // take its line as the answer of a shorter open query.
        let late = self.forget_late_answers(line);
        let mut kind = self.answers.line(line, now.into_std());
        if late {
            self.last_answer = now;
            self.last_activity = now;
            self.last_busy = Some(now);
            if kind == AnswerLine::Related {
                kind = AnswerLine::Other;
            }
        }
        match kind {
            AnswerLine::Answer => {
                self.last_answer = now;
                self.last_activity = now;
                self.last_busy = Some(now);
            }
            AnswerLine::Related if now < time::after(self.last_answer, ANSWER_SETTLE) => {
                self.last_activity = now;
                self.last_busy = Some(now);
            }
            _ => {}
        }
        // As for `last_activity`: a later line counts only close to an answer,
        // so the lines of another client do not keep a wait going.
        let answered = kind == AnswerLine::Answer || late;
        let brand = self.brand;
        for asked in self
            .waiters
            .iter_mut()
            .filter_map(|waiter| waiter.asked.as_mut())
        {
            let counts = answered || now < time::after(asked.last_answer, ANSWER_SETTLE);
            let query = if counts {
                answered_query(line, &asked.queries, Some(brand))
            } else {
                None
            };
            if query.is_some() {
                if answered {
                    asked.last_answer = now;
                }
                asked.last_line = now;
            }
            // A late answer to a missed write can come before the receiver
            // handled the other queries.
            if let Some(proof) = asked.order_proof.as_ref()
                && answered
                && !late
                && proof.last_written
                && query.is_some_and(|query| asked.queries.last().is_some_and(|last| last == query))
            {
                proof.outcome().proven = true;
            }
        }
        if answered {
            self.update_asked();
        }
        // The receiver knows the query.
        if kind != AnswerLine::Related
            && let Some(index) = signal_check_index(line)
        {
            self.check_misses[index] = 0;
        }
        // A line can have personal data, for example a title. The oldest
        // open query is a text that this connection wrote.
        let text = if cfg!(feature = "sensitive-logs") {
            line
        } else {
            ""
        };
        tracing::trace!(
            line = text,
            ?kind,
            late,
            passed = self.answers.passed(),
            open = self.answers.open().count(),
            oldest = self.answers.open().next().map(AsRef::as_ref),
            "telnet answer state"
        );
        kind
    }

    /// A late answer fills the value, so its query does not count as not
    /// answered. When several missed queries match, in any list, only those
    /// with the longest answer prefix are answered: `MSXYZ 1` answers
    /// `MSXYZ ?`, not `MS?`. True if `line` was a late answer.
    fn forget_late_answers(&mut self, line: &str) -> bool {
        let answers = &self.answers;
        let Some(len) = self
            .start_missed
            .iter()
            .chain(self.waiters.iter().flat_map(|waiter| {
                let quiet = waiter.asked.as_ref().map(|asked| &asked.quiet_missed);
                waiter.missed.iter().chain(quiet.into_iter().flatten())
            }))
            .filter(|query| answers.answers(query, line))
            .map(|query| answer_prefix(query).len())
            .max()
        else {
            return false;
        };
        forget_late_answer(&mut self.answers, &mut self.start_missed, line, len);
        for waiter in &mut self.waiters {
            forget_late_answer(&mut self.answers, &mut waiter.missed, line, len);
            if let Some(asked) = waiter.asked.as_mut() {
                forget_late_answer(&mut self.answers, &mut asked.quiet_missed, line, len);
            }
        }
        true
    }

    /// When the oldest open query counts as not answered, from
    /// [`AnswerTracker::oldest`]: `quiet` after its write if it is passed,
    /// but not before [`PASS_SETTLE`] (at most `quiet`) after it was passed,
    /// else `quiet` after its write and after the last answer.
    fn miss_time(&self, oldest: Oldest, quiet: Duration) -> Instant {
        let written = Instant::from_std(oldest.written);
        oldest.passed.map_or_else(
            || time::after(written.max(self.last_answer), quiet),
            |passed| {
                let settled = time::after(Instant::from_std(passed), PASS_SETTLE.min(quiet));
                time::after(written, quiet).max(settled)
            },
        )
    }

    /// When [`Queue::check_answers`] has work. `None` if there is none. A
    /// caller that waits for all queries has no work while a query waits for
    /// a write: the write opens it. A caller that waits for asked queries has
    /// work [`ANSWER_SETTLE`] after the last line of its queries, once none of
    /// them waits. Each deadline is work too.
    fn answer_time(&self, quiet: Duration) -> Option<Instant> {
        let waits =
            self.waiters.iter().any(|waiter| waiter.asked.is_none()) && !self.has_query_work();
        let settle = (waits || self.answers.has_answered())
            .then(|| time::after(self.last_activity, ANSWER_SETTLE));
        let check = self
            .answers
            .oldest()
            .map_or(settle, |oldest| Some(self.miss_time(oldest, quiet)));
        let deadline = self.waiters.iter().map(|waiter| waiter.deadline).min();
        let asked = self
            .waiters
            .iter()
            .filter_map(|waiter| waiter.asked.as_ref())
            .filter(|asked| asked.remaining.is_empty())
            .map(|asked| time::after(asked.last_line, ANSWER_SETTLE))
            .min();
        check.into_iter().chain(deadline).chain(asked).min()
    }

    /// Counts open queries as not answered, see [`Queue::miss_time`]. Tells the
    /// callers that wait when no query waits and the answers are complete,
    /// or when their deadline came. A caller that waits for asked queries
    /// looks only at these queries.
    ///
    /// `follow_up` is asked as an own query after each miss of its query.
    fn check_answers(&mut self, now: Instant, quiet: Duration, follow_up: Option<MissFollowUp>) {
        self.end_late_waiters(now);
        self.record_misses(now, quiet, follow_up);
        self.end_asked_waiters(now);
        if !self.answers.is_idle() || now < time::after(self.last_activity, ANSWER_SETTLE) {
            return;
        }
        self.answers.forget_answered();
        if self.has_query_work() {
            return;
        }
        for waiter in self.waiters.extract_if(.., |waiter| waiter.asked.is_none()) {
            waiter.end_done();
        }
    }

    /// Takes the queries that count as not answered at `now`, if the oldest
    /// open query does. Counts the misses of the signal checks, and gives the
    /// missed queries that a caller asked to the callers that wait and to the
    /// wait of the start. A miss of [`is_quiet_miss`] is not logged, and only
    /// the wait of a probe gets it. Another wait for asked queries keeps it
    /// in [`Asked::quiet_missed`]. `follow_up` is asked as an own query after
    /// each miss of its query.
    fn record_misses(&mut self, now: Instant, quiet: Duration, follow_up: Option<MissFollowUp>) {
        let Some(oldest) = self.answers.oldest() else {
            return;
        };
        if now < self.miss_time(oldest, quiet) {
            return;
        }
        let Some(until) = now.checked_sub(quiet) else {
            return;
        };
        self.waiters.retain(|waiter| !waiter.done.is_closed());
        let until = until.into_std();
        // The passed queries come first.
        let passed = self.answers.passed();
        let mut missed: Vec<_> = if now >= time::after(self.last_answer, quiet) {
            self.answers.take_written_until(until).collect()
        } else {
            // `quiet` could be taken from `now`, so the shorter time can too.
            let settled = now - PASS_SETTLE.min(quiet);
            self.answers
                .take_passed_until(until, settled.into_std())
                .collect()
        };
        if let Some(counter) = &self.miss_counter {
            // Copies of one query count once.
            let counted: QuerySet = missed[..passed.min(missed.len())]
                .iter()
                .filter_map(|query| query_for_text(query))
                .filter(|query| query.is_optional_signal())
                .collect();
            if !counted.is_empty()
                && counter
                    .channels
                    .read(|state| state.zone(Zone::Main).power == Some(Power::On))
            {
                counted
                    .iter()
                    .for_each(|query| counter.absent.missed(query));
            }
        }
        // The quiet misses last, so the others are one slice.
        missed.sort_by_key(|query| is_quiet_miss(query));
        let shown = missed.partition_point(|query| !is_quiet_miss(query));
        if shown > 0 {
            tracing::debug!(queries = ?missed[..shown], "telnet queries not answered");
        }
        if let Some(follow_up) = follow_up
            && missed.iter().any(|query| query == follow_up.missed)
            && !missed.iter().any(|query| query == follow_up.ask)
            && !self.is_waiting(follow_up.ask)
        {
            self.add_own([follow_up.ask]);
        }
        for query in &missed {
            if let Some(index) = SIGNAL_CHECK.iter().position(|(text, _)| text == query) {
                let count = &mut self.check_misses[index];
                *count = count.saturating_add(1).min(SIGNAL_CHECK_MISSES);
            }
        }
        // The caller did not ask these. A query can be written twice, so
        // it leaves `own` only when no copy waits for its write or its
        // answer any more.
        missed.retain(|query| !self.own.iter().any(|own| own == query));
        let (background, answers) = (&self.background, &self.answers);
        self.own.retain(|own| is_waiting(background, answers, own));
        let shown = missed.partition_point(|query| !is_quiet_miss(query));
        for waiter in &mut self.waiters {
            waiter.add_missed(&missed, shown);
        }
        if !self.waiters.iter().any(|waiter| waiter.start) {
            missed.truncate(shown);
            for query in missed {
                if !self.start_missed.contains(&query) {
                    self.start_missed.push(query);
                }
            }
        }
        self.update_asked();
    }

    /// Tells the callers that wait for asked queries when each of them is
    /// answered or counts as not answered, and no line of them came for
    /// [`ANSWER_SETTLE`].
    fn end_asked_waiters(&mut self, now: Instant) {
        let done = |waiter: &mut Waiter| {
            waiter.asked.as_ref().is_some_and(|asked| {
                asked.remaining.is_empty() && now >= time::after(asked.last_line, ANSWER_SETTLE)
            })
        };
        for waiter in self.waiters.extract_if(.., done) {
            waiter.end_done();
        }
    }

    /// Adds a line from the caller, or refuses it if too many wait.
    fn push_user(&mut self, outgoing: Outgoing) {
        if self.user.len() < MAX_QUEUED {
            self.user.push_back(outgoing);
        } else if let Some(done) = outgoing.done {
            let _ = done.send(Err(Error::QueueFull));
        }
    }

    /// Adds a caller that waits. The wait of the start begins with the
    /// queries that were not answered before it.
    fn add_waiter(
        &mut self,
        done: oneshot::Sender<Result<SyncResult, Error>>,
        deadline: Instant,
        start: bool,
    ) {
        let missed = if start {
            std::mem::take(&mut self.start_missed)
        } else {
            Vec::new()
        };
        self.waiters.push(Waiter {
            done,
            missed,
            deadline,
            start,
            asked: None,
        });
    }

    /// Adds queries that a caller asks for, see [`Queue::ask`], and a caller
    /// that waits for these queries only, see [`Queue::wait_for_asked`].
    fn ask_and_wait(
        &mut self,
        filter: &mut DuplicateFilter,
        texts: AskTexts,
        mode: SoundModeUse,
        reply: AskReply,
        deadline: Instant,
    ) {
        self.ask(filter, texts.queries.iter().cloned());
        self.wait_for_asked(texts, mode, reply, deadline);
    }

    /// Adds a caller that waits for these queries only, and tells it which
    /// queries these are. A query without text is not waited for. A query
    /// that the caller did not name is not waited for if the receiver does
    /// not answer it in the sound mode, see [`SoundModeUse::answers`].
    fn wait_for_asked(
        &mut self,
        texts: AskTexts,
        mode: SoundModeUse,
        reply: AskReply,
        deadline: Instant,
    ) {
        let now = Instant::now();
        let AskTexts {
            queries,
            named,
            order_proof,
        } = texts;
        let mut remaining: Vec<Cow<'static, str>> = Vec::with_capacity(queries.len());
        debug_assert_eq!(queries.len(), named.len());
        for (query, &named) in queries.iter().zip(&named) {
            let answered = named || query_for_text(query).is_none_or(|known| mode.answers(known));
            if answered && !answer_prefix(query).is_empty() && !remaining.contains(query) {
                remaining.push(query.clone());
            }
        }
        let _ = reply.waited.send(remaining.clone());
        let order_proof = order_proof.and_then(|outcome| {
            let (last, others) = queries.split_last()?;
            let unwritten = others
                .iter()
                .filter(|query| *query != last)
                .cloned()
                .collect();
            Some(OrderProof {
                outcome,
                unwritten,
                last_written: false,
            })
        });
        self.waiters.push(Waiter {
            done: reply.done,
            missed: Vec::new(),
            deadline,
            start: false,
            asked: Some(Asked {
                queries,
                remaining,
                last_answer: now,
                last_line: now,
                order_proof,
                quiet_missed: Vec::new(),
                quiet_reply: reply.quiet_missed,
            }),
        });
    }

    /// Does what a caller asks for. `queries` gives the queries of a refresh
    /// and of a group.
    fn handle(&mut self, filter: &mut DuplicateFilter, queries: Queries, request: Request) {
        match request {
            Request::Send(outgoing) => self.push_user(outgoing),
            Request::Refresh => self.refresh_all(filter, queries.all()),
            Request::RefreshGroup(group) => self.ask(filter, queries.group(group)),
            Request::Queries(asked) => self.ask(filter, asked),
            Request::Synced {
                done,
                deadline,
                start,
            } => self.add_waiter(done, deadline, start),
            Request::AskWait {
                texts,
                mode,
                reply,
                deadline,
            } => self.ask_and_wait(filter, texts, mode, reply, deadline),
            Request::RefreshWait {
                extra,
                mode,
                reply,
                deadline,
            } => {
                let all = queries.all();
                let refresh = all.len();
                let mut asked = AskTexts::with_capacity(refresh + extra.queries.len());
                for query in &all {
                    asked.push(query.clone(), false);
                }
                asked.append(extra);
                self.refresh_all(filter, all);
                self.add(asked.queries[refresh..].iter().cloned());
                self.wait_for_asked(asked, mode, reply, deadline);
            }
        }
    }

    /// Asks the receiver for its state again: replaces the queries that wait
    /// for a write with `all`, see [`Queue::refresh`], and shows all answers,
    /// also those that repeat the last value.
    fn refresh_all(&mut self, filter: &mut DuplicateFilter, all: VecDeque<Cow<'static, str>>) {
        filter.clear();
        self.refresh(all);
        // The caller wants all answers.
        self.own.clear();
        // All are asked again.
        self.start_missed.clear();
    }

    /// Replaces the queries that wait for a write with `all`. Asked queries
    /// that a caller still waits for, and that `all` does not have, stay.
    fn refresh(&mut self, all: VecDeque<Cow<'static, str>>) {
        self.queue_work(|queue| {
            let waiters = &queue.waiters;
            let kept: Vec<_> = queue
                .background
                .drain(..)
                .filter(|query| {
                    waiters.iter().any(|waiter| {
                        waiter
                            .asked
                            .as_ref()
                            .is_some_and(|asked| asked.remaining.contains(query))
                    }) && !all.contains(query)
                })
                .collect();
            queue.background = all;
            queue.background.extend(kept);
        });
    }

    /// Gives the callers whose deadline came the queries that are open:
    /// counted as not answered, written without an answer, and not written.
    /// The connection's own queries are left out, see [`Queue::own`]. A
    /// caller that waits for asked queries gets only its own: the missed ones
    /// and the ones it still waits for. A query that it still waits for is
    /// not also a quiet miss.
    fn end_late_waiters(&mut self, now: Instant) {
        for mut waiter in self.waiters.extract_if(.., |waiter| waiter.deadline <= now) {
            let mut open = std::mem::take(&mut waiter.missed);
            if let Some(asked) = waiter.asked.as_mut() {
                let remaining = std::mem::take(&mut asked.remaining);
                asked
                    .quiet_missed
                    .retain(|query| !remaining.contains(query));
                for query in remaining {
                    if !open.contains(&query) {
                        open.push(query);
                    }
                }
            } else {
                for query in self.answers.open().chain(&self.background) {
                    if !open.contains(query) && !self.own.iter().any(|own| own == query) {
                        open.push(query.clone());
                    }
                }
            }
            waiter.end(SyncResult::TimedOut(open));
        }
    }

    /// Adds queries that a caller asks for, see [`Queue::add`]. Their answers
    /// are shown also when they repeat the last value, so the filter is
    /// cleared. An empty list changes nothing, also not the filter.
    fn ask<Q: Into<Cow<'static, str>>>(
        &mut self,
        filter: &mut DuplicateFilter,
        queries: impl IntoIterator<Item = Q>,
    ) {
        let mut queries = queries.into_iter().peekable();
        if queries.peek().is_some() {
            filter.clear();
            self.add(queries);
        }
    }

    /// Adds queries that wait for a write. A query that already waits is not
    /// added again, so repeated requests cannot make the queue grow without
    /// limit.
    fn add<Q: Into<Cow<'static, str>>>(&mut self, queries: impl IntoIterator<Item = Q>) {
        self.queue_work(|queue| {
            for query in queries {
                let query = query.into();
                // The caller wants its answer.
                queue.own.retain(|own| *own != query);
                if !queue.background.contains(&query) {
                    queue.background.push_back(query);
                }
            }
        });
    }

    /// Tells every caller that is waiting that the line is not sent.
    fn fail_all(&mut self) {
        for outgoing in self.user.drain(..) {
            outgoing.fail();
        }
        for waiter in self.waiters.drain(..) {
            let _ = waiter.done.send(Err(Error::NotConnected));
        }
    }
}

impl Worker {
    /// The queries for the current [`Info`], see [`Absent`].
    fn queries(&self) -> Queries {
        *self.queries.borrow()
    }

    async fn run(
        mut self,
        first: TcpStream,
        mut requests: mpsc::Receiver<Request>,
        mut shutdown: watch::Receiver<bool>,
        _guard: StatusGuard,
    ) {
        let mut stream = Some(first);
        // Connections in a row that ended with `End::Silent`. Data and other ends
        // reset it.
        let mut silent_ends = 0_u32;
        // The wait before the next try to connect again, see
        // `TelnetConfig::stable_after`.
        let mut next_wait = self.config.reconnect_min;
        // The wait before the try that opened the current connection. The first
        // connection had none.
        let mut used_wait = None;
        loop {
            let stream = if let Some(stream) = stream.take() {
                stream
            } else {
                let Some((stream, wait)) = self
                    .reconnect(next_wait, &mut shutdown, &mut requests)
                    .await
                else {
                    return;
                };
                used_wait = Some(wait);
                // Requests that came while there was no connection are late.
                drop_requests(&mut requests);
                stream
            };
            let opened = Instant::now();
            set_if_changed(&self.status, TelnetStatus::Connected);
            // Other tools read this text. Keep it as it is.
            tracing::debug!(host = %self.host, "telnet connected");
            let background = self.first.take().unwrap_or_else(|| self.queries().all());
            let end = self
                .session(
                    stream,
                    background,
                    &mut requests,
                    &mut shutdown,
                    &mut silent_ends,
                )
                .await;
            // Before the status, so a call that sees it counts.
            self.retry.clear();
            set_if_changed(&self.status, TelnetStatus::Disconnected);
            if matches!(end, End::Shutdown) {
                return;
            }
            next_wait = match used_wait {
                Some(wait) if opened.elapsed() < self.config.stable_after => {
                    self.config.doubled_wait(wait)
                }
                _ => self.config.reconnect_min,
            };
            // Other tools read this text. Keep it as it is.
            tracing::debug!(host = %self.host, reason = %end, "telnet connection lost");
            if matches!(end, End::Silent) {
                silent_ends = silent_ends.saturating_add(1);
                // Only at the second silent end in a row.
                if silent_ends == 2 {
                    tracing::warn!(
                        host = %self.host,
                        "the receiver does not answer on telnet; it may need a restart"
                    );
                }
            } else {
                silent_ends = 0;
            }
        }
    }

    /// Tries to connect until it works, and gives the connection with the
    /// wait before the try that opened it. The first wait is `wait`. `None`
    /// if the task is stopped.
    ///
    /// It waits before the first try: an older receiver allows one telnet
    /// connection and needs a moment to free it, and a receiver that closes
    /// each connection at once must not be asked in a tight loop.
    ///
    /// A request that comes in the meantime is refused at once, so that its
    /// caller does not wait for a connection that may not come.
    ///
    /// [`Telnet::connect`] ends a wait, but not sooner than `reconnect_min`
    /// after the loss or the last try, so that many calls cannot make a tight
    /// loop. A call during a try ends the wait after that try, see [`Retry`].
    async fn reconnect(
        &self,
        mut wait: Duration,
        shutdown: &mut watch::Receiver<bool>,
        requests: &mut mpsc::Receiver<Request>,
    ) -> Option<(TcpStream, Duration)> {
        loop {
            let earliest = time::from_now(self.config.reconnect_min);
            // Made before the check, so it gets each call after the check.
            let wake = self.retry.wake.notified();
            let waited = async {
                let asked = self.retry.is_asked()
                    || tokio::select! {
                        () = tokio::time::sleep(wait) => false,
                        () = wake => true,
                    };
                if asked {
                    tokio::time::sleep_until(earliest).await;
                }
            };
            until_stopped(shutdown, refusing_requests(requests, waited)).await?;
            // The try serves every call before it.
            self.retry.clear();
            let opened = until_stopped(
                shutdown,
                refusing_requests(requests, open(&self.host, &self.config)),
            )
            .await?;
            match opened {
                Ok(stream) => return Some((stream, wait)),
                Err(error) => tracing::debug!(host = %self.host, %error, "telnet reconnect failed"),
            }
            wait = self.config.doubled_wait(wait);
        }
    }

    /// Reads events and writes lines until the connection ends. Data from the
    /// receiver sets `silent_ends` to 0.
    async fn session(
        &self,
        mut stream: TcpStream,
        background: VecDeque<Cow<'static, str>>,
        requests: &mut mpsc::Receiver<Request>,
        shutdown: &mut watch::Receiver<bool>,
        silent_ends: &mut u32,
    ) -> End {
        let mut decoder = LineDecoder::new();
        let mut filter = DuplicateFilter::new();
        // A new connection has no last values to forget.
        self.forget.store(false, Ordering::Relaxed);
        // A list that the last connection did not finish is not continued.
        self.channels.modify(|state, _| state.connection_started());
        let mut queue = Queue::new(background, self.queries().brand());
        queue.miss_counter = Some(MissCounter {
            absent: Arc::clone(&self.absent),
            channels: self.channels.clone(),
        });
        let mut buffer = [0_u8; READ_BUFFER];
        let mut line = String::new();
        let keep_alive = format!("{DEVICE_POWER_QUERY}\r");
        // Only data from the receiver counts. Writes say nothing about it.
        let mut idle_since = Instant::now();
        let mut asked = false;
        let mut signal = self.signal_hint(idle_since);
        let (wait_min, wait_max) = (self.config.signal_wait_min, self.config.signal_wait_max);
        let end = loop {
            let write_time = queue.write_time(&self.config, self.background_pause);
            let answer_time = queue.answer_time(self.config.answer_quiet);
            tokio::select! {
                biased;
                _ = shutdown.changed() => break End::Shutdown,
                read = stream.read(&mut buffer) => match read {
                    Ok(0) => break End::Closed,
                    Ok(count) => {
                        if self.forget.swap(false, Ordering::Relaxed) {
                            filter.clear();
                        }
                        idle_since = Instant::now();
                        asked = false;
                        *silent_ends = 0;
                        let mut tuner = false;
                        let mut hd_radio = false;
                        let unknown_before = self.colorimetry_unknown();
                        decoder.decode(&buffer[..count], |text| {
                            // A source line of the main zone names the tuner.
                            // The line can repeat the source that is selected.
                            tuner |= text == "SITUNER";
                            hd_radio |= text == "SIHDRADIO";
                            // Before the filter: a repeated value still answers,
                            // and is still a hint.
                            let answer = queue.answer_line(text, idle_since);
                            signal.line(text, answer, idle_since, || random_wait(wait_min, wait_max));
                            self.absent.line(text);
                            let new = self.handle_line(text, &mut filter);
                            signal.check_line(text, answer, new, idle_since);
                        });
                        self.add_source_queries(&mut queue, tuner, hd_radio);
                        // A change made BT.2020 not known: ask once more. The
                        // answer can repeat the last value, so the filter must
                        // let it through. This asks only when it becomes not
                        // known: if a query from HTTP failed before, it stays
                        // off until the next change or `refresh_signal`.
                        if !unknown_before && self.colorimetry_unknown() {
                            filter.forget_colorimetry();
                            queue.add_own(self.queries().signal(SignalPart::Colorimetry));
                        }
                    }
                    Err(error) => break End::Failed(error),
                },
                request = requests.recv() => match request {
                    Some(request) => queue.handle(&mut filter, self.queries(), request),
                    None => break End::Shutdown,
                },
                () = tokio::time::sleep_until(time::after(idle_since, self.config.keep_alive)) => {
                    if asked {
                        break End::Silent;
                    }
                    asked = true;
                    // Wait the same time again for the answer.
                    idle_since = Instant::now();
                    tracing::trace!(host = %self.host, "telnet idle, sending a query");
                    queue.user.push_back(Outgoing::internal(keep_alive.clone()));
                }
                () = tokio::time::sleep_until(signal.due.unwrap_or_else(Instant::now)), if signal.due.is_some() => {
                    self.add_signal_queries(&mut queue, signal.take_due());
                }
                () = tokio::time::sleep_until(signal.check_at.unwrap_or_else(Instant::now)), if signal.check_at.is_some() => {
                    self.check_signal(&mut queue, &mut signal);
                }
                () = tokio::time::sleep_until(answer_time.unwrap_or_else(Instant::now)), if answer_time.is_some() => {
                    let follow_up = self.queries().subwoofer_follow_up();
                    queue.check_answers(Instant::now(), self.config.answer_quiet, follow_up);
                }
                () = until(write_time.unwrap_or_else(Instant::now)), if write_time.is_some() => {
                    if let Err(end) = self.write_next(&mut stream, &mut queue, &mut line, shutdown).await {
                        break end;
                    }
                }
            }
        };
        queue.fail_all();
        drop_requests(requests);
        if matches!(end, End::Shutdown) {
            set_if_changed(&self.status, TelnetStatus::Disconnected);
            tcp::close(stream).await;
        }
        end
    }

    /// Writes the next line: from the caller first, then a query. A stop of
    /// the task ends the write.
    async fn write_next(
        &self,
        stream: &mut TcpStream,
        queue: &mut Queue,
        line: &mut String,
        shutdown: &mut watch::Receiver<bool>,
    ) -> Result<(), End> {
        let (text, done, query, hold) = if let Some(outgoing) = queue.user.pop_front() {
            (outgoing.line, outgoing.done, None, outgoing.hold)
        } else if let Some(query) = queue.background.pop_front() {
            tracing::trace!(query = %query, "telnet query");
            line.clear();
            line.push_str(&query);
            line.push('\r');
            (std::mem::take(line), None, Some(query), false)
        } else {
            return Ok(());
        };
        let write = tcp::write_all(stream, text.as_bytes(), self.config.write_timeout);
        let Some(result) = until_stopped(shutdown, write).await else {
            if let Some(done) = done {
                let _ = done.send(Err(maybe_written(&self.host)));
            }
            return Err(End::Shutdown);
        };
        let now = Instant::now();
        queue.last_write = Some(now);
        if hold && result.is_ok() {
            queue.held_until = Some(time::after(now, self.config.power_on_hold));
        }
        if let Some(query) = query {
            queue.written(query, now);
            queue.last_activity = now;
            // Keep the buffer for the next query.
            *line = text;
        } else {
            queue.last_user_write = Some(now);
        }
        if let Some(done) = done {
            let _ = done.send(match &result {
                Ok(()) => Ok(()),
                Err(error) => Err(send_error(
                    &self.host,
                    std::io::Error::new(error.kind(), error.to_string()),
                )),
            });
        }
        result.map_err(End::Failed)
    }

    /// Asks for the tuner or HD Radio values after a source line of the main
    /// zone named it, also if the line repeats the source.
    fn add_source_queries(&self, queue: &mut Queue, tuner: bool, hd_radio: bool) {
        if tuner {
            queue.add_own(TUNER_QUERIES);
            if self.queries().dab {
                queue.add_own(DAB_QUERIES);
            }
        }
        if hd_radio {
            queue.add_own(HD_RADIO_QUERIES);
        }
    }

    /// Adds the signal queries of a hint. Video answers that change the
    /// signal make BT.2020 not known, and that asks for it.
    fn add_signal_queries(&self, queue: &mut Queue, read: SignalRead) {
        let queries = self.queries();
        let parts = [
            (read.video, SignalPart::Video),
            (read.channels, SignalPart::Channels),
        ];
        for (_, part) in parts.into_iter().filter(|(asked, _)| *asked) {
            queue.add_own(queries.signal(part));
        }
    }

    /// The hint and check state of a new connection.
    fn signal_hint(&self, now: Instant) -> SignalHint {
        let check = self
            .config
            .signal_check
            .filter(|_| self.queries().signal_check);
        SignalHint::new(now, check, random_wait(Duration::ZERO, SIGNAL_CHECK_JITTER))
    }

    /// Sends the queries of [`SIGNAL_CHECK`] that are due, while the main zone
    /// is on.
    fn check_signal(&self, queue: &mut Queue, signal: &mut SignalHint) {
        let previous = signal.checking;
        let ask = signal.take_check(
            Instant::now(),
            random_wait(Duration::ZERO, SIGNAL_CHECK_JITTER),
        );
        let on = self
            .channels
            .read(|state| state.zone(Zone::Main).power == Some(Power::On));
        if !on {
            return;
        }
        let queries = self.queries();
        let misses = queue.check_misses;
        // A video read that is due, or waits for its write or its answers,
        // gives the values.
        let video_busy = (signal.due.is_some() && signal.read.video)
            || SIGNAL_CHECK[..SIGNAL_CHECK_VIDEO]
                .iter()
                .any(|(query, _)| queue.is_waiting(query));
        let due = |index: usize| {
            let query = SIGNAL_CHECK[index].0;
            ask[index]
                && !(video_busy && index < SIGNAL_CHECK_VIDEO)
                && misses[index] < SIGNAL_CHECK_MISSES
                && queries.wanted(query)
        };
        signal.checking = if video_busy {
            // The answers of an earlier check can still come.
            previous
        } else {
            (0..SIGNAL_CHECK_VIDEO)
                .rev()
                .find(|&index| due(index))
                .map(|index| SIGNAL_CHECK[index].1)
        };
        queue.add_own(
            (0..SIGNAL_CHECK.len())
                .filter(|&index| due(index))
                .map(|index| SIGNAL_CHECK[index].0),
        );
    }

    fn colorimetry_unknown(&self) -> bool {
        self.channels
            .read(|state| state.device().signal.needs_colorimetry_query())
    }

    /// Applies a line. Returns false if the duplicate filter dropped it.
    fn handle_line(&self, line: &str, filter: &mut DuplicateFilter) -> bool {
        let Some(message) = Message::parse(line) else {
            return true;
        };
        if !filter.accept(message.parameter) {
            tracing::trace!(
                event = message.event.code(),
                "telnet duplicate event ignored"
            );
            return false;
        }
        // A line can have personal data, for example a title.
        #[cfg(feature = "sensitive-logs")]
        tracing::trace!(line, "telnet line");
        #[cfg(not(feature = "sensitive-logs"))]
        tracing::trace!(event = message.event.code(), "telnet event");

        self.channels.modify(|state, notify| {
            let change = state.apply_message(&message);
            if change
                .as_ref()
                .is_some_and(|change| change.setting == Setting::QuickSelectNames)
            {
                // Before the change is told: a subscriber reads the new count.
                self.absent
                    .raise_quick_selects(state.device().quick_select_names.len());
            }
            notify(change);
        });
        if self.events.receiver_count() > 0 {
            // There is an error if the last subscriber left. That is fine.
            let _ = self.events.send(TelnetEvent {
                zone: message.zone,
                event: message.event,
                parameter: message.parameter.into(),
            });
        }
        true
    }
}

/// Waits until `time`. Returns at once if the time has come: a tokio timer
/// waits until the next millisecond, also for a time that has come.
///
/// Use it only where the work after it awaits. Else a loop can run without
/// a pause while the time stays due.
async fn until(time: Instant) {
    if time > Instant::now() {
        tokio::time::sleep_until(time).await;
    }
}

/// Opens a connection to the receiver.
async fn open(host: &str, config: &TelnetConfig) -> Result<TcpStream, Error> {
    tcp::connect(host, config.port, config.connect_timeout)
        .await
        .map_err(|error| {
            let request = format!("telnet connect {}:{}", UrlHost(host), config.port);
            match error {
                ConnectError::Timeout => Error::Timeout {
                    request,
                    limit: config.connect_timeout,
                    sent: false,
                },
                ConnectError::Io(source) => Error::Network {
                    request,
                    source: Box::new(source),
                    sent: false,
                },
            }
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::avr::test_info;
    use denon_marantz_proto::telnet::{QuerySet, query_for_text};
    use denon_marantz_proto::{DeviceFeature, DeviceFeatures, State, Zone};

    #[test]
    fn default_settings_are_valid() {
        assert!(TelnetConfig::default().check().is_ok());
    }

    #[test]
    fn a_retry_call_stays_until_it_is_cleared() {
        let retry = Retry::default();
        assert!(!retry.is_asked());
        retry.ask();
        retry.ask();
        assert!(retry.is_asked());
        assert!(retry.is_asked());
        retry.clear();
        assert!(!retry.is_asked());
    }

    #[tokio::test]
    async fn a_retry_call_wakes_a_wait() {
        let retry = Retry::default();
        let wake = retry.wake.notified();
        retry.ask();
        tokio::time::timeout(Duration::from_secs(1), wake)
            .await
            .unwrap();
        assert!(retry.is_asked());
    }

    #[test]
    fn every_connection_counts_as_stable_by_default() {
        assert_eq!(TelnetConfig::default().stable_after, Duration::ZERO);
    }

    #[test]
    fn the_wait_doubles_up_to_its_limit() {
        let config = TelnetConfig::default();
        assert_eq!(
            config.doubled_wait(Duration::from_millis(500)),
            Duration::from_secs(1)
        );
        assert_eq!(
            config.doubled_wait(Duration::from_secs(20)),
            config.reconnect_max
        );
        assert_eq!(config.doubled_wait(Duration::MAX), config.reconnect_max);
    }

    #[test]
    fn settings_are_checked() {
        let default = TelnetConfig::default();
        let zero = ConfigRule::TelnetZeroTime;
        let signal_check = ConfigRule::TelnetSignalCheckNotAboveAnswerQuiet;
        let bad = [
            (
                TelnetConfig {
                    connect_timeout: Duration::ZERO,
                    ..default
                },
                zero,
            ),
            (
                TelnetConfig {
                    write_timeout: Duration::ZERO,
                    ..default
                },
                zero,
            ),
            (
                TelnetConfig {
                    keep_alive: Duration::ZERO,
                    power_on_hold: Duration::ZERO,
                    ..default
                },
                zero,
            ),
            (
                TelnetConfig {
                    power_on_hold: default.keep_alive + Duration::from_millis(1),
                    ..default
                },
                ConfigRule::TelnetPowerOnHoldAboveKeepAlive,
            ),
            (
                TelnetConfig {
                    reconnect_min: Duration::ZERO,
                    ..default
                },
                zero,
            ),
            (
                TelnetConfig {
                    reconnect_min: Duration::from_secs(60),
                    ..default
                },
                ConfigRule::TelnetReconnectMinAboveMax,
            ),
            (
                TelnetConfig {
                    answer_quiet: Duration::ZERO,
                    ..default
                },
                zero,
            ),
            (
                TelnetConfig {
                    signal_wait_min: Duration::from_secs(3),
                    ..default
                },
                ConfigRule::TelnetSignalWaitMinAboveMax,
            ),
            (
                TelnetConfig {
                    signal_check: Some(Duration::ZERO),
                    ..default
                },
                signal_check,
            ),
            (
                TelnetConfig {
                    signal_check: Some(default.answer_quiet),
                    ..default
                },
                signal_check,
            ),
        ];
        for (config, rule) in bad {
            assert!(
                matches!(config.check(), Err(Error::InvalidConfig(found)) if found == rule),
                "{config:?}"
            );
        }
        // No spacing and no hold are allowed, for tests and fast receivers.
        let none = TelnetConfig {
            command_interval: Duration::ZERO,
            power_on_hold: Duration::ZERO,
            ..default
        };
        assert!(none.check().is_ok());
    }

    #[test]
    fn a_hint_asks_for_the_video_signal_after_its_first_line() {
        let start = Instant::now();
        let ms = Duration::from_millis;
        let mut hint = SignalHint::default();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, start, || ms(500));
        assert_eq!(hint.due, Some(start + ms(500)));
        // Other lines and later hints of the burst do not move it.
        hint.line("PSLFE 00", AnswerLine::Other, start + ms(100), || ms(9));
        hint.line("SSINFAISSIG 25", AnswerLine::Other, start + ms(200), || {
            ms(9)
        });
        assert_eq!(hint.due, Some(start + ms(500)));
    }

    #[test]
    fn an_answer_to_a_query_of_this_connection_is_not_a_hint() {
        for answer in [AnswerLine::Answer, AnswerLine::Related] {
            let mut hint = SignalHint::default();
            hint.line("MSSTEREO", answer, Instant::now(), || {
                Duration::from_secs(1)
            });
            assert_eq!(hint.due, None, "{answer:?}");
        }
    }

    #[test]
    fn only_a_known_input_resolution_cancels_the_hint() {
        let start = Instant::now();
        let wait = || Duration::from_secs(1);
        let cancels = [
            ("SSINFSIGRES I4K24", true),
            ("SYSDVIN 4K24", true),
            // Sent by itself when the input signal is lost.
            ("SSINFSIGRES I--- ", false),
            ("SYSDVIN --- ", false),
            ("SSINFSIGRES I", false),
            ("SSINFSIGRES O4K24", false),
            ("SSINFSIGHDR I---", false),
        ];
        for (line, cancel) in cancels {
            let mut hint = SignalHint::default();
            hint.line("MSSTEREO", AnswerLine::Other, start, wait);
            hint.line(line, AnswerLine::Other, start, wait);
            assert_eq!(!hint.read.video, cancel, "{line}");
            // The channels are still asked at the same time.
            assert_eq!(hint.due, Some(start + wait()), "{line}");
            assert!(hint.read.channels, "{line}");
        }
    }

    #[test]
    fn a_hint_asks_for_the_video_signal_and_the_channels() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::default();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        assert_eq!(
            hint.take_due(),
            SignalRead {
                video: true,
                channels: true
            }
        );
        // A known input resolution leaves only the channels.
        hint.line("SSINFAISSIG 25", AnswerLine::Other, now, wait);
        hint.line("SSINFSIGRES I4K24", AnswerLine::Other, now, wait);
        assert_eq!(
            hint.take_due(),
            SignalRead {
                video: false,
                channels: true
            }
        );
        // A read without video does not ask again.
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, now, wait);
        assert_eq!(hint.due, None);
    }

    #[test]
    fn the_second_read_asks_only_for_the_video_signal() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::default();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        hint.take_due();
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, now, wait);
        assert_eq!(
            hint.take_due(),
            SignalRead {
                video: true,
                channels: false
            }
        );
    }

    #[test]
    fn a_line_that_this_connection_did_not_ask_for_skips_its_check() {
        let now = Instant::now();
        let every = Duration::from_secs(5);
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::new(now, Some(every), Duration::ZERO);
        assert_eq!(hint.check_at, Some(now + every));
        // Sent by itself, or the answer to another client.
        hint.line("SYSDA PCM", AnswerLine::Other, now, wait);
        // Answers to this connection count as not seen.
        hint.line("OPINFINS 2211", AnswerLine::Answer, now, wait);
        hint.line("SSINFSIGRES O4K24", AnswerLine::Related, now, wait);
        let jitter = Duration::from_millis(100);
        let at = now + every;
        assert_eq!(
            hint.take_check(at, jitter),
            [true, true, true, false, true, true, true]
        );
        assert_eq!(hint.check_at, Some(at + every + jitter));
        // Only since the last check.
        assert_eq!(hint.take_check(at, jitter), [true; SIGNAL_CHECK.len()]);
        // Off.
        assert_eq!(SignalHint::new(now, None, Duration::ZERO).check_at, None);
        // The first check has its random wait too.
        let jitter = Duration::from_millis(300);
        assert_eq!(
            SignalHint::new(now, Some(every), jitter).check_at,
            Some(now + every + jitter)
        );
    }

    #[test]
    fn huge_signal_times_give_far_times() {
        let now = Instant::now();
        let hour = Duration::from_secs(3600);
        let mut hint = SignalHint::new(now, Some(Duration::MAX), Duration::from_millis(300));
        assert!(hint.check_at.unwrap() > now + hour);
        hint.take_check(now, Duration::from_millis(300));
        assert!(hint.check_at.unwrap() > now + hour);
        hint.line("SSINFAISSIG 25", AnswerLine::Other, now, || Duration::MAX);
        assert!(hint.due.unwrap() > now + hour);
    }

    #[test]
    fn the_signal_check_queries_are_signal_queries() {
        for brand in [Brand::Denon, Brand::Marantz] {
            for (query, prefix) in SIGNAL_CHECK {
                assert!(
                    group_queries(brand, QueryGroup::Signal).any(|text| text == query),
                    "{query}"
                );
                // The answer starts with the command of the query.
                assert_eq!(query.split(' ').next(), prefix.split(' ').next(), "{query}");
            }
        }
        let video = signal_queries(Brand::Denon, SignalPart::Video).collect::<Vec<_>>();
        for (index, (query, _)) in SIGNAL_CHECK.iter().enumerate() {
            assert_eq!(index < SIGNAL_CHECK_VIDEO, video.contains(query), "{query}");
        }
    }

    #[test]
    fn only_a_changed_check_answer_asks_for_the_video_signal() {
        let now = Instant::now();
        let mut hint = SignalHint::new(now, Some(Duration::from_secs(30)), Duration::ZERO);
        // No check was sent.
        hint.check_line("SSINFSIGRES I4K24", AnswerLine::Answer, true, now);
        assert_eq!(hint.due, None);
        // Same values: nothing, and the HDR answer ends the check.
        hint.checking = Some("SSINFSIGHDR I");
        hint.check_line("SSINFSIGRES I4K24", AnswerLine::Answer, false, now);
        assert!(hint.checking.is_some());
        hint.check_line("SSINFSIGHDR I---", AnswerLine::Answer, false, now);
        assert_eq!(hint.checking, None);
        assert_eq!(hint.due, None);
        // An answer to another client is not the check.
        hint.checking = Some("SSINFSIGHDR I");
        hint.check_line("SSINFSIGHDR IDolby Vision", AnswerLine::Other, true, now);
        assert_eq!(hint.due, None);
        // A changed resolution asks now, before the HDR answer.
        let mut res = SignalHint::new(now, Some(Duration::from_secs(30)), Duration::ZERO);
        res.checking = Some("SSINFSIGHDR I");
        res.check_line("SSINFSIGRES I4K50", AnswerLine::Answer, true, now);
        assert_eq!(res.checking, None);
        assert_eq!(res.due, Some(now));
        // A changed value asks now.
        hint.check_line("SSINFSIGHDR IDolby Vision", AnswerLine::Answer, true, now);
        assert_eq!(hint.checking, None);
        assert_eq!(hint.due, Some(now));
        assert_eq!(
            hint.take_due(),
            SignalRead {
                video: true,
                channels: false
            }
        );
    }

    #[test]
    fn a_check_without_hdr_ends_with_the_resolution() {
        let now = Instant::now();
        let mut hint = SignalHint {
            checking: Some("SSINFSIGRES I"),
            ..SignalHint::default()
        };
        hint.check_line("SSINFSIGRES I4K24", AnswerLine::Answer, false, now);
        assert_eq!(hint.checking, None);
        // A later answer that passes the filter asks nothing.
        hint.check_line("SSINFSIGRES I4K24", AnswerLine::Answer, true, now);
        assert_eq!(hint.due, None);
    }

    #[test]
    fn a_check_answer_does_not_cancel_the_video_read_of_a_hint() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::default();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        hint.checking = Some("SSINFSIGHDR I");
        hint.line("SSINFSIGRES I4K24", AnswerLine::Answer, now, wait);
        assert!(hint.read.video);
        // Without a check, an own answer with the values still cancels it.
        hint.checking = None;
        hint.line("SSINFSIGRES I4K24", AnswerLine::Answer, now, wait);
        assert!(!hint.read.video);
    }

    #[test]
    fn a_channel_read_keeps_the_check_going() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::default();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        // Another client asked for the resolution.
        hint.line("SSINFSIGRES I4K24", AnswerLine::Other, now, wait);
        hint.checking = Some("SSINFSIGHDR I");
        assert_eq!(
            hint.take_due(),
            SignalRead {
                video: false,
                channels: true
            }
        );
        assert_eq!(hint.checking, Some("SSINFSIGHDR I"));
    }

    #[test]
    fn only_a_new_sample_rate_is_a_hint() {
        let now = Instant::now();
        let wait = || Duration::from_secs(1);
        let mut hint = SignalHint::default();
        hint.line("SSINFAISFSV 48K", AnswerLine::Other, now, wait);
        // The receiver repeats it every few seconds.
        hint.line("SSINFAISFSV 48K", AnswerLine::Other, now, wait);
        assert_eq!(hint.due, None);
        hint.line("SSINFAISFSV 441", AnswerLine::Other, now, wait);
        assert_eq!(hint.due, Some(now + wait()));
        // The first value is no change.
        let mut first = SignalHint::default();
        first.line("SSINFAISFSV 441", AnswerLine::Other, now, wait);
        assert_eq!(first.due, None);
    }

    #[test]
    fn an_answer_without_values_asks_once_more() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::default();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        hint.take_due();
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, now, wait);
        assert_eq!(hint.due, Some(now + SIGNAL_AGAIN));
        hint.take_due();
        // Only once.
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, now, wait);
        assert_eq!(hint.due, None);
        // The same for the other resolution line.
        let mut dv = SignalHint::default();
        dv.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        dv.take_due();
        dv.line("SYSDVIN --- ", AnswerLine::Answer, now, wait);
        assert_eq!(dv.due, Some(now + SIGNAL_AGAIN));
    }

    #[test]
    fn an_empty_resolution_asks_once_more() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::default();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        hint.take_due();
        hint.line("SSINFSIGRES I", AnswerLine::Answer, now, wait);
        assert_eq!(hint.due, Some(now + SIGNAL_AGAIN));
        assert!(hint.read.video);
    }

    #[test]
    fn a_hint_during_the_second_read_wait_joins_it() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::default();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        hint.take_due();
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, now, wait);
        let later = now + Duration::from_millis(200);
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, later, wait);
        // The hint keeps the time of the second read and adds the channels.
        assert_eq!(hint.due, Some(now + SIGNAL_AGAIN));
        assert_eq!(
            hint.take_due(),
            SignalRead {
                video: true,
                channels: true
            }
        );
        // No third video read.
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, later, wait);
        assert_eq!(hint.due, None);
    }

    #[test]
    fn a_hint_during_the_read_of_a_changed_check_joins_it() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint {
            checking: Some("SSINFSIGHDR I"),
            ..SignalHint::default()
        };
        // The connection checks each line with `line` first.
        hint.line("SSINFSIGRES I4K24", AnswerLine::Answer, now, wait);
        hint.check_line("SSINFSIGRES I4K24", AnswerLine::Answer, true, now);
        assert_eq!(hint.due, Some(now));
        let later = now + Duration::from_millis(200);
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, later, wait);
        // The hint keeps the time and adds the channels.
        assert_eq!(hint.due, Some(now));
        assert_eq!(
            hint.take_due(),
            SignalRead {
                video: true,
                channels: true
            }
        );
    }

    #[test]
    fn a_known_resolution_cancels_the_video_of_a_changed_check_read() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint {
            checking: Some("SSINFSIGHDR I"),
            ..SignalHint::default()
        };
        hint.line("SSINFSIGRES I4K24", AnswerLine::Answer, now, wait);
        hint.check_line("SSINFSIGRES I4K24", AnswerLine::Answer, true, now);
        assert_eq!(hint.due, Some(now));
        // Another client asked: the line has the new values.
        hint.line("SSINFSIGRES I4K60", AnswerLine::Other, now, wait);
        assert!(!hint.read.video);
        // The read had no channels, so nothing is asked.
        assert_eq!(hint.due, None);
    }

    #[test]
    fn a_dropped_second_read_does_not_block_a_later_one() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::default();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        hint.take_due();
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, now, wait);
        assert_eq!(hint.due, Some(now + SIGNAL_AGAIN));
        // Another client asked: the second read is dropped.
        hint.line("SSINFSIGRES I4K60", AnswerLine::Other, now, wait);
        assert_eq!(hint.due, None);
        // A changed check answer starts a new first read.
        hint.checking = Some("SSINFSIGHDR I");
        hint.line("SSINFSIGRES I4K24", AnswerLine::Answer, now, wait);
        hint.check_line("SSINFSIGRES I4K24", AnswerLine::Answer, true, now);
        hint.take_due();
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, now, wait);
        assert_eq!(hint.due, Some(now + SIGNAL_AGAIN));
    }

    #[test]
    fn an_answer_without_values_while_a_read_is_due_sets_no_second_read() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::default();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        hint.take_due();
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, now, wait);
        // The read of the second hint stays due and asks the video.
        assert_eq!(hint.due, Some(now + wait()));
        assert!(hint.read.video);
    }

    #[test]
    fn a_new_sample_rate_in_an_own_answer_is_found_at_its_repeat() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        let mut hint = SignalHint::default();
        hint.line("SSINFAISFSV 48K", AnswerLine::Other, now, wait);
        for answer in [AnswerLine::Answer, AnswerLine::Related] {
            hint.line("SSINFAISFSV 441", answer, now, wait);
            assert_eq!(hint.due, None);
        }
        hint.line("SSINFAISFSV 441", AnswerLine::Other, now, wait);
        assert_eq!(hint.due, Some(now + wait()));
    }

    #[test]
    fn an_answer_without_values_outside_a_hint_read_asks_nothing() {
        let now = Instant::now();
        let wait = || Duration::from_millis(500);
        // An answer of the start, or of a refresh.
        let mut hint = SignalHint::default();
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, now, wait);
        assert_eq!(hint.due, None);
        // An answer to another client.
        hint.line("MSDOLBY ATMOS", AnswerLine::Other, now, wait);
        hint.take_due();
        hint.line("SSINFSIGRES I--- ", AnswerLine::Other, now, wait);
        assert_eq!(hint.due, None);
        // Known values end the hint read.
        hint.line("SSINFSIGRES I4K24", AnswerLine::Answer, now, wait);
        hint.line("SSINFSIGRES I--- ", AnswerLine::Answer, now, wait);
        assert_eq!(hint.due, None);
    }

    #[test]
    fn the_random_wait_is_in_its_range() {
        let TelnetConfig {
            signal_wait_min: min,
            signal_wait_max: max,
            ..
        } = TelnetConfig::default();
        let waits: Vec<_> = (0..50).map(|_| random_wait(min, max)).collect();
        assert!(waits.iter().all(|wait| (min..=max).contains(wait)));
        assert!(waits.iter().any(|wait| *wait != waits[0]));
        assert_eq!(random_wait(min, min), min);
    }

    fn test_queries(brand: Brand, zones: Option<u8>, version: &str) -> Queries {
        Queries::new(QueryGroup::DEFAULT_ORDER, &test_info(version, brand, zones))
    }

    fn has(queries: &VecDeque<Cow<'static, str>>, text: &str) -> bool {
        queries.iter().any(|query| query == text)
    }

    #[test]
    fn queries_follow_the_spec_generation() {
        let all = |version| test_queries(Brand::Denon, Some(3), version).all();
        let current = all("0301");
        for text in ["PSMODE: ?", "PSFH: ?", "MNPRV?", "PSSB: ?"] {
            assert!(!has(&current, text), "{text}");
        }
        assert!(has(&current, "MV?") && has(&current, "PSDIL ?"));
        let denon2015 = all("0300");
        assert!(has(&denon2015, "PSMODE: ?") && has(&denon2015, "PSDIL ?"));
        assert!(!has(&denon2015, "PSFH: ?") && !has(&denon2015, "MNPRV?"));
        let marantz2015 = test_queries(Brand::Marantz, Some(3), "0300").all();
        assert!(has(&marantz2015, "PSMODE: ?") && has(&marantz2015, "PSDIL ?"));
        for text in ["PSFH: ?", "MNPRV?", "PSDCO ?", "PSRSZ ?"] {
            assert!(!has(&marantz2015, text), "{text}");
        }
        assert!(has(&all(""), "PSAFD ?"));
        let marantz2013 = test_queries(Brand::Marantz, Some(3), "0210").all();
        assert!(has(&marantz2013, "PSFH: ?") && !has(&marantz2013, "PSDIL ?"));
    }

    #[test]
    fn power_query_depends_on_the_zones() {
        let multi = test_queries(Brand::Denon, Some(3), "").all();
        assert_eq!(multi.front().map(Cow::as_ref), Some("ZM?"));
        let single = test_queries(Brand::Marantz, Some(1), "").all();
        assert_eq!(single.front().map(Cow::as_ref), Some("PW?"));
        for (zones, power) in [(Some(0), "PW?"), (Some(4), "ZM?"), (None, "ZM?")] {
            let first = test_queries(Brand::Denon, zones, "").all().pop_front();
            assert_eq!(first.as_deref(), Some(power), "{zones:?}");
        }
        assert_eq!(
            multi.len(),
            1 + queries(Brand::Denon, QueryGroup::DEFAULT_ORDER).count()
        );
        let zone_queries = queries(Brand::Marantz, QueryGroup::DEFAULT_ORDER)
            .filter(|text| query_for_text(text).is_some_and(|query| query.zone() != Zone::Main))
            .count();
        assert_eq!(
            single.len(),
            1 + queries(Brand::Marantz, QueryGroup::DEFAULT_ORDER).count() - zone_queries
        );
    }

    #[test]
    fn queries_follow_the_zones() {
        let all = |zones| test_queries(Brand::Denon, zones, "0301").all();
        let zone2 = [
            "Z2?",
            "Z2MU?",
            "Z2SLP?",
            "Z2QUICK ?",
            "SSVCTZ2S ?",
            "Z2HDA?",
        ];
        let zone3 = ["Z3?", "Z3MU?", "Z3SLP?", "Z3QUICK ?", "SSVCTZ3S ?", "Z3CS?"];
        for (zones, has_zone2, has_zone3) in [
            (Some(1), false, false),
            (Some(2), true, false),
            (Some(3), true, true),
            (Some(4), true, true),
            (Some(0), false, false),
            (None, true, true),
        ] {
            let queries = all(zones);
            assert!(has(&queries, "MV?"), "{zones:?}");
            for text in zone2 {
                assert_eq!(has(&queries, text), has_zone2, "{zones:?} {text}");
            }
            for text in zone3 {
                assert_eq!(has(&queries, text), has_zone3, "{zones:?} {text}");
            }
        }
    }

    #[test]
    fn queries_follow_info_offers() {
        for (version, zones) in [("0301", Some(1)), ("0300", Some(2)), ("", None)] {
            for brand in [Brand::Denon, Brand::Marantz] {
                let info = test_info(version, brand, zones);
                let list = Queries::new(QueryGroup::DEFAULT_ORDER, &info);
                for text in queries(brand, QueryGroup::DEFAULT_ORDER) {
                    let query = query_for_text(text).unwrap();
                    assert_eq!(list.wanted(text), info.offers(query), "{text}");
                }
            }
        }
    }

    #[test]
    fn only_a_line_that_was_not_written_can_be_sent_again() {
        let (done, refused) = oneshot::channel();
        Outgoing {
            line: "MVUP\r".to_owned(),
            done: Some(done),
            hold: false,
        }
        .fail();
        let error = refused.blocking_recv().unwrap().unwrap_err();
        assert!(matches!(error, Error::NotConnected), "{error:?}");
        assert!(error.is_not_sent());

        let error = maybe_written("192.168.1.20");
        assert!(
            matches!(&error, Error::Network { sent: true, request, .. }
                if request == "telnet send to 192.168.1.20"),
            "{error:?}"
        );
        assert!(!error.is_not_sent());
    }

    #[tokio::test(start_paused = true)]
    async fn requests_are_refused_while_there_is_no_connection() {
        let (sender, mut requests) = mpsc::channel(4);
        let (done, refused) = oneshot::channel();
        let outgoing = Outgoing {
            line: "MVUP\r".to_owned(),
            done: Some(done),
            hold: false,
        };
        sender.send(Request::Send(outgoing)).await.unwrap();
        sender.send(Request::Refresh).await.unwrap();
        let output = refusing_requests(&mut requests, async {
            tokio::time::sleep(Duration::from_secs(1)).await;
            7
        })
        .await;
        assert_eq!(output, 7);
        assert!(matches!(refused.await, Ok(Err(Error::NotConnected))));
        assert!(requests.try_recv().is_err());
    }

    /// A Denon queue with the background queries `background`.
    fn denon_queue(background: &[&'static str]) -> Queue {
        let background = background.iter().copied().map(Cow::Borrowed).collect();
        Queue::new(background, Brand::Denon)
    }

    /// A waiter whose deadline does not come in the test.
    fn waiter(queue: &mut Queue) -> oneshot::Receiver<Result<SyncResult, Error>> {
        waiter_until(queue, Instant::now() + Duration::from_secs(3600))
    }

    fn waiter_until(
        queue: &mut Queue,
        deadline: Instant,
    ) -> oneshot::Receiver<Result<SyncResult, Error>> {
        waiter_with(queue, deadline, false)
    }

    /// As [`waiter`], for the wait of the start.
    fn start_waiter(queue: &mut Queue) -> oneshot::Receiver<Result<SyncResult, Error>> {
        waiter_with(queue, Instant::now() + Duration::from_secs(3600), true)
    }

    fn waiter_with(
        queue: &mut Queue,
        deadline: Instant,
        start: bool,
    ) -> oneshot::Receiver<Result<SyncResult, Error>> {
        let (done, waiting) = oneshot::channel();
        queue.add_waiter(done, deadline, start);
        waiting
    }

    /// The result of a wait that ended, with these queries not answered.
    fn done(not_answered: &[&'static str]) -> SyncResult {
        SyncResult::Done(not_answered.iter().copied().map(Cow::Borrowed).collect())
    }

    /// Writes the next query that waits, as the worker does.
    fn write_next(queue: &mut Queue) {
        let query = queue.background.pop_front().unwrap();
        queue.written(query, Instant::now());
    }

    #[test]
    fn only_passed_misses_count_for_absent_values() {
        let info = Arc::new(RwLock::new(Arc::new(test_info(
            "0301",
            Brand::Denon,
            Some(3),
        ))));
        let telnet = Telnet::new(TelnetConfig::default(), Duration::ZERO, &info, Span::none());
        let channels = Channels::new(State::new(false));
        let mut queue = denon_queue(&[]);
        queue.miss_counter = Some(MissCounter {
            absent: Arc::clone(&telnet.absent),
            channels: channels.clone(),
        });
        let quiet = Duration::from_millis(100);
        let mut now = Instant::now();
        let mut round = |queue: &mut Queue, queries: &[&'static str]| {
            for &query in queries {
                queue.written(Cow::Borrowed(query), now);
            }
            queue.answer_line("ZMON", now);
            now += quiet * 2;
            queue.check_answers(now, quiet, None);
            assert!(queue.answers.is_idle());
        };
        // The main zone is not known to be on, or is off: nothing counts.
        for _ in 0..SignalMisses::LIMIT {
            round(&mut queue, &["SSINFSIGHDR ?", "ZM?"]);
        }
        channels.apply_line("ZMOFF");
        for _ in 0..SignalMisses::LIMIT {
            round(&mut queue, &["SSINFSIGHDR ?", "ZM?"]);
        }
        channels.apply_line("ZMON");
        // Two copies in one batch count once.
        round(
            &mut queue,
            &["SSINFSIGHDR ?", "SSINFSIGHDR ?", "ZM?", "SSINFSIGFRL ?"],
        );
        // The answer passes only `SSINFSIGHDR ?`. `SSINFSIGFRL ?` counts as
        // not answered too, but it is not passed, so it does not count.
        for _ in 2..SignalMisses::LIMIT {
            assert!(info.read().unwrap().absent.is_empty());
            round(&mut queue, &["SSINFSIGHDR ?", "ZM?", "SSINFSIGFRL ?"]);
        }
        assert!(info.read().unwrap().absent.is_empty());
        round(&mut queue, &["SSINFSIGHDR ?", "ZM?", "SSINFSIGFRL ?"]);
        let absent = info.read().unwrap().absent;
        assert_eq!(absent, QuerySet::EMPTY.with(Query::HdrFormat));
        assert_eq!(*telnet.watch_absent().borrow(), absent);
    }

    #[test]
    fn a_cancelled_pass_does_not_count_for_absent_values() {
        let info = Arc::new(RwLock::new(Arc::new(test_info(
            "0301",
            Brand::Denon,
            Some(3),
        ))));
        let telnet = Telnet::new(TelnetConfig::default(), Duration::ZERO, &info, Span::none());
        let channels = Channels::new(State::new(false));
        channels.apply_line("ZMON");
        let mut queue = denon_queue(&[]);
        queue.miss_counter = Some(MissCounter {
            absent: Arc::clone(&telnet.absent),
            channels,
        });
        let quiet = Duration::from_millis(100);
        let mut now = Instant::now();
        for _ in 0..=SignalMisses::LIMIT {
            for query in ["MU?", "SSINFSIGHDR ?", "ZM?"] {
                queue.written(Cow::Borrowed(query), now);
            }
            queue.answer_line("ZMON", now);
            // The answer to the older `MU?` cancels the pass of
            // `SSINFSIGHDR ?`.
            queue.answer_line("MUOFF", now);
            now += quiet * 2;
            queue.check_answers(now, quiet, None);
            assert!(queue.answers.is_idle());
        }
        assert!(info.read().unwrap().absent.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn until_does_not_wait_for_a_time_that_has_come() {
        // Between two steps of the tokio timer, which waits for the next step.
        tokio::time::advance(Duration::from_micros(500)).await;
        let start = Instant::now();
        until(start).await;
        assert_eq!(Instant::now(), start);
        let later = start + Duration::from_millis(50);
        until(later).await;
        let woke = Instant::now();
        assert!(woke >= later && woke < later + Duration::from_millis(2));
        until(start).await;
        assert_eq!(Instant::now(), woke);
    }

    #[tokio::test(start_paused = true)]
    async fn only_the_queries_of_the_caller_are_reported() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        queue.add_own(["SYSDA ?"]);
        queue.add(["MV?"]);
        write_next(&mut queue);
        write_next(&mut queue);
        let mut waiting = waiter(&mut queue);
        let mut start = start_waiter(&mut queue);
        queue.check_answers(Instant::now() + quiet, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&["MV?"]));
        assert_eq!(start.try_recv().unwrap().unwrap(), done(&["MV?"]));
        assert_eq!(queue.own, [] as [&str; 0]);
    }

    #[tokio::test(start_paused = true)]
    async fn an_own_query_stays_own_while_it_waits_for_its_answer() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.add(["MV?"]);
        write_next(&mut queue);
        tokio::time::advance(ms(1000)).await;
        queue.add_own(["SYSDA ?"]);
        write_next(&mut queue);
        let mut waiting = waiter(&mut queue);
        // Only `MV?` counts as not answered: `SYSDA ?` waits for its answer
        // and stays the connection's own query.
        queue.check_answers(start + quiet, quiet, None);
        assert_eq!(queue.answers.open().collect::<Vec<_>>(), ["SYSDA ?"]);
        assert_eq!(queue.own, ["SYSDA ?"]);
        // Its later miss is not reported.
        queue.check_answers(start + ms(3000), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&["MV?"]));
        assert_eq!(queue.own, [] as [&str; 0]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_miss_before_the_start_waits_reports_only_the_queries_of_the_caller() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        queue.add(["MV?"]);
        queue.add_own(["SYSDA ?"]);
        write_next(&mut queue);
        write_next(&mut queue);
        let later = Instant::now() + quiet;
        queue.check_answers(later, quiet, None);
        let mut start = start_waiter(&mut queue);
        queue.check_answers(later, quiet, None);
        assert_eq!(start.try_recv().unwrap().unwrap(), done(&["MV?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn an_own_query_written_twice_is_not_reported() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        queue.add_own(["SYSDA ?"]);
        write_next(&mut queue);
        queue.add_own(["SYSDA ?"]);
        write_next(&mut queue);
        let mut waiting = waiter(&mut queue);
        queue.check_answers(Instant::now() + quiet, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
        assert_eq!(queue.own, [] as [&str; 0]);
    }

    #[tokio::test(start_paused = true)]
    async fn an_own_query_that_waits_for_its_second_write_stays_own() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        queue.add_own(["SYSDA ?"]);
        write_next(&mut queue);
        queue.add_own(["SYSDA ?"]);
        let mut waiting = waiter(&mut queue);
        let later = Instant::now() + quiet;
        queue.check_answers(later, quiet, None);
        assert_eq!(queue.own, ["SYSDA ?"]);
        write_next(&mut queue);
        queue.check_answers(later + quiet, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
        assert_eq!(queue.own, [] as [&str; 0]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_query_written_twice_is_reported_once() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        queue.add(["PSDYNVOL ?"]);
        write_next(&mut queue);
        // Asked again while the first copy waits for its answer.
        queue.add(["PSDYNVOL ?"]);
        write_next(&mut queue);
        let mut waiting = waiter(&mut queue);
        queue.check_answers(Instant::now() + quiet, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&["PSDYNVOL ?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_query_of_the_caller_stays_the_callers() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        queue.add(["SYSDA ?"]);
        write_next(&mut queue);
        queue.add_own(["SYSDA ?"]);
        assert_eq!(queue.own, [] as [&str; 0]);
        queue.add_own(["SYSMI ?"]);
        // The caller asks it later.
        queue.add(["SYSMI ?"]);
        assert_eq!(queue.own, [] as [&str; 0]);
        write_next(&mut queue);
        write_next(&mut queue);
        let mut waiting = waiter(&mut queue);
        queue.check_answers(Instant::now() + quiet, quiet, None);
        assert_eq!(
            waiting.try_recv().unwrap().unwrap(),
            done(&["SYSDA ?", "SYSMI ?"])
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_waiter_at_its_deadline_gets_no_own_queries() {
        let mut queue = denon_queue(&[]);
        queue.add_own(["SYSDA ?"]);
        write_next(&mut queue);
        queue.add_own(["SYSMI ?"]);
        queue.add(["MV?"]);
        let now = Instant::now();
        let mut waiting = waiter_until(&mut queue, now);
        queue.end_late_waiters(now);
        let open = SyncResult::TimedOut(vec![Cow::Borrowed("MV?")]);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), open);
    }

    #[tokio::test(start_paused = true)]
    async fn a_waiter_ends_when_the_answers_are_complete() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("TR?"), Instant::now());
        let mut waiting = waiter(&mut queue);
        assert_eq!(queue.answer_time(quiet), Some(start + quiet));
        queue.answer_line("TR3 ON", start + ms(100));
        // More lines of the answer can follow.
        assert_eq!(queue.answer_time(quiet), Some(start + ms(400)));
        queue.answer_line("TR1 OFF", start + ms(200));
        queue.check_answers(start + ms(400), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.check_answers(start + ms(500), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
        assert_eq!(queue.answer_time(quiet), None);
    }

    #[tokio::test(start_paused = true)]
    async fn late_lines_of_an_answer_do_not_keep_a_wait_going() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("MV?"), Instant::now());
        let mut waiting = waiter(&mut queue);
        queue.answer_line("MV50", start);
        // A volume ramp of another client: only the first line after the answer
        // is close enough.
        queue.answer_line("MV51", start + ms(200));
        queue.answer_line("MV52", start + ms(400));
        assert_eq!(queue.answer_time(quiet), Some(start + ms(500)));
        queue.check_answers(start + ms(400), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.check_answers(start + ms(500), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_query_without_an_answer_is_reported_after_the_quiet_time() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("PSIMAXSWM ?"), Instant::now());
        queue.written(Cow::Borrowed("OPSMLALL ?"), Instant::now());
        let mut waiting = waiter(&mut queue);
        // A line of the list answers a later query, so the receiver passed
        // `PSIMAXSWM ?`. It counts as not answered the quiet time after its
        // write, and not before `PASS_SETTLE` after the line.
        let passed = start + ms(1500);
        queue.answer_line("OPSMLALL MOV011Stereo", passed);
        assert_eq!(queue.answer_time(quiet), Some(passed + PASS_SETTLE));
        queue.check_answers(passed + PASS_SETTLE - ms(1), quiet, None);
        assert_eq!(queue.answers.open().count(), 2);
        queue.check_answers(passed + PASS_SETTLE, quiet, None);
        assert_eq!(queue.answers.open().collect::<Vec<_>>(), ["OPSMLALL ?"]);
        // The list waits for its end line. Other lines do not count.
        queue.answer_line("MVMAX 98", start + ms(3000));
        queue.check_answers(start + ms(3000), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.answer_line("OPSMLALL END", start + ms(3200));
        queue.check_answers(start + ms(3499), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.check_answers(start + ms(3500), quiet, None);
        let missed = waiting.try_recv().unwrap().unwrap();
        assert_eq!(missed, done(&["PSIMAXSWM ?"]));
        assert!(queue.answers.is_idle());
    }

    #[tokio::test(start_paused = true)]
    async fn a_digital_codec_miss_is_not_reported() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        // No wait of the start waits yet.
        write_all(&mut queue, &["DC?", "PSIMAXSWM ?"], start);
        queue.check_answers(start + quiet, quiet, None);
        assert_eq!(queue.start_missed, ["PSIMAXSWM ?"]);
        write_all(&mut queue, &["DC?", "PSIMAXSWM ?"], start + quiet);
        let mut waiting = waiter(&mut queue);
        queue.check_answers(start + quiet * 2, quiet, None);
        queue.check_answers(start + quiet * 2 + ANSWER_SETTLE, quiet, None);
        let missed = waiting.try_recv().unwrap().unwrap();
        assert_eq!(missed, done(&["PSIMAXSWM ?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn only_the_wait_of_a_probe_gets_a_digital_codec_miss() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let (_outcome, mut probe) = probe_wait_for(&mut queue, &["DC?", "ZM?"]);
        let mut plain = waiter(&mut queue);
        let start = Instant::now();
        write_next(&mut queue);
        write_next(&mut queue);
        queue.answer_line("ZMON", start);
        queue.check_answers(start + quiet, quiet, None);
        queue.check_answers(start + quiet + ANSWER_SETTLE, quiet, None);
        assert_eq!(probe.try_recv().unwrap().unwrap(), done(&["DC?"]));
        assert_eq!(plain.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_wait_for_an_asked_digital_codec_ends_without_a_miss() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        let mut asked = asked_waiter(&mut queue, &["DC?"], start + quiet * 4);
        let mut of_start = start_waiter(&mut queue);
        write_next(&mut queue);
        queue.check_answers(start + quiet - Duration::from_millis(1), quiet, None);
        assert!(asked.try_recv().is_err());
        queue.check_answers(start + quiet, quiet, None);
        queue.check_answers(start + quiet + ANSWER_SETTLE, quiet, None);
        assert_eq!(asked.try_recv().unwrap().unwrap(), done(&[]));
        assert_eq!(of_start.try_recv().unwrap().unwrap(), done(&[]));
    }

    /// Asks `DC?` and `MU?` with a wait. Writes `DC?` at once and `MU?`
    /// after the quiet time, when `DC?` counts as not answered. Gives the
    /// time of the second write, the quiet misses of the wait and its end.
    fn asked_with_a_quiet_miss(queue: &mut Queue, quiet: Duration) -> QuietWait {
        let start = Instant::now();
        let (apart, end) = asked_waiter_apart(queue, &["DC?", "MU?"], start + quiet * 4);
        write_next(queue);
        queue.check_answers(start + quiet, quiet, None);
        let query = queue.background.pop_front().unwrap();
        queue.written(query, start + quiet);
        (start + quiet, apart, end)
    }

    /// Gets the quiet misses of a wait for asked queries.
    type QuietMisses = oneshot::Receiver<Vec<Cow<'static, str>>>;

    /// Gets the end of a wait.
    type WaitEnd = oneshot::Receiver<Result<SyncResult, Error>>;

    /// See [`asked_with_a_quiet_miss`].
    type QuietWait = (Instant, QuietMisses, WaitEnd);

    /// As [`asked_waiter`]. Also gives the quiet misses of the wait, first.
    fn asked_waiter_apart(
        queue: &mut Queue,
        queries: &[&'static str],
        deadline: Instant,
    ) -> (QuietMisses, WaitEnd) {
        let (waited, _) = oneshot::channel();
        let (quiet_missed, apart) = oneshot::channel();
        let (done, end) = oneshot::channel();
        let reply = AskReply {
            waited,
            quiet_missed,
            done,
        };
        let texts = named_texts(queries);
        let mode = SoundModeUse::of(None);
        queue.ask_and_wait(&mut DuplicateFilter::new(), texts, mode, reply, deadline);
        (apart, end)
    }

    #[tokio::test(start_paused = true)]
    async fn a_wait_for_asked_queries_gives_its_digital_codec_miss_apart() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let (second, mut apart, mut end) = asked_with_a_quiet_miss(&mut queue, quiet);
        assert!(apart.try_recv().is_err());
        queue.check_answers(second + quiet, quiet, None);
        queue.check_answers(second + quiet + ANSWER_SETTLE, quiet, None);
        assert_eq!(apart.try_recv().unwrap(), ["DC?"]);
        assert_eq!(end.try_recv().unwrap().unwrap(), done(&["MU?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_answer_removes_the_digital_codec_miss_of_a_wait() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let (second, mut apart, mut end) = asked_with_a_quiet_miss(&mut queue, quiet);
        queue.answer_line("DCAUTO", second);
        queue.check_answers(second + quiet, quiet, None);
        queue.check_answers(second + quiet + ANSWER_SETTLE, quiet, None);
        assert_eq!(apart.try_recv().unwrap(), Vec::<Cow<'static, str>>::new());
        assert_eq!(end.try_recv().unwrap().unwrap(), done(&["MU?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn two_copies_of_a_missed_digital_codec_are_one_quiet_miss() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        let (mut apart, mut end) = asked_waiter_apart(&mut queue, &["DC?"], start + quiet * 4);
        write_next(&mut queue);
        queue.written(Cow::Borrowed("DC?"), start);
        queue.check_answers(start + quiet, quiet, None);
        queue.check_answers(start + quiet + ANSWER_SETTLE, quiet, None);
        assert_eq!(apart.try_recv().unwrap(), ["DC?"]);
        assert_eq!(end.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_later_copy_of_a_missed_digital_codec_is_not_added() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let (second, mut apart, mut end) = asked_with_a_quiet_miss(&mut queue, quiet);
        // Another copy of `DC?`, written with `MU?`.
        queue.written(Cow::Borrowed("DC?"), second);
        queue.check_answers(second + quiet, quiet, None);
        queue.check_answers(second + quiet + ANSWER_SETTLE, quiet, None);
        assert_eq!(apart.try_recv().unwrap(), ["DC?"]);
        assert_eq!(end.try_recv().unwrap().unwrap(), done(&["MU?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_wait_that_times_out_gives_its_digital_codec_miss_apart() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let (second, mut apart, mut end) = asked_with_a_quiet_miss(&mut queue, quiet);
        queue.check_answers(second + quiet / 2, quiet, None);
        assert!(end.try_recv().is_err());
        // The deadline of the wait. `MU?` is still open.
        queue.end_late_waiters(second + quiet * 3);
        assert_eq!(apart.try_recv().unwrap(), ["DC?"]);
        let open = SyncResult::TimedOut(vec![Cow::Borrowed("MU?")]);
        assert_eq!(end.try_recv().unwrap().unwrap(), open);
    }

    #[tokio::test(start_paused = true)]
    async fn a_digital_codec_copy_that_is_open_at_the_deadline_is_no_quiet_miss() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        // A copy of `DC?` that was written before the wait.
        queue.written(Cow::Borrowed("DC?"), start);
        let (mut apart, mut end) = asked_waiter_apart(&mut queue, &["DC?"], start + quiet * 2);
        // The first copy counts as not answered. The asked one is not written.
        queue.check_answers(start + quiet, quiet, None);
        queue.check_answers(start + quiet + ANSWER_SETTLE, quiet, None);
        assert!(end.try_recv().is_err());
        queue.end_late_waiters(start + quiet * 2);
        assert_eq!(apart.try_recv().unwrap(), Vec::<Cow<'static, str>>::new());
        let open = SyncResult::TimedOut(vec![Cow::Borrowed("DC?")]);
        assert_eq!(end.try_recv().unwrap().unwrap(), open);
    }

    #[tokio::test(start_paused = true)]
    async fn a_digital_codec_miss_is_left_out_when_an_own_query_is_missed_too() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        // The connection asks `PSDEL ?` by itself. Its miss is removed after
        // the digital codec miss is put last.
        queue.add_own(["PSDEL ?"]);
        write_next(&mut queue);
        write_all(&mut queue, &["MU?", "DC?", "PSIMAXSWM ?"], start);
        let mut waiting = waiter(&mut queue);
        queue.check_answers(start + quiet, quiet, None);
        queue.check_answers(start + quiet + ANSWER_SETTLE, quiet, None);
        let missed = waiting.try_recv().unwrap().unwrap();
        assert_eq!(missed, done(&["MU?", "PSIMAXSWM ?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_digital_codec_that_is_open_at_the_deadline_is_given() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        let mut asked = asked_waiter(&mut queue, &["DC?"], start + quiet / 2);
        let mut plain = waiter_until(&mut queue, start + quiet / 2);
        write_next(&mut queue);
        queue.check_answers(start + quiet / 2, quiet, None);
        let open = SyncResult::TimedOut(vec![Cow::Borrowed("DC?")]);
        assert_eq!(asked.try_recv().unwrap().unwrap(), open);
        assert_eq!(plain.try_recv().unwrap().unwrap(), open);
    }

    #[tokio::test(start_paused = true)]
    async fn a_probe_wait_that_times_out_keeps_a_digital_codec_miss() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        // The deadline of the probe wait is 9 s after its start.
        let (_outcome, mut probe) = probe_wait_for(&mut queue, &["DC?", "ZM?"]);
        let start = Instant::now();
        write_next(&mut queue);
        queue.check_answers(start + quiet, quiet, None);
        assert!(probe.try_recv().is_err());
        queue.check_answers(start + Duration::from_secs(9), quiet, None);
        let open = SyncResult::TimedOut(vec![Cow::Borrowed("DC?"), Cow::Borrowed("ZM?")]);
        assert_eq!(probe.try_recv().unwrap().unwrap(), open);
    }

    #[test]
    fn the_subwoofer_follow_up_asks_for_channel_levels_the_groups_do_not_ask() {
        let info = test_info("0301", Brand::Denon, Some(3));
        let follow_up = Queries::new(QueryGroup::START_ORDER, &info)
            .subwoofer_follow_up()
            .unwrap();
        assert_eq!((follow_up.missed, follow_up.ask), ("PSSWR ?", "CV?"));
        let fetched = Queries::new(QueryGroup::DEFAULT_ORDER, &info);
        assert!(fetched.subwoofer_follow_up().is_none());
        let absent = Info {
            absent: QuerySet::EMPTY.with(Query::ChannelVolume),
            ..info
        };
        let queries = Queries::new(QueryGroup::START_ORDER, &absent);
        assert!(queries.subwoofer_follow_up().is_none());
    }

    #[test]
    fn channel_levels_take_the_place_of_an_absent_subwoofer_query() {
        let info = test_info("0301", Brand::Denon, Some(3));
        let count = |list: &[&str], text: &str| list.iter().filter(|q| **q == text).count();
        let toggles = |queries: Queries| queries.group(QueryGroup::Toggles).collect::<Vec<_>>();
        let switch_counts = |queries: Queries| {
            let all = queries.all();
            let all: Vec<&str> = all.iter().map(AsRef::as_ref).collect();
            (count(&all, "PSSWR ?"), count(&all, "CV?"))
        };
        let start = Queries::new(QueryGroup::START_ORDER, &info);
        assert_eq!(start.group_text("PSSWR ?"), Some("PSSWR ?"));
        assert_eq!(count(&toggles(start), "CV?"), 0);
        let absent = Info {
            absent: QuerySet::EMPTY.with(Query::Subwoofer),
            ..info.clone()
        };
        let start = Queries::new(QueryGroup::START_ORDER, &absent);
        assert_eq!(start.group_text("PSSWR ?"), Some("CV?"));
        assert_eq!(switch_counts(start), (0, 1));
        assert_eq!(count(&toggles(start), "CV?"), 1);
        // The groups ask `CV?` anyway.
        let fetched = Queries::new(QueryGroup::DEFAULT_ORDER, &absent);
        assert_eq!(switch_counts(fetched), (0, 1));
        assert_eq!(fetched.group_text("PSSWR ?"), None);
        // A value that the feature list lacks is not replaced.
        let unlisted = Info {
            features: Some(DeviceFeatures::default().with(DeviceFeature::Lfe)),
            ..info
        };
        let start = Queries::new(QueryGroup::START_ORDER, &unlisted);
        assert_eq!(start.group_text("PSSWR ?"), None);
    }

    #[test]
    fn a_refresh_wait_waits_for_channel_levels_in_place_of_an_absent_subwoofer_query() {
        let info = Info {
            absent: QuerySet::EMPTY.with(Query::Subwoofer),
            ..test_info("0301", Brand::Denon, Some(3))
        };
        let queries = Queries::new(QueryGroup::START_ORDER, &info);
        let waited = refresh_waited_with(queries, AskTexts::with_capacity(0), None);
        assert!(waited.contains(&Cow::Borrowed("CV?")));
        assert!(!waited.contains(&Cow::Borrowed("PSSWR ?")));
    }

    /// The follow-up of a receiver that does not fetch `CV?`.
    const SUBWOOFER: Option<MissFollowUp> = Some(MissFollowUp {
        missed: "PSSWR ?",
        ask: "CV?",
    });

    #[tokio::test(start_paused = true)]
    async fn a_subwoofer_miss_asks_for_the_channel_levels_once() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let mut waiting = waiter(&mut queue);
        let start = Instant::now();
        queue.written(Cow::Borrowed("PSSWR ?"), start);
        queue.check_answers(start + quiet, quiet, SUBWOOFER);
        assert_eq!(queue.background, ["CV?"]);
        assert_eq!(queue.own, ["CV?"]);
        // The wait also waits for the follow-up query.
        assert!(waiting.try_recv().is_err());
        write_next(&mut queue);
        let later = Instant::now() + quiet;
        queue.check_answers(later, quiet, SUBWOOFER);
        queue.check_answers(later + quiet, quiet, SUBWOOFER);
        // Its miss is not reported, and it asks nothing more.
        assert!(queue.background.is_empty());
        let missed = waiting.try_recv().unwrap().unwrap();
        assert_eq!(missed, done(&["PSSWR ?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_subwoofer_miss_does_not_ask_again_for_open_channel_levels() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let mut waiting = waiter(&mut queue);
        let start = Instant::now();
        queue.add(["PSSWR ?", "CV?"]);
        write_next(&mut queue);
        write_next(&mut queue);
        // A line of a later query passes `PSSWR ?`, while `CV?` stays open.
        let line = start + quiet - Duration::from_millis(1);
        queue.answer_line("CVFL 50", line);
        queue.check_answers(line + PASS_SETTLE, quiet, SUBWOOFER);
        assert_eq!(queue.answers.open().collect::<Vec<_>>(), ["CV?"]);
        assert!(queue.background.is_empty() && queue.own.is_empty());
        queue.check_answers(line + quiet * 2, quiet, SUBWOOFER);
        // `CV?` was the caller's, so its miss is reported.
        let missed = waiting.try_recv().unwrap().unwrap();
        assert_eq!(missed, done(&["PSSWR ?", "CV?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_subwoofer_miss_with_a_channel_level_miss_asks_nothing_more() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("PSSWR ?"), start);
        queue.written(Cow::Borrowed("CV?"), start);
        queue.check_answers(start + quiet, quiet, SUBWOOFER);
        assert!(queue.background.is_empty() && queue.own.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn an_asked_wait_does_not_wait_for_the_channel_levels_after_a_subwoofer_miss() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let deadline = Instant::now() + Duration::from_secs(3600);
        let mut waiting = asked_waiter(&mut queue, &["PSSWR ?"], deadline);
        write_next(&mut queue);
        queue.check_answers(Instant::now() + quiet, quiet, SUBWOOFER);
        assert_eq!(queue.background, ["CV?"]);
        queue.check_answers(Instant::now() + quiet + ANSWER_SETTLE, quiet, SUBWOOFER);
        let missed = waiting.try_recv().unwrap().unwrap();
        assert_eq!(missed, done(&["PSSWR ?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn an_answered_subwoofer_query_asks_nothing_more() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("PSSWR ?"), start);
        queue.answer_line("PSSWR ON", start);
        queue.check_answers(start + quiet, quiet, SUBWOOFER);
        assert!(queue.background.is_empty() && queue.own.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn a_query_that_is_not_passed_waits_while_answers_come() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("SI?"), Instant::now());
        tokio::time::advance(ms(1000)).await;
        queue.written(Cow::Borrowed("MU?"), Instant::now());
        let mut waiting = waiter(&mut queue);
        // The receiver is slow: the answer to `SI?` comes late. `MU?` is not
        // passed, so it waits the quiet time after the last answer.
        queue.answer_line("SIGAME", start + ms(1500));
        assert_eq!(queue.answer_time(quiet), Some(start + ms(3500)));
        queue.check_answers(start + ms(3499), quiet, None);
        assert!(waiting.try_recv().is_err());
        assert!(!queue.answers.is_idle());
        queue.check_answers(start + ms(3500), quiet, None);
        assert!(queue.answers.is_idle());
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&["MU?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_to_an_older_query_cancels_the_pass() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("MU?"), start);
        queue.written(Cow::Borrowed("ZM?"), start + ms(100));
        queue.written(Cow::Borrowed("SI?"), start + ms(200));
        let mut waiting = waiter(&mut queue);
        // The receiver is slow and sends the source by itself. `MU?` and
        // `ZM?` look passed, and stay open for `PASS_SETTLE`.
        let passed = start + ms(2500);
        queue.answer_line("SIGAME", passed);
        assert_eq!(queue.answer_time(quiet), Some(passed + PASS_SETTLE));
        queue.check_answers(start + ms(2700), quiet, None);
        assert_eq!(queue.answers.open().count(), 2);
        // The answer to `MU?` shows that the receiver did not handle `ZM?`
        // yet: it waits the quiet time after the last answer.
        queue.answer_line("MUOFF", start + ms(2700));
        assert_eq!(queue.answer_time(quiet), Some(start + ms(4700)));
        queue.check_answers(start + ms(2800), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.answer_line("ZMON", start + ms(2900));
        queue.check_answers(start + ms(3200), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_passed_query_counts_as_not_answered_after_the_pass_settles() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("MU?"), start);
        queue.written(Cow::Borrowed("ZM?"), start + ms(100));
        queue.written(Cow::Borrowed("SI?"), start + ms(200));
        let mut waiting = waiter(&mut queue);
        let passed = start + ms(2500);
        queue.answer_line("SIGAME", passed);
        queue.check_answers(passed + PASS_SETTLE - ms(1), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.check_answers(passed + PASS_SETTLE, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&["MU?", "ZM?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_that_passes_no_more_queries_keeps_the_settle_time() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("MU?"), start);
        queue.written(Cow::Borrowed("ZM?"), start + ms(100));
        queue.written(Cow::Borrowed("SI?"), start + ms(200));
        let passed = start + ms(2500);
        queue.answer_line("ZMON", passed);
        // `SI?` is answered later, and `MU?` was passed before.
        queue.answer_line("SIGAME", passed + ms(200));
        assert_eq!(queue.answer_time(quiet), Some(passed + PASS_SETTLE));
    }

    #[tokio::test(start_paused = true)]
    async fn a_settled_passed_query_waits_the_quiet_time_after_its_write() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("MU?"), start);
        queue.written(Cow::Borrowed("ZM?"), start + ms(1600));
        queue.written(Cow::Borrowed("SI?"), start + ms(1700));
        queue.answer_line("SIGAME", start + ms(2500));
        queue.check_answers(start + ms(3500), quiet, None);
        assert_eq!(queue.answers.open().collect::<Vec<_>>(), ["ZM?"]);
        queue.check_answers(start + ms(3599), quiet, None);
        assert!(!queue.answers.is_idle());
        queue.check_answers(start + ms(3600), quiet, None);
        assert!(queue.answers.is_idle());
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_of_a_list_does_not_cancel_a_pass() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("OPSMLALL ?"), start);
        queue.written(Cow::Borrowed("SSQS ?"), start + ms(100));
        queue.written(Cow::Borrowed("SI?"), start + ms(200));
        queue.answer_line("OPSMLALL MOV010Stereo", start + ms(300));
        queue.answer_line("SIGAME", start + ms(400));
        // The receiver sends the lines of the list between other answers.
        queue.answer_line("OPSMLALL MOV020Dolby Surround", start + ms(1900));
        assert_eq!(queue.answer_time(quiet), Some(start + quiet));
        queue.check_answers(start + ms(2099), quiet, None);
        assert_eq!(queue.answers.open().collect::<Vec<_>>(), ["SSQS ?"]);
        queue.check_answers(start + ms(2100), quiet, None);
        assert!(queue.answers.is_idle());
    }

    #[tokio::test(start_paused = true)]
    async fn each_passed_query_has_its_own_settle_time() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("MU?"), start);
        queue.written(Cow::Borrowed("SI?"), start + ms(100));
        queue.written(Cow::Borrowed("ZM?"), start + ms(1000));
        queue.written(Cow::Borrowed("MV?"), start + ms(1100));
        queue.answer_line("SIGAME", start + ms(2500));
        // `ZM?` is passed later than `MU?`.
        queue.answer_line("MV50", start + ms(3000));
        assert_eq!(queue.answer_time(quiet), Some(start + ms(3500)));
        queue.check_answers(start + ms(3500), quiet, None);
        assert_eq!(queue.answers.open().collect::<Vec<_>>(), ["ZM?"]);
        assert_eq!(queue.answer_time(quiet), Some(start + ms(4000)));
        queue.check_answers(start + ms(4000), quiet, None);
        assert!(queue.answers.is_idle());
    }

    #[tokio::test(start_paused = true)]
    async fn an_answer_to_an_older_query_keeps_the_passes_before_it() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        for query in ["MU?", "ZM?", "SI?", "MV?"] {
            queue.written(Cow::Borrowed(query), start);
        }
        let passed = start + ms(2500);
        queue.answer_line("MV50", passed);
        // `MU?` stays passed, with its time. `SI?` is not passed.
        queue.answer_line("ZMON", passed + ms(200));
        assert_eq!(queue.answer_time(quiet), Some(passed + PASS_SETTLE));
        queue.check_answers(passed + PASS_SETTLE, quiet, None);
        assert_eq!(queue.answers.open().collect::<Vec<_>>(), ["SI?"]);
        assert_eq!(queue.answer_time(quiet), Some(passed + ms(200) + quiet));
    }

    #[tokio::test(start_paused = true)]
    async fn a_short_quiet_time_limits_the_settle_time() {
        let ms = Duration::from_millis;
        let quiet = ms(100);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        for query in ["MU?", "SI?", "ZM?"] {
            queue.written(Cow::Borrowed(query), start);
        }
        queue.answer_line("SIGAME", start + ms(150));
        assert_eq!(queue.answer_time(quiet), Some(start + ms(250)));
        // An answer within the quiet time before the check.
        queue.answer_line("ZMON", start + ms(200));
        queue.check_answers(start + ms(249), quiet, None);
        assert_eq!(queue.answers.open().collect::<Vec<_>>(), ["MU?"]);
        queue.check_answers(start + ms(250), quiet, None);
        assert!(queue.answers.is_idle());
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_answer_cancels_the_pass() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("MU?"), start);
        queue.written(Cow::Borrowed("ZM?"), start + ms(1600));
        queue.written(Cow::Borrowed("SI?"), start + ms(1700));
        let mut waiting = waiter(&mut queue);
        // `MU?` is passed and counts as not answered. `ZM?` is passed too.
        let passed = start + ms(2500);
        queue.answer_line("SIGAME", passed);
        queue.check_answers(passed + PASS_SETTLE, quiet, None);
        assert_eq!(queue.answers.open().collect::<Vec<_>>(), ["ZM?"]);
        assert_eq!(queue.answer_time(quiet), Some(start + ms(1600) + quiet));
        // The late answer to `MU?` shows that the receiver did not handle
        // `ZM?` yet: it waits the quiet time after this answer.
        let late = passed + PASS_SETTLE + ms(10);
        queue.answer_line("MUOFF", late);
        assert_eq!(queue.answer_time(quiet), Some(late + quiet));
        queue.answer_line("ZMON", late + ms(100));
        queue.check_answers(late + ms(100) + ANSWER_SETTLE, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_waiter_waits_for_the_queries_that_are_not_written() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&["SI?"]);
        let deadline = Instant::now() + Duration::from_secs(3600);
        let mut waiting = waiter_until(&mut queue, deadline);
        // Only the deadline while the query waits for its write, so the task
        // does not spin.
        assert_eq!(queue.answer_time(quiet), Some(deadline));
        let later = Instant::now() + Duration::from_secs(10);
        queue.check_answers(later, quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.background.clear();
        queue.check_answers(later, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_waiter_gets_the_open_queries_at_its_deadline() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("PSIMAXSWM ?"), Instant::now());
        // Queries not written yet, so the wait does not end.
        queue.add(["SI?", "PSIMAXSWM ?"]);
        let mut waiting = waiter_until(&mut queue, start + ms(3000));
        queue.check_answers(start + quiet, quiet, None);
        assert!(waiting.try_recv().is_err());
        // A list without its end line.
        queue.written(Cow::Borrowed("OPSMLALL ?"), start + ms(2100));
        queue.answer_line("OPSMLALL MOV011Stereo", start + ms(2200));
        assert_eq!(queue.answer_time(quiet), Some(start + ms(3000)));
        queue.check_answers(start + ms(2999), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.check_answers(start + ms(3000), quiet, None);
        let open = ["PSIMAXSWM ?", "OPSMLALL ?", "SI?"].map(Cow::Borrowed);
        assert_eq!(
            waiting.try_recv().unwrap().unwrap(),
            SyncResult::TimedOut(open.to_vec())
        );
        // The queries stay open and wait for their write.
        assert!(!queue.answers.is_idle());
        assert_eq!(queue.background.len(), 2);
        assert!(queue.waiters.is_empty());
    }

    /// A caller that asks these queries and waits for them only, until
    /// `deadline`.
    fn asked_waiter(
        queue: &mut Queue,
        queries: &[&'static str],
        deadline: Instant,
    ) -> oneshot::Receiver<Result<SyncResult, Error>> {
        asked_waiter_apart(queue, queries, deadline).1
    }

    /// A reply whose quiet misses nobody reads.
    fn ask_reply(
        waited: oneshot::Sender<Vec<Cow<'static, str>>>,
        done: oneshot::Sender<Result<SyncResult, Error>>,
    ) -> AskReply {
        let (quiet_missed, _) = oneshot::channel();
        AskReply {
            waited,
            quiet_missed,
            done,
        }
    }

    /// The queries as texts that the caller named.
    fn named_texts(queries: &[&'static str]) -> AskTexts {
        let mut texts = AskTexts::default();
        for query in queries {
            texts.push(Cow::Borrowed(*query), true);
        }
        texts
    }

    /// A queue where `PSDYNVOL ?` was written, then asked with a wait until
    /// `deadline`. The first copy is missed at `start` plus 2 s, while the
    /// second copy waits for its write. The second copy is then written at
    /// `start` plus 2.1 s.
    fn missed_and_written_copy(
        start: Instant,
        deadline: Instant,
    ) -> (Queue, oneshot::Receiver<Result<SyncResult, Error>>) {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        queue.written(Cow::Borrowed("PSDYNVOL ?"), Instant::now());
        let mut waiting = asked_waiter(&mut queue, &["PSDYNVOL ?"], deadline);
        queue.check_answers(start + quiet, quiet, None);
        assert!(waiting.try_recv().is_err());
        let query = queue.background.pop_front().unwrap();
        queue.written(query, start + Duration::from_millis(2100));
        (queue, waiting)
    }

    #[tokio::test(start_paused = true)]
    async fn a_refresh_wait_asks_the_refresh_then_the_kept_then_the_extra_queries() {
        let queries = test_queries(Brand::Denon, Some(3), "");
        let all = queries.all();
        assert!(has(&all, "MU?"));
        let mut queue = denon_queue(&["XA ?"]);
        let _kept = asked_waiter(
            &mut queue,
            &["XB ?"],
            Instant::now() + Duration::from_secs(9),
        );
        queue.own.push("MU?");
        queue.start_missed.push(Cow::Borrowed("MS?"));
        let mut filter = DuplicateFilter::new();
        let line = "INFSIGRES I 4K";
        assert!(filter.accept(line));
        assert!(!filter.accept(line));
        let (waited, mut waited_list) = oneshot::channel();
        let (done, _waiting) = oneshot::channel();
        let request = Request::RefreshWait {
            extra: named_texts(&["MU?", "XC ?"]),
            mode: SoundModeUse::of(None),
            reply: ask_reply(waited, done),
            deadline: Instant::now() + Duration::from_secs(9),
        };
        queue.handle(&mut filter, queries, request);
        // All answers are shown again.
        assert!(filter.accept(line));
        // The query that waits only for its write is dropped.
        let mut expected: Vec<_> = all.iter().cloned().collect();
        expected.extend(["XB ?", "XC ?"].map(Cow::Borrowed));
        assert_eq!(queue.background, expected);
        assert_eq!(queue.own, Vec::<&str>::new());
        assert_eq!(queue.start_missed, Vec::<Cow<'static, str>>::new());
        let asked = queue.waiters[1].asked.as_ref().unwrap();
        let mut once: Vec<_> = all.iter().cloned().collect();
        once.push(Cow::Borrowed("XC ?"));
        assert_eq!(asked.remaining, once);
        // The caller gets the same list when the wait begins.
        assert_eq!(waited_list.try_recv().unwrap(), once);
    }

    /// The queries that a refresh wait with `extra` waits for, while the
    /// sound mode is `mode`.
    fn refresh_waited(extra: AskTexts, mode: Option<&str>) -> Vec<Cow<'static, str>> {
        refresh_waited_with(test_queries(Brand::Denon, Some(3), ""), extra, mode)
    }

    /// As [`refresh_waited`], with `queries`.
    fn refresh_waited_with(
        queries: Queries,
        extra: AskTexts,
        mode: Option<&str>,
    ) -> Vec<Cow<'static, str>> {
        let mut queue = denon_queue(&[]);
        let (waited, mut waited_list) = oneshot::channel();
        let (done, _waiting) = oneshot::channel();
        let request = Request::RefreshWait {
            extra,
            mode: SoundModeUse::of(mode),
            reply: ask_reply(waited, done),
            deadline: Instant::now() + Duration::from_secs(9),
        };
        queue.handle(&mut DuplicateFilter::new(), queries, request);
        waited_list.try_recv().unwrap()
    }

    /// The result of a probe wait, see [`OrderOutcome`].
    type Outcome = Arc<std::sync::Mutex<OrderOutcome>>;

    /// A queue with a probe wait for `MU?`, `PSDEL ?` and `ZM?`, and the
    /// result of its order proof.
    fn probe_queue() -> (Queue, Outcome, oneshot::Receiver<Result<SyncResult, Error>>) {
        let mut queue = denon_queue(&[]);
        let (outcome, waiting) = probe_wait(&mut queue);
        (queue, outcome, waiting)
    }

    /// Adds the probe wait of [`probe_queue`] to `queue`.
    fn probe_wait(queue: &mut Queue) -> (Outcome, oneshot::Receiver<Result<SyncResult, Error>>) {
        probe_wait_for(queue, &["MU?", "PSDEL ?", "ZM?"])
    }

    /// Adds a probe wait for `asked` to `queue`. The last query proves the
    /// order.
    fn probe_wait_for(
        queue: &mut Queue,
        asked: &[&'static str],
    ) -> (Outcome, oneshot::Receiver<Result<SyncResult, Error>>) {
        let queries = test_queries(Brand::Denon, Some(3), "");
        let mut texts = named_texts(asked);
        let outcome = Outcome::default();
        texts.order_proof = Some(outcome.clone());
        let (waited, _waited_list) = oneshot::channel();
        let (done, waiting) = oneshot::channel();
        let request = Request::AskWait {
            texts,
            mode: SoundModeUse::of(None),
            reply: ask_reply(waited, done),
            deadline: Instant::now() + Duration::from_secs(9),
        };
        queue.handle(&mut DuplicateFilter::new(), queries, request);
        (outcome, waiting)
    }

    /// Notes a write of each query at `now`.
    fn write_all(queue: &mut Queue, queries: &[&'static str], now: Instant) {
        for query in queries {
            queue.written(Cow::Borrowed(query), now);
        }
    }

    /// True if the order proof holds.
    fn proven(outcome: &Outcome) -> bool {
        outcome.lock().unwrap().proven
    }

    #[tokio::test(start_paused = true)]
    async fn the_order_is_proven_when_the_last_query_is_written_last_and_answered() {
        let (mut queue, outcome, _waiting) = probe_queue();
        let now = Instant::now();
        write_all(&mut queue, &["MU?", "PSDEL ?", "ZM?"], now);
        queue.answer_line("MUOFF", now);
        assert!(!proven(&outcome));
        queue.answer_line("ZMON", now);
        assert!(proven(&outcome));
        assert_eq!(outcome.lock().unwrap().late, [""; 0]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_sent_by_the_receiver_does_not_break_the_order_proof() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let (mut queue, outcome, _waiting) = probe_queue();
        let now = Instant::now();
        write_all(&mut queue, &["MU?", "PSDEL ?", "ZM?"], now);
        // A query of a signal check, written after the last asked query.
        queue.written(Cow::Borrowed("SI?"), now + ms(100));
        // The receiver is slow and sends the source by itself: the asked
        // queries look passed.
        queue.answer_line("SIGAME", now + ms(2500));
        queue.answer_line("MUOFF", now + ms(2600));
        queue.check_answers(now + ms(2800), quiet, None);
        assert_eq!(queue.answers.open().collect::<Vec<_>>(), ["PSDEL ?", "ZM?"]);
        queue.answer_line("ZMON", now + ms(2900));
        assert!(proven(&outcome));
    }

    #[tokio::test(start_paused = true)]
    async fn the_order_is_not_proven_when_the_last_query_is_written_early() {
        // A refresh puts `ZM?` first.
        let (mut queue, outcome, _waiting) = probe_queue();
        let now = Instant::now();
        queue.written(Cow::Borrowed("ZM?"), now);
        queue.answer_line("ZMON", now);
        queue.written(Cow::Borrowed("MU?"), now);
        queue.written(Cow::Borrowed("PSDEL ?"), now);
        assert!(!proven(&outcome));
        // An answer of another client before the write does not count.
        let (mut queue, outcome, _waiting) = probe_queue();
        queue.answer_line("ZMON", now);
        queue.written(Cow::Borrowed("MU?"), now);
        queue.written(Cow::Borrowed("PSDEL ?"), now);
        queue.written(Cow::Borrowed("ZM?"), now);
        assert!(!proven(&outcome));
    }

    #[tokio::test(start_paused = true)]
    async fn the_order_is_not_proven_while_an_older_write_of_the_last_query_is_open() {
        let (mut queue, outcome, _waiting) = probe_queue();
        let now = Instant::now();
        // A refresh wrote `ZM?` before; its answer is late.
        write_all(&mut queue, &["ZM?", "MU?", "PSDEL ?", "ZM?"], now);
        queue.answer_line("ZMON", now);
        assert!(!proven(&outcome));
    }

    #[tokio::test(start_paused = true)]
    async fn queries_written_again_after_the_last_are_late() {
        let (mut queue, outcome, _waiting) = probe_queue();
        let now = Instant::now();
        write_all(&mut queue, &["MU?", "PSDEL ?", "ZM?", "MU?"], now);
        queue.answer_line("ZMON", now);
        queue.written(Cow::Borrowed("MU?"), now);
        queue.written(Cow::Borrowed("PSDEL ?"), now);
        let outcome = outcome.lock().unwrap();
        assert!(outcome.proven);
        assert_eq!(outcome.late, ["MU?", "PSDEL ?"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_new_write_of_the_last_query_after_the_proof_changes_nothing() {
        let (mut queue, outcome, _waiting) = probe_queue();
        let now = Instant::now();
        write_all(&mut queue, &["MU?", "PSDEL ?", "ZM?"], now);
        queue.answer_line("ZMON", now);
        queue.written(Cow::Borrowed("MU?"), now);
        queue.written(Cow::Borrowed("ZM?"), now);
        assert!(proven(&outcome));
        assert_eq!(outcome.lock().unwrap().late, ["MU?"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_answer_to_a_missed_write_does_not_prove_the_order() {
        // The start wrote `ZM?` and got no answer.
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("ZM?"), start);
        let later = start + Duration::from_secs(10);
        queue.check_answers(later, Duration::from_secs(1), None);
        assert_eq!(queue.start_missed, ["ZM?"]);
        let (outcome, _waiting) = probe_wait(&mut queue);
        write_all(&mut queue, &["MU?", "PSDEL ?", "ZM?"], later);
        queue.answer_line("ZMON", later);
        assert!(!proven(&outcome));
    }

    #[tokio::test(start_paused = true)]
    async fn a_new_write_of_the_last_query_while_it_waits_ends_the_proof() {
        let (mut queue, outcome, _waiting) = probe_queue();
        let now = Instant::now();
        write_all(&mut queue, &["MU?", "PSDEL ?", "ZM?", "MU?"], now);
        assert_eq!(outcome.lock().unwrap().late, ["MU?"]);
        // The first `ZM?` still waits for its answer, so the answer can be
        // for either write.
        queue.written(Cow::Borrowed("ZM?"), now);
        queue.answer_line("ZMON", now);
        let outcome = outcome.lock().unwrap();
        assert!(!outcome.proven);
        assert_eq!(outcome.late, [""; 0]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_wait_skips_group_queries_that_the_sound_mode_does_not_answer() {
        let mut extra = AskTexts::default();
        for query in ["PSRSZ ?", "PSCEW ?", "PSCES ?"] {
            extra.push(Cow::Borrowed(query), false);
        }
        let has = |list: &[Cow<'static, str>], text: &str| list.iter().any(|q| q == text);
        // Stereo does not use room size or center width.
        let waited = refresh_waited(extra, Some("STEREO"));
        assert!(!has(&waited, "PSRSZ ?"));
        assert!(!has(&waited, "PSCEW ?"));
        assert!(has(&waited, "PSCES ?"));
        assert!(has(&waited, "MU?"));
        // Rock Arena uses room size.
        let mut extra = AskTexts::default();
        extra.push(Cow::Borrowed("PSRSZ ?"), false);
        assert!(has(&refresh_waited(extra, Some("ROCK ARENA")), "PSRSZ ?"));
        // A sound mode that is not known waits for all.
        let mut extra = AskTexts::default();
        extra.push(Cow::Borrowed("PSRSZ ?"), false);
        assert!(has(&refresh_waited(extra, None), "PSRSZ ?"));
        // A named query is waited for in every sound mode, also when a group
        // asked it first.
        let mut extra = AskTexts::default();
        extra.push(Cow::Borrowed("PSRSZ ?"), false);
        extra.push(Cow::Borrowed("PSRSZ ?"), true);
        let waited = refresh_waited(extra, Some("STEREO"));
        assert_eq!(waited.iter().filter(|q| *q == "PSRSZ ?").count(), 1);
        // Also when the group asks it after the named copy.
        let mut extra = AskTexts::default();
        extra.push(Cow::Borrowed("PSRSZ ?"), true);
        extra.push(Cow::Borrowed("PSRSZ ?"), false);
        let waited = refresh_waited(extra, Some("STEREO"));
        assert_eq!(waited.iter().filter(|q| *q == "PSRSZ ?").count(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn an_asked_wait_skips_only_group_queries() {
        let mut queue = denon_queue(&[]);
        let (waited, mut waited_list) = oneshot::channel();
        let (done, _waiting) = oneshot::channel();
        let mut texts = named_texts(&["PSRSZ ?"]);
        texts.push(Cow::Borrowed("PSCEW ?"), false);
        queue.ask_and_wait(
            &mut DuplicateFilter::new(),
            texts,
            SoundModeUse::of(Some("MCH STEREO")),
            ask_reply(waited, done),
            Instant::now() + Duration::from_secs(9),
        );
        // Both are asked, only the named one is waited for.
        assert_eq!(queue.background, ["PSRSZ ?", "PSCEW ?"]);
        assert_eq!(waited_list.try_recv().unwrap(), ["PSRSZ ?"]);
    }

    #[tokio::test(start_paused = true)]
    async fn an_asked_wait_ends_when_its_queries_are_answered() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&["MV?"]);
        let start = Instant::now();
        let mut waiting = asked_waiter(&mut queue, &["TR?", "MU?", "TR?"], start + ms(9000));
        let mut all = waiter(&mut queue);
        // Each query is asked once.
        assert_eq!(queue.background, ["MV?", "TR?", "MU?"]);
        write_next(&mut queue);
        write_next(&mut queue);
        write_next(&mut queue);
        queue.add(["SI?"]);
        queue.answer_line("TR3 ON", start + ms(100));
        queue.answer_line("MUOFF", start + ms(200));
        // Later lines of an answer can follow.
        queue.answer_line("TR1 OFF", start + ms(300));
        assert_eq!(queue.answer_time(quiet), Some(start + ms(600)));
        queue.check_answers(start + ms(599), quiet, None);
        assert!(waiting.try_recv().is_err());
        // `MV?` is open and `SI?` waits for its write: they do not matter.
        queue.check_answers(start + ms(600), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
        assert!(all.try_recv().is_err());
        assert_eq!(queue.waiters.len(), 1);
    }

    #[tokio::test(start_paused = true)]
    async fn an_asked_wait_gets_only_its_own_misses() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("PSDYNVOL ?"), Instant::now());
        let mut waiting =
            asked_waiter(&mut queue, &["PSIMAXSWM ?", "OPSMLALL ?"], start + ms(9000));
        write_next(&mut queue);
        write_next(&mut queue);
        // A list waits for its end line.
        queue.answer_line("OPSMLALL MOV011Stereo", start + ms(100));
        queue.check_answers(start + ms(1000), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.answer_line("OPSMLALL END", start + ms(1100));
        // The list passed `PSIMAXSWM ?`: it counts as not answered the quiet
        // time after its write.
        queue.check_answers(start + ms(1999), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.check_answers(start + quiet, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&["PSIMAXSWM ?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn an_asked_wait_gets_its_open_queries_at_its_deadline() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&["MV?"]);
        let start = Instant::now();
        let mut waiting = asked_waiter(&mut queue, &["SI?", "MU?"], start + ms(1000));
        write_next(&mut queue);
        write_next(&mut queue);
        queue.answer_line("SIGAME", start + ms(100));
        assert_eq!(queue.answer_time(quiet), Some(start + ms(1000)));
        queue.check_answers(start + ms(1000), quiet, None);
        let open = SyncResult::TimedOut(vec![Cow::Borrowed("MU?")]);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), open);
    }

    #[tokio::test(start_paused = true)]
    async fn an_answered_query_asked_again_does_not_keep_an_asked_wait_going() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        let mut waiting = asked_waiter(&mut queue, &["SSINFSIGRES ?"], start + ms(9000));
        write_next(&mut queue);
        queue.answer_line("SSINFSIGRESI 1080p", start + ms(100));
        // The connection asks it again by itself, for example after a hint.
        queue.add_own(["SSINFSIGRES ?"]);
        queue.check_answers(start + ms(400), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn lines_of_another_client_do_not_keep_an_asked_wait_going() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        let mut waiting = asked_waiter(&mut queue, &["MV?"], start + ms(9000));
        write_next(&mut queue);
        queue.answer_line("MV50", start);
        // A volume ramp of another client: only the first line after the answer
        // is close enough.
        queue.answer_line("MV51", start + ms(200));
        queue.answer_line("MV52", start + ms(400));
        assert_eq!(queue.answer_time(quiet), Some(start + ms(500)));
        queue.check_answers(start + ms(499), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.check_answers(start + ms(500), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
        assert_eq!(queue.answer_time(quiet), None);
    }

    #[tokio::test(start_paused = true)]
    async fn an_open_query_asked_again_waits_for_both_answers() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("SI?"), Instant::now());
        let mut waiting = asked_waiter(&mut queue, &["SI?"], start + ms(9000));
        queue.answer_line("SIGAME", start + ms(100));
        queue.check_answers(start + ms(400), quiet, None);
        assert!(waiting.try_recv().is_err());
        write_next(&mut queue);
        queue.answer_line("SIGAME", start + ms(500));
        queue.check_answers(start + ms(800), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_missed_copy_answered_later_is_not_reported() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let start = Instant::now();
        let (mut queue, mut waiting) = missed_and_written_copy(start, start + ms(9000));
        queue.answer_line("PSDYNVOL MED", start + ms(2100));
        queue.check_answers(start + ms(2400), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
        assert!(queue.answers.is_idle());
    }

    #[tokio::test(start_paused = true)]
    async fn an_asked_wait_for_a_query_that_is_not_written_has_only_its_deadline() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let deadline = Instant::now() + Duration::from_secs(3600);
        let mut waiting = asked_waiter(&mut queue, &["SI?"], deadline);
        // Nothing else to check, so the task does not spin.
        assert_eq!(queue.answer_time(quiet), Some(deadline));
        queue.check_answers(Instant::now() + Duration::from_secs(10), quiet, None);
        assert!(waiting.try_recv().is_err());
    }

    #[tokio::test(start_paused = true)]
    async fn a_line_of_a_longer_known_query_does_not_answer_an_asked_wait() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        let mut waiting = asked_waiter(&mut queue, &["MS?"], start + ms(9000));
        write_next(&mut queue);
        queue.answer_line("MSQUICK0", start + ms(100));
        queue.check_answers(start + ms(500), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.answer_line("MSDOLBY ATMOS", start + ms(600));
        queue.check_answers(start + ms(899), quiet, None);
        assert!(waiting.try_recv().is_err());
        queue.check_answers(start + ms(900), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn an_asked_wait_gives_a_query_missed_twice_once() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let start = Instant::now();
        let (mut queue, mut waiting) = missed_and_written_copy(start, start + ms(9000));
        queue.check_answers(start + ms(4100), quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&["PSDYNVOL ?"]));
    }

    #[tokio::test(start_paused = true)]
    async fn an_asked_wait_gives_a_missed_and_an_open_copy_once_at_its_deadline() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let start = Instant::now();
        let (mut queue, mut waiting) = missed_and_written_copy(start, start + ms(3000));
        queue.check_answers(start + ms(3000), quiet, None);
        let open = SyncResult::TimedOut(vec![Cow::Borrowed("PSDYNVOL ?")]);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), open);
    }

    #[tokio::test(start_paused = true)]
    async fn a_dropped_asked_wait_is_removed() {
        let ms = Duration::from_millis;
        let quiet = ms(2000);
        let mut queue = denon_queue(&["MV?"]);
        let start = Instant::now();
        drop(asked_waiter(&mut queue, &["MU?"], start + ms(9000)));
        // Another query gets no answer. The query of the wait is not written
        // yet, so the wait ends only because its caller is gone.
        write_next(&mut queue);
        assert_eq!(queue.background, ["MU?"]);
        queue.check_answers(start + ms(2100), quiet, None);
        assert!(queue.waiters.is_empty());
    }

    #[tokio::test(start_paused = true)]
    async fn a_refresh_keeps_the_raw_queries_of_an_asked_wait() {
        let mut queue = denon_queue(&["MV?"]);
        let deadline = Instant::now() + Duration::from_secs(3600);
        let _waiting = asked_waiter(&mut queue, &["SSQSN1 ?", "SI?"], deadline);
        queue.add(["PSXYZ ?"]);
        queue.refresh(VecDeque::from([Cow::Borrowed("SI?"), Cow::Borrowed("MU?")]));
        assert_eq!(queue.background, ["SI?", "MU?", "SSQSN1 ?"]);
    }

    #[tokio::test(start_paused = true)]
    async fn a_query_without_text_is_asked_but_not_given() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        let mut waiting = asked_waiter(&mut queue, &["?"], start + quiet * 9);
        assert_eq!(queue.background, ["?"]);
        write_next(&mut queue);
        assert!(queue.answers.is_idle());
        queue.check_answers(start + quiet, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn the_wait_of_the_start_gets_the_queries_missed_before_it() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("PSIMAXSWM ?"), Instant::now());
        queue.check_answers(start + quiet, quiet, None);
        let mut other = waiter(&mut queue);
        let mut waiting = start_waiter(&mut queue);
        // Missed while the start waits: given to the waiters, not kept for a
        // later start.
        queue.written(Cow::Borrowed("SSQS ?"), Instant::now());
        queue.check_answers(start + quiet * 2, quiet, None);
        assert_eq!(other.try_recv().unwrap().unwrap(), done(&["SSQS ?"]));
        assert_eq!(
            waiting.try_recv().unwrap().unwrap(),
            done(&["PSIMAXSWM ?", "SSQS ?"])
        );
        // A second wait of the start does not get them again.
        let mut again = start_waiter(&mut queue);
        queue.check_answers(start + quiet * 2, quiet, None);
        assert_eq!(again.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn a_late_answer_removes_the_query_from_the_misses() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&["MV?"]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("PSIMAXSWM ?"), Instant::now());
        queue.written(Cow::Borrowed("MS?"), Instant::now());
        // Missed before the wait of the start.
        queue.check_answers(start + quiet, quiet, None);
        queue.answer_line("PSIMAXSWM AUTO", start + quiet);
        // A line of a longer known query is not the late answer of `MS?`.
        queue.answer_line("MSQUICK0", start + quiet);
        assert_eq!(queue.start_missed, ["MS?"]);
        // Nor is the answer of a longer raw query, also its later lines.
        queue.written(Cow::Borrowed("MSXYZ ?"), Instant::now());
        queue.answer_line("MSXYZ 1", start + quiet);
        queue.answer_line("MSXYZ 2", start + quiet);
        assert_eq!(queue.start_missed, ["MS?"]);
        // Two missed queries where one starts the other: the line of the
        // longer one does not answer the shorter one.
        queue.written(Cow::Borrowed("MSABC ?"), Instant::now());
        queue.check_answers(start + quiet * 2, quiet, None);
        assert_eq!(
            queue.answer_line("MSABC 1", start + quiet * 2),
            AnswerLine::Other
        );
        // Also not by its later lines, also after a check.
        queue.check_answers(start + quiet * 2, quiet, None);
        queue.answer_line("MSABC 2", start + quiet * 2);
        assert_eq!(queue.start_missed, ["MS?"]);
        // The longest answer prefix wins, not the longest query text.
        queue.written(Cow::Borrowed("MSX   ?"), Instant::now());
        queue.written(Cow::Borrowed("MSXY?"), Instant::now());
        queue.check_answers(start + quiet * 3, quiet, None);
        queue.answer_line("MSXY 1", start + quiet * 3);
        assert_eq!(queue.start_missed, ["MS?", "MSX   ?"]);
        // Missed while a caller waits: `MV?` still waits, so the wait goes on.
        let mut waiting = waiter(&mut queue);
        queue.written(Cow::Borrowed("PSDYNEQ ?"), Instant::now());
        queue.check_answers(start + quiet * 5, quiet, None);
        assert_eq!(queue.waiters[0].missed, ["PSDYNEQ ?"]);
        assert!(waiting.try_recv().is_err());
        queue.answer_line("PSDYNEQ ON", start + quiet * 5);
        write_next(&mut queue);
        queue.answer_line("MV50", start + quiet * 5);
        queue.check_answers(start + quiet * 6, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
        let mut start_wait = start_waiter(&mut queue);
        queue.check_answers(start + quiet * 6, quiet, None);
        assert_eq!(
            start_wait.try_recv().unwrap().unwrap(),
            done(&["MS?", "MSX   ?"])
        );
    }

    #[tokio::test(start_paused = true)]
    async fn the_longest_late_answer_counts_over_all_lists() {
        let mut queue = denon_queue(&[]);
        let _waiting = waiter(&mut queue);
        queue.start_missed.push(Cow::Borrowed("MS?"));
        queue.waiters[0].missed.push(Cow::Borrowed("MSXYZ ?"));
        assert_eq!(
            queue.answer_line("MSXYZ 1", Instant::now()),
            AnswerLine::Other
        );
        assert_eq!(queue.start_missed, ["MS?"]);
        assert_eq!(queue.waiters[0].missed, Vec::<Cow<'static, str>>::new());
        // A late line of a signal check query resets its misses.
        queue.check_misses[2] = SIGNAL_CHECK_MISSES;
        queue.start_missed.push(Cow::Borrowed(SIGNAL_CHECK[2].0));
        assert_eq!(
            queue.answer_line("SSINFAISFSV 480", Instant::now()),
            AnswerLine::Other
        );
        assert_eq!(queue.check_misses[2], 0);
        // A late line that also answers the open query stays an answer.
        queue.written(Cow::Borrowed("MS?"), Instant::now());
        assert_eq!(
            queue.answer_line("MSSTEREO", Instant::now()),
            AnswerLine::Answer
        );
        assert_eq!(queue.start_missed, Vec::<Cow<'static, str>>::new());
        assert!(queue.answers.is_idle());
    }

    #[tokio::test(start_paused = true)]
    async fn open_queries_expire_without_a_waiter() {
        let quiet = Duration::from_millis(2000);
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.written(Cow::Borrowed("PSIMAXSWM ?"), Instant::now());
        queue.check_answers(start + quiet, quiet, None);
        assert!(queue.answers.is_idle());
        // A caller that waits later does not get the old query.
        let mut waiting = waiter(&mut queue);
        queue.check_answers(start + quiet, quiet, None);
        assert_eq!(waiting.try_recv().unwrap().unwrap(), done(&[]));
    }

    #[tokio::test(start_paused = true)]
    async fn queue_orders_the_work() {
        let config = TelnetConfig {
            command_interval: Duration::from_millis(50),
            query_interval: Duration::from_millis(100),
            query_quiet: Duration::from_millis(50),
            ..TelnetConfig::default()
        };
        let ms = Duration::from_millis;
        let pause = ms(250);
        let mut queue = denon_queue(&["SI?"]);
        let start = Instant::now();
        // The first write is due at once.
        assert_eq!(queue.write_time(&config, pause), Some(start));
        // A line from the caller goes first. It waits for the command interval.
        queue
            .user
            .push_back(Outgoing::internal("MVUP\r".to_owned()));
        queue.last_write = Some(start);
        assert_eq!(queue.write_time(&config, pause), Some(start + ms(50)));
        // A query waits for the longer query interval.
        queue.user.clear();
        assert_eq!(queue.write_time(&config, pause), Some(start + ms(100)));
        // After a command, queries wait for the pause.
        queue.last_user_write = Some(start);
        assert_eq!(queue.write_time(&config, pause), Some(start + ms(250)));
        // If the last write is later, the interval counts from there.
        queue.last_write = Some(start + ms(400));
        assert_eq!(queue.write_time(&config, pause), Some(start + ms(500)));
        // A query waits until no line of an answer came, but not for ever.
        queue.last_busy = Some(start + ms(480));
        assert_eq!(queue.write_time(&config, pause), Some(start + ms(530)));
        queue.last_busy = Some(start + ms(1390));
        assert_eq!(queue.write_time(&config, pause), Some(start + ms(1400)));
        queue.background.clear();
        assert_eq!(queue.write_time(&config, pause), None);
        // After a power-on command, nothing is written until the hold ends.
        queue.held_until = Some(start + ms(2000));
        queue
            .user
            .push_back(Outgoing::internal("MVUP\r".to_owned()));
        assert_eq!(queue.write_time(&config, pause), Some(start + ms(2000)));
        queue.user.clear();
        queue.background.push_back(Cow::Borrowed("SI?"));
        assert_eq!(queue.write_time(&config, pause), Some(start + ms(2000)));
    }

    #[tokio::test(start_paused = true)]
    async fn huge_times_give_far_write_and_answer_times() {
        let config = TelnetConfig {
            command_interval: Duration::MAX,
            query_interval: Duration::MAX,
            query_quiet: Duration::MAX,
            ..TelnetConfig::default()
        };
        let hour = Duration::from_secs(3600);
        let mut queue = denon_queue(&["SI?"]);
        let start = Instant::now();
        queue.last_write = Some(start);
        queue.last_user_write = Some(start);
        queue.last_busy = Some(start);
        assert!(queue.write_time(&config, Duration::MAX).unwrap() > start + hour);
        queue
            .user
            .push_back(Outgoing::internal("MVUP\r".to_owned()));
        assert!(queue.write_time(&config, Duration::MAX).unwrap() > start + hour);
        queue.written(Cow::Borrowed("MU?"), Instant::now());
        assert!(queue.answer_time(Duration::MAX).unwrap() > start + hour);
        queue.check_answers(start + hour, Duration::MAX, None);
        assert!(!queue.answers.is_idle());
    }

    #[tokio::test(start_paused = true)]
    async fn a_query_after_a_quiet_time_waits_until_the_receiver_is_quiet() {
        let config = TelnetConfig {
            query_interval: Duration::from_millis(100),
            query_quiet: Duration::from_millis(50),
            ..TelnetConfig::default()
        };
        let ms = Duration::from_millis;
        let mut queue = denon_queue(&[]);
        let start = Instant::now();
        queue.last_write = Some(start);
        queue.written(Cow::Borrowed("MU?"), Instant::now());
        // Long after the last write, the answer comes and a query is added.
        // It waits for the quiet time.
        tokio::time::advance(ms(5000)).await;
        assert_eq!(
            queue.answer_line("MUOFF", start + ms(5000)),
            AnswerLine::Answer
        );
        queue.add(["SSINFSIGECI ?"]);
        assert_eq!(queue.write_time(&config, ms(0)), Some(start + ms(5050)));
        // Lines of the answer that keep coming do not hold it back longer
        // than the limit.
        queue.last_busy = Some(start + ms(5990));
        assert_eq!(queue.write_time(&config, ms(0)), Some(start + ms(6000)));
        // A query added while another waits keeps the first time.
        tokio::time::advance(ms(500)).await;
        queue.add(["SSINFSIGCOS ?"]);
        assert_eq!(queue.waiting_since, Some(start + ms(5000)));
    }

    #[tokio::test(start_paused = true)]
    async fn only_lines_of_answers_hold_a_query_back() {
        let config = TelnetConfig {
            query_interval: Duration::from_millis(50),
            query_quiet: Duration::from_millis(50),
            ..TelnetConfig::default()
        };
        let ms = Duration::from_millis;
        let mut queue = denon_queue(&["SI?"]);
        let start = Instant::now();
        queue.last_write = Some(start);
        queue.written(Cow::Borrowed("TR?"), Instant::now());
        // Lines that the receiver sends by itself do not count.
        assert_eq!(
            queue.answer_line("PSBAS 50", start + ms(40)),
            AnswerLine::Other
        );
        assert_eq!(queue.write_time(&config, ms(0)), Some(start + ms(50)));
        // An answer counts, and so does a line that belongs to it and comes soon after it.
        assert_eq!(
            queue.answer_line("TR1 ON", start + ms(60)),
            AnswerLine::Answer
        );
        assert_eq!(queue.write_time(&config, ms(0)), Some(start + ms(110)));
        assert_eq!(
            queue.answer_line("TR2 OFF", start + ms(80)),
            AnswerLine::Related
        );
        assert_eq!(queue.write_time(&config, ms(0)), Some(start + ms(130)));
        // A line that belongs to it long after it does not count.
        assert_eq!(
            queue.answer_line("TR2 ON", start + ms(500)),
            AnswerLine::Related
        );
        assert_eq!(queue.write_time(&config, ms(0)), Some(start + ms(130)));
        // A late answer counts.
        queue.written(Cow::Borrowed("CV?"), start + ms(600));
        queue.check_answers(start + ms(2600), config.answer_quiet, None);
        assert!(queue.answers.is_idle());
        queue.last_write = Some(start + ms(2600));
        assert_eq!(
            queue.answer_line("CVEND", start + ms(2700)),
            AnswerLine::Other
        );
        assert_eq!(queue.write_time(&config, ms(0)), Some(start + ms(2750)));
    }
}
