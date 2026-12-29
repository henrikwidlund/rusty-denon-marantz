//! A fake HEOS device: a TCP server that answers with what a test says.
//!
//! Addresses, ids and titles in the answers are placeholders.

#![allow(dead_code, reason = "each test file uses a part of this")]
#![allow(clippy::unwrap_used, reason = "test code")]
#![allow(
    clippy::disallowed_methods,
    reason = "the fake device writes and closes without the shared helpers"
)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use denon_marantz_heos::{Change, Heos, HeosConfig, PlayerId};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader, Lines};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::sync::broadcast;

mod closes;
mod logs;
mod tasks;
mod wait;
#[allow(unused_imports, reason = "each test file uses a part of this")]
pub(crate) use crate::local::{CLOSED_PORT, LOOPBACK, LOOPBACK_V6};
#[allow(unused_imports, reason = "each test file uses a part of this")]
pub(crate) use closes::is_plain_close_panic;
use closes::{ClientCloses, DRAIN_WAIT, client_waits_for_close};
#[allow(unused_imports, reason = "each test file uses a part of this")]
pub(crate) use logs::LogBuffer;
use tasks::TaskPanics;
#[allow(unused_imports, reason = "each test file uses a part of this")]
pub(crate) use tasks::is_task_panic;
pub(crate) use wait::{WAIT_LIMIT, wait_until};

/// Lines that an AVC-A10H sent.
pub(crate) const DATA: &str =
    include_str!("../../../denon-marantz-heos-proto/tests/data/a10h.jsonl");

/// The player in [`DATA`].
pub(crate) const PID: PlayerId = PlayerId(1_234_567);

/// The IP address of the player in [`DATA`].
pub(crate) const IP: &str = "192.168.1.20";

/// Name of the command that registers for change events.
pub(crate) const REGISTER: &str = "system/register_for_change_events";

/// Short times, so that tests are quick, and a keep-alive time that tests do
/// not reach by chance.
pub(crate) fn test_heos_config(port: u16) -> HeosConfig {
    let mut config = HeosConfig::default();
    config.port = port;
    config.connect_timeout = Duration::from_millis(500);
    config.write_timeout = Duration::from_millis(500);
    config.command_timeout = Duration::from_millis(500);
    config.slow_command_limit = Duration::from_millis(1200);
    config.busy_retry = Some(Duration::from_millis(50));
    // Above `WAIT_LIMIT`, so that a test sees a closed connection by the
    // close and not by the keep-alive.
    config.keep_alive = Duration::from_secs(30);
    config.reconnect_min = Duration::from_millis(50);
    config.reconnect_max = Duration::from_millis(200);
    config.now_playing_delay = Duration::from_millis(50);
    config
}

/// The first answer in [`DATA`] to a command, for example
/// `player/get_play_state`. "Command under process" lines are skipped.
pub(crate) fn answer(command: &str) -> String {
    answer_lines(command).pop().unwrap()
}

/// The lines from [`DATA`] up to the first answer to a command: "command
/// under process" lines, then the answer.
pub(crate) fn answer_lines(command: &str) -> Vec<String> {
    let needle = format!("\"command\": \"{command}\"");
    let mut lines = Vec::new();
    for line in DATA.lines().filter(|line| line.contains(&needle)) {
        lines.push(line.to_owned());
        if !line.contains("command under process") {
            return lines;
        }
    }
    panic!("no answer to {command}");
}

/// The answer from [`DATA`] to `get_now_playing_media` with this song. An
/// empty song gives the `AirPlay` item without text.
pub(crate) fn now_playing(song: &str) -> String {
    let needle = format!("\"song\": \"{song}\"");
    DATA.lines()
        .find(|line| line.contains("get_now_playing_media") && line.contains(&needle))
        .unwrap_or_else(|| panic!("no now playing with {song:?}"))
        .to_owned()
}

/// Counts the calls of the returned function. The first call gives 0.
pub(crate) fn counter() -> impl Fn() -> usize + Send + Sync {
    let count = AtomicUsize::new(0);
    move || count.fetch_add(1, Ordering::SeqCst)
}

/// An event line.
pub(crate) fn event(name: &str, message: &str) -> String {
    format!(r#"{{"heos": {{"command": "event/{name}", "message": "{message}"}}}}"#)
}

/// A success answer that repeats the arguments of the command line in its
/// message, as the device does.
pub(crate) fn echo(line: &str) -> String {
    let message = line.split_once('?').map_or("", |(_, arguments)| arguments);
    format!(
        r#"{{"heos": {{"command": "{}", "result": "success", "message": "{message}"}}}}"#,
        name(line)
    )
}

/// A "command under process" answer.
pub(crate) fn under_process(command: &str) -> String {
    format!(
        r#"{{"heos": {{"command": "{command}", "result": "success", "message": "command under process"}}}}"#
    )
}

/// A failed answer.
pub(crate) fn failure(command: &str, message: &str) -> String {
    format!(r#"{{"heos": {{"command": "{command}", "result": "fail", "message": "{message}"}}}}"#)
}

/// Command name of a command line, for example `player/get_play_state`.
pub(crate) fn name(line: &str) -> &str {
    let path = line.strip_prefix("heos://").unwrap_or(line);
    path.split_once('?').map_or(path, |(name, _)| name)
}

/// What the fake device does with a command.
pub(crate) enum Reply {
    /// Send these lines.
    Lines(Vec<String>),
    /// Send these lines, with a pause before each one.
    Paced(Duration, Vec<String>),
    /// Never answer.
    Hang,
}

/// The answer from [`DATA`] to every command.
pub(crate) fn from_data(line: &str) -> Reply {
    Reply::Lines(answer_lines(name(line)))
}

/// Registers for change events that the fake refuses.
#[derive(Default)]
struct Refusals {
    /// How many registers in a row are refused.
    count: AtomicUsize,
    /// Wait before the refusal is sent.
    delay: Mutex<Duration>,
}

pub(crate) struct Fake {
    pub(crate) port: u16,
    seen: Arc<Mutex<Vec<String>>>,
    connections: Arc<AtomicUsize>,
    closed: Arc<AtomicUsize>,
    client_closes: Arc<ClientCloses>,
    panics: Arc<TaskPanics>,
    refusals: Arc<Refusals>,
    events: broadcast::Sender<String>,
    close: broadcast::Sender<()>,
}

impl Fake {
    pub(crate) async fn start(handler: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Self {
        Self::start_on(LOOPBACK, handler).await
    }

    /// Like [`Fake::start`], on the address `bind`.
    pub(crate) async fn start_on(
        bind: &str,
        handler: impl Fn(&str) -> Reply + Send + Sync + 'static,
    ) -> Self {
        let listener = crate::local::listener(bind).await;
        let port = listener.local_addr().unwrap().port();
        let fake = Self {
            port,
            seen: Arc::default(),
            connections: Arc::default(),
            closed: Arc::default(),
            client_closes: Arc::default(),
            panics: Arc::default(),
            refusals: Arc::default(),
            events: broadcast::Sender::new(64),
            close: broadcast::Sender::new(4),
        };
        let handler = Arc::new(handler);
        let (seen, connections, closed, client_closes, refusals) = (
            fake.seen.clone(),
            fake.connections.clone(),
            fake.closed.clone(),
            fake.client_closes.clone(),
            fake.refusals.clone(),
        );
        let (events, close) = (fake.events.clone(), fake.close.clone());
        let panics = fake.panics.clone();
        fake.panics.spawn(async move {
            while let Ok((socket, _)) = listener.accept().await {
                connections.fetch_add(1, Ordering::SeqCst);
                let served = serve(
                    socket,
                    handler.clone(),
                    seen.clone(),
                    refusals.clone(),
                    events.clone(),
                    close.subscribe(),
                    client_closes.clone(),
                );
                let closed = closed.clone();
                panics.spawn(async move {
                    served.await;
                    closed.fetch_add(1, Ordering::SeqCst);
                });
            }
        });
        fake
    }

    /// Command lines that were received, without `\r\n`.
    pub(crate) fn seen(&self) -> Vec<String> {
        self.seen.lock().unwrap().clone()
    }

    /// How many command lines with this command name were received.
    pub(crate) fn count(&self, command: &str) -> usize {
        self.seen
            .lock()
            .unwrap()
            .iter()
            .filter(|line| name(line) == command)
            .count()
    }

    /// How many connections were opened.
    pub(crate) fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    /// How many connections were closed. A close by [`Self::close_all`]
    /// counts when [`close_gracefully`] ends, a close by the client when
    /// [`client_waits_for_close`] ends. A failed read or write counts too.
    pub(crate) fn closed(&self) -> usize {
        self.closed.load(Ordering::SeqCst)
    }

    /// How many connections the client closed gracefully, see
    /// [`client_waits_for_close`].
    pub(crate) fn graceful(&self) -> usize {
        self.client_closes.graceful()
    }

    /// Waits until the client has closed `count` connections, and fails if
    /// one of these closes was not graceful, see
    /// [`ClientCloses::assert_closes`].
    pub(crate) async fn assert_closes(&self, count: usize) {
        self.client_closes.assert_closes(count, &self.panics).await;
    }

    /// Lets the client close connections without a graceful close.
    pub(crate) fn allow_plain_close(&self) {
        self.client_closes.allow_plain();
    }

    /// Sends a line on every connection that registered for events.
    pub(crate) fn push(&self, line: String) {
        self.events.send(line).unwrap();
    }

    /// Refuses the next `count` registers for change events.
    pub(crate) fn refuse_registers(&self, count: usize) {
        self.refusals.count.store(count, Ordering::SeqCst);
    }

    /// Waits this long before each refusal of a register.
    pub(crate) fn delay_refusals(&self, delay: Duration) {
        *self.refusals.delay.lock().unwrap() = delay;
    }

    /// Closes all open connections, see [`close_gracefully`].
    pub(crate) fn close_all(&self) {
        let _ = self.close.send(());
    }
}

/// A [`Fake`] checks the task panics and the closes when it is dropped.
impl Drop for Fake {
    fn drop(&mut self) {
        self.panics.check();
        self.client_closes.check();
    }
}

async fn serve(
    socket: TcpStream,
    handler: Arc<dyn Fn(&str) -> Reply + Send + Sync>,
    seen: Arc<Mutex<Vec<String>>>,
    refusals: Arc<Refusals>,
    events: broadcast::Sender<String>,
    mut close: broadcast::Receiver<()>,
    client_closes: Arc<ClientCloses>,
) {
    let (read, mut write) = socket.into_split();
    let mut lines = BufReader::new(read).lines();
    let mut registered: Option<broadcast::Receiver<String>> = None;
    loop {
        let event = async {
            match registered.as_mut() {
                Some(receiver) => receiver.recv().await.ok(),
                None => std::future::pending().await,
            }
        };
        let mut register = false;
        let mut pause = Duration::ZERO;
        let out = tokio::select! {
            _ = close.recv() => {
                close_gracefully(write, lines, &seen).await;
                return;
            }
            line = lines.next_line() => {
                let Ok(Some(line)) = line else {
                    client_closes.add(matches!(line, Ok(None)) && client_waits_for_close(&mut write, b"\r\n").await);
                    return;
                };
                let line = record(&seen, &line);
                if name(&line) == REGISTER {
                    let refused = refusals
                        .count
                        .try_update(Ordering::SeqCst, Ordering::SeqCst, |left| left.checked_sub(1))
                        .is_ok();
                    if refused {
                        pause = *refusals.delay.lock().unwrap();
                        vec![failure(name(&line), "eid=12&text=System error&syserrno=-9")]
                    } else {
                        register = true;
                        vec![answer(name(&line))]
                    }
                } else {
                    match handler(&line) {
                        Reply::Lines(lines) => lines,
                        Reply::Paced(wait, lines) => {
                            pause = wait;
                            lines
                        }
                        Reply::Hang => Vec::new(),
                    }
                }
            }
            Some(line) = event => vec![line],
        };
        if register {
            registered = Some(events.subscribe());
        }
        for line in out {
            tokio::time::sleep(pause).await;
            if write
                .write_all(format!("{line}\r\n").as_bytes())
                .await
                .is_err()
            {
                client_closes.add(false);
                return;
            }
        }
    }
}

/// Adds a received command line to `seen`, without `\r`, and returns it.
fn record(seen: &Mutex<Vec<String>>, line: &str) -> String {
    let line = line.trim_end_matches('\r').to_owned();
    seen.lock().unwrap().push(line.clone());
    line
}

/// Closes like a device does: the end of the stream comes after the data
/// that was sent. A socket that is dropped with unread data sends a reset,
/// and on some systems the client then loses data it has not read yet. So
/// this reads and records what the client still sends, until the client
/// closes or [`DRAIN_WAIT`] passes.
async fn close_gracefully(
    mut write: OwnedWriteHalf,
    mut lines: Lines<BufReader<OwnedReadHalf>>,
    seen: &Mutex<Vec<String>>,
) {
    let _ = tokio::time::timeout(DRAIN_WAIT, async {
        if write.shutdown().await.is_err() {
            return;
        }
        while let Ok(Some(line)) = lines.next_line().await {
            record(seen, &line);
        }
    })
    .await;
}

/// Connects to the fake device with [`test_heos_config`].
pub(crate) async fn connect(fake: &Fake) -> Heos {
    connect_with(test_heos_config(fake.port)).await
}

/// Connects to the fake device at the port of `config`.
pub(crate) async fn connect_with(config: HeosConfig) -> Heos {
    Heos::connect_with("127.0.0.1", config).await.unwrap()
}

/// Waits for the next change. Fails the test after [`WAIT_LIMIT`].
pub(crate) async fn next_change(changes: &mut broadcast::Receiver<Change>) -> Change {
    tokio::time::timeout(WAIT_LIMIT, changes.recv())
        .await
        .expect("no change")
        .unwrap()
}

/// Waits until the fake has seen `count` registers for change events.
/// Connect does not wait for the event connection, so call this before a
/// test changes what the fake does with a register.
pub(crate) async fn wait_for_registers(fake: &Fake, count: usize) {
    wait_until("the registers", || fake.count(REGISTER) == count).await;
}
