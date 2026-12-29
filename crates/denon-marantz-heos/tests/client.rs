//! The client against a fake HEOS device.

mod common;
#[path = "common/local.rs"]
mod local;

use std::ops::Range;
use std::time::{Duration, Instant};

use common::{
    Fake, IP, LOOPBACK_V6, LogBuffer, PID, REGISTER, Reply, WAIT_LIMIT, answer, answer_lines,
    connect, connect_with, counter, echo, event, failure, from_data, name, next_change,
    now_playing, test_heos_config, under_process, wait_for_registers, wait_until,
};
use denon_marantz_heos::{
    Change, Command, ConfigRule, Error, ErrorCode, Event, Heos, HeosStatus, PlayState, PlayerId,
    PlayerState, Progress, RepeatMode,
};
use tokio::sync::broadcast;
use tokio::sync::broadcast::error::{RecvError, TryRecvError};

#[tokio::test]
async fn connect_reads_the_players_and_their_state() {
    let fake = Fake::start(from_data).await;
    let heos = connect(&fake).await;
    assert_eq!(heos.status(), HeosStatus::Connected);
    let players = heos.players();
    assert_eq!(players.len(), 1);
    let state = &players[0];
    assert_eq!(state.pid(), PID);
    assert_eq!(state.play_state, Some(PlayState::Stop));
    assert_eq!(
        state.now_playing.as_deref().map(|media| &*media.song),
        Some("Track 2.wav")
    );
    // A stopped player hides its last item.
    assert_eq!(state.current_media(), None);
    assert_eq!(heos.player_by_ip(IP.parse().unwrap()), Some(PID));
    assert_eq!(heos.player_by_ip("192.168.1.21".parse().unwrap()), None);
    let mapped = format!("::ffff:{IP}");
    assert_eq!(heos.player_by_ip(mapped.parse().unwrap()), Some(PID));
    assert_eq!(heos.player(PlayerId(1)), None);
    assert_eq!(heos.with_player(PID, PlayerState::pid), Some(PID));
    assert_eq!(heos.with_player(PlayerId(1), PlayerState::pid), None);
    let seen = fake.seen();
    assert!(seen.contains(&format!("heos://{REGISTER}?enable=on")));
    let commands: Vec<_> = seen
        .iter()
        .filter(|line| !line.contains("register"))
        .map(String::as_str)
        .collect();
    assert_eq!(
        commands,
        [
            "heos://player/get_players",
            "heos://player/get_play_state?pid=1234567",
            "heos://player/get_now_playing_media?pid=1234567",
            "heos://player/get_play_mode?pid=1234567",
        ]
    );
    assert_eq!(state.repeat, Some(RepeatMode::Off));
    assert_eq!(state.shuffle, Some(false));
    assert_eq!(fake.connections(), 2);
    heos.close().await;
}

#[tokio::test]
async fn a_drop_closes_both_connections_gracefully() {
    let fake = Fake::start(from_data).await;
    let heos = connect(&fake).await;
    drop(heos);
    fake.assert_closes(2).await;
}

#[tokio::test]
async fn a_drop_after_a_shutdown_closes_both_connections_gracefully() {
    let fake = Fake::start(from_data).await;
    let heos = connect(&fake).await;
    heos.shutdown();
    // The task is in its close when the value is dropped.
    tokio::time::sleep(Duration::from_millis(10)).await;
    drop(heos);
    fake.assert_closes(2).await;
}

#[tokio::test]
#[expect(
    clippy::disallowed_methods,
    reason = "a plain socket that connects without the shared helper"
)]
async fn a_dropped_socket_is_a_plain_close_for_the_fake() {
    let fake = Fake::start(from_data).await;
    let socket = tokio::net::TcpStream::connect(("127.0.0.1", fake.port))
        .await
        .unwrap();
    drop(socket);
    wait_until("the close", || fake.closed() == 1).await;
    assert_eq!(fake.graceful(), 0);
    let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(fake)));
    assert!(
        dropped.is_err_and(|panic| common::is_plain_close_panic(&*panic)),
        "the fake did not see the plain close"
    );
}

/// A fake with a task that panicked: its handler panics on the one command
/// that this sends.
#[expect(
    clippy::disallowed_methods,
    reason = "a plain socket that connects and writes without the shared helpers"
)]
async fn fake_with_a_panicked_task() -> Fake {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let fake = Fake::start(|_| panic!("the handler fails")).await;
    let mut socket = tokio::net::TcpStream::connect(("127.0.0.1", fake.port))
        .await
        .expect("no connection");
    socket
        .write_all(b"heos://player/get_players\r\n")
        .await
        .expect("no write");
    // The panic closes the connection without an answer.
    let mut answer = Vec::new();
    let _ = tokio::time::timeout(WAIT_LIMIT, socket.read_to_end(&mut answer))
        .await
        .expect("no close");
    assert_eq!(answer, b"");
    fake
}

#[tokio::test]
async fn a_panic_in_a_task_of_the_fake_fails_its_drop() {
    let fake = fake_with_a_panicked_task().await;
    let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(fake)));
    assert!(
        dropped.is_err_and(|panic| common::is_task_panic(&*panic)),
        "the fake did not see the panic"
    );
}

#[tokio::test]
async fn a_panic_in_a_task_of_the_fake_ends_the_wait_for_closes() {
    let fake = fake_with_a_panicked_task().await;
    // The close is never counted. A wait that runs to its limit fails with
    // another panic text.
    let waited = tokio::spawn(async move { fake.assert_closes(1).await }).await;
    assert!(
        waited.is_err_and(|error| common::is_task_panic(&*error.into_panic())),
        "the wait did not see the panic"
    );
}

#[tokio::test]
async fn events_change_the_state() {
    let fake = Fake::start(from_data).await;
    let heos = connect(&fake).await;
    let mut changes = heos.changes();
    let mut events = heos.events();
    fake.push(event("player_state_changed", "pid=1234567&state=play"));
    assert_eq!(next_change(&mut changes).await, Change::PlayState(PID));
    assert_eq!(heos.player(PID).unwrap().play_state, Some(PlayState::Play));
    fake.push(event(
        "player_now_playing_progress",
        "pid=1234567&cur_pos=3000&duration=0",
    ));
    assert_eq!(next_change(&mut changes).await, Change::Progress(PID));
    fake.push(event(
        "player_playback_error",
        "pid=1234567&error=Bad %26 worse",
    ));
    assert_eq!(
        next_change(&mut changes).await,
        Change::PlaybackError {
            pid: PID,
            error: "Bad & worse".into()
        }
    );
    // The same state again is no change. Volume events have no change.
    fake.push(event("player_state_changed", "pid=1234567&state=play"));
    fake.push(event(
        "player_volume_changed",
        "pid=1234567&level=1&mute=off",
    ));
    fake.push(event("player_state_changed", "pid=1234567&state=pause"));
    assert_eq!(next_change(&mut changes).await, Change::PlayState(PID));
    let events: Vec<_> = std::iter::from_fn(|| events.try_recv().ok()).collect();
    let state = |state| Event::PlayerStateChanged {
        pid: PID,
        state: Some(state),
    };
    assert_eq!(
        events,
        [
            state(PlayState::Play),
            Event::NowPlayingProgress {
                pid: PID,
                progress: Progress {
                    position_ms: 3000,
                    duration_ms: 0
                }
            },
            Event::PlaybackError {
                pid: PID,
                error: "Bad & worse".into()
            },
            state(PlayState::Play),
            Event::Unknown {
                name: "player_volume_changed".into(),
                message: "pid=1234567&level=1&mute=off".into()
            },
            state(PlayState::Pause),
        ]
    );
}

#[tokio::test]
async fn unknown_play_state_is_none_and_clears_the_progress() {
    let fake = Fake::start(|line| {
        if name(line) != "player/get_play_state" {
            return from_data(line);
        }
        let answer = answer("player/get_play_state").replace("state=stop", "state=unknown");
        Reply::Lines(vec![answer])
    })
    .await;
    let heos = connect(&fake).await;
    assert_eq!(heos.player(PID).unwrap().play_state, None);
    let mut changes = heos.changes();
    fake.push(event("player_state_changed", "pid=1234567&state=play"));
    fake.push(event(
        "player_now_playing_progress",
        "pid=1234567&cur_pos=3000&duration=0",
    ));
    fake.push(event("player_state_changed", "pid=1234567&state=unknown"));
    for expected in [
        Change::PlayState(PID),
        Change::Progress(PID),
        Change::PlayState(PID),
        Change::Progress(PID),
    ] {
        assert_eq!(next_change(&mut changes).await, expected);
    }
    let state = heos.player(PID).unwrap();
    assert_eq!(state.play_state, None);
    assert_eq!(state.progress, None);
    heos.close().await;
}

#[tokio::test]
async fn a_burst_of_now_playing_events_gives_one_read() {
    let fake = fake_with_two_items().await;
    let heos = connect(&fake).await;
    let mut changes = heos.changes();
    // One write, so that a slow test machine does not spread the burst.
    let burst = vec![event("player_now_playing_changed", "pid=1234567"); 5];
    fake.push(burst.join("\r\n"));
    assert_eq!(next_change(&mut changes).await, Change::NowPlaying(PID));
    let state = heos.player(PID).unwrap();
    assert_eq!(state.now_playing.unwrap().song, "Song A");
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(fake.count("player/get_now_playing_media"), 2);
}

/// Answers the first now playing read with one item and later reads with
/// another one. The player plays.
async fn fake_with_two_items() -> Fake {
    let reads = counter();
    Fake::start(move |line| {
        match name(line) {
            "player/get_now_playing_media" => {}
            "player/get_play_state" => {
                return Reply::Lines(vec![echo(
                    "heos://player/get_play_state?pid=1234567&state=play",
                )]);
            }
            _ => return from_data(line),
        }
        let song = if reads() == 0 {
            "Track 2.wav"
        } else {
            "Song A"
        };
        Reply::Lines(vec![now_playing(song)])
    })
    .await
}

const fn progress_with(position_ms: u64) -> Progress {
    Progress {
        position_ms,
        duration_ms: 413_000,
    }
}

/// The progress event for [`progress_with`].
fn progress_event(position_ms: u64) -> String {
    event(
        "player_now_playing_progress",
        &format!("pid=1234567&cur_pos={position_ms}&duration=413000"),
    )
}

#[tokio::test]
async fn the_progress_after_a_now_playing_event_is_kept() {
    let fake = fake_with_two_items().await;
    let heos = connect(&fake).await;
    let mut changes = heos.changes();
    fake.push(progress_event(215_000));
    assert_eq!(next_change(&mut changes).await, Change::Progress(PID));
    // The progress of the new item comes right after the event. One write,
    // so that on a slow test machine it still comes before the media is read.
    let lines = [
        event("player_now_playing_changed", "pid=1234567"),
        progress_event(1_000),
    ];
    fake.push(lines.join("\r\n"));
    // The event clears the progress of the old item.
    assert_eq!(next_change(&mut changes).await, Change::Progress(PID));
    assert_eq!(next_change(&mut changes).await, Change::Progress(PID));
    assert_eq!(next_change(&mut changes).await, Change::NowPlaying(PID));
    let state = heos.player(PID).unwrap();
    assert_eq!(state.now_playing.unwrap().song, "Song A");
    assert_eq!(state.progress, Some(progress_with(1_000)));
}

/// Waits until the second item of [`fake_with_two_items`] is read.
async fn wait_for_the_second_item(heos: &Heos) {
    wait_until("the song Song A", || {
        heos.player(PID)
            .and_then(|state| state.now_playing)
            .is_some_and(|now| now.song == "Song A")
    })
    .await;
}

#[tokio::test]
async fn new_media_keeps_the_progress_of_this_connection() {
    let fake = fake_with_two_items().await;
    let heos = connect(&fake).await;
    let mut changes = heos.changes();
    fake.push(progress_event(215_000));
    assert_eq!(next_change(&mut changes).await, Change::Progress(PID));
    // The players are read again, and with them what plays.
    fake.push(event("players_changed", ""));
    wait_for_the_second_item(&heos).await;
    assert_eq!(next_change(&mut changes).await, Change::NowPlaying(PID));
    assert_eq!(
        heos.player(PID).unwrap().progress,
        Some(progress_with(215_000))
    );
}

#[tokio::test]
async fn new_media_clears_the_progress_of_the_connection_before() {
    let fake = fake_with_two_items().await;
    let heos = connect(&fake).await;
    let mut changes = heos.changes();
    fake.push(progress_event(215_000));
    assert_eq!(next_change(&mut changes).await, Change::Progress(PID));
    // The new connection reads what plays.
    fake.close_all();
    wait_for_the_second_item(&heos).await;
    assert_eq!(heos.player(PID).unwrap().progress, None);
}

#[tokio::test]
async fn huge_times_in_the_config_keep_the_connection_working() {
    // With the short delay, the timer runs and reads what plays.
    for (delay, more_reads) in [(Duration::MAX, 0), (Duration::from_millis(50), 1)] {
        let fake = Fake::start(|line| match name(line) {
            // "Under process" extends the deadline.
            "player/play_next" => Reply::Lines(vec![
                under_process("player/play_next"),
                answer("player/play_next"),
            ]),
            _ => from_data(line),
        })
        .await;
        let mut config = test_heos_config(fake.port);
        config.command_timeout = Duration::MAX;
        config.slow_command_limit = Duration::MAX;
        config.keep_alive = Duration::MAX;
        config.now_playing_delay = delay;
        let heos = connect_with(config).await;
        let reads = fake.count("player/get_now_playing_media");
        let mut events = heos.events();
        fake.push(event("player_now_playing_changed", "pid=1234567"));
        let changed = Event::NowPlayingChanged { pid: PID };
        tokio::time::timeout(WAIT_LIMIT, async {
            while events.recv().await.unwrap() != changed {}
        })
        .await
        .expect("no now playing event");
        heos.play_next(PID).await.unwrap();
        wait_until("the now playing reads", || {
            fake.count("player/get_now_playing_media") >= reads + more_reads
        })
        .await;
        // No more reads follow. A huge delay has no end.
        tokio::time::sleep(Duration::from_millis(200)).await;
        assert_eq!(
            fake.count("player/get_now_playing_media"),
            reads + more_reads
        );
        assert_eq!(heos.status(), HeosStatus::Connected);
    }
}

#[tokio::test]
async fn players_changed_reads_the_players_again() {
    let fake = Fake::start(from_data).await;
    let heos = connect(&fake).await;
    wait_for_registers(&fake, 1).await;
    fake.push(event("players_changed", ""));
    wait_until("the second player list", || {
        fake.count("player/get_players") == 2
    })
    .await;
    wait_until("the second now playing read", || {
        fake.count("player/get_now_playing_media") == 2
    })
    .await;
    heos.refresh().await.unwrap();
    assert_eq!(fake.count("player/get_players"), 3);
    assert_eq!(fake.count("player/get_play_state"), 3);
}

#[tokio::test]
async fn groups_changed_reads_the_group_ids_of_the_players() {
    // The player is in a group from the second read of the players.
    let reads = counter();
    let fake = Fake::start(move |line| match from_data(line) {
        Reply::Lines(lines) if name(line) == "player/get_players" && reads() > 0 => Reply::Lines(
            lines
                .into_iter()
                .map(|line| line.replace("\"pid\": 1234567,", "\"pid\": 1234567, \"gid\": 7,"))
                .collect(),
        ),
        reply => reply,
    })
    .await;
    let heos = connect(&fake).await;
    wait_for_registers(&fake, 1).await;
    assert_eq!(heos.players()[0].player.gid, None);
    let mut changes = heos.changes();

    fake.push(event("groups_changed", ""));
    while next_change(&mut changes).await != Change::Players {}
    assert_eq!(heos.players()[0].player.gid, Some(PlayerId(7)));
    assert_eq!(fake.count("player/get_players"), 2);
}

#[tokio::test]
async fn a_player_with_a_mapped_ipv6_address_is_found_by_its_ipv4_address() {
    let fake = Fake::start(|line| match from_data(line) {
        Reply::Lines(lines) => Reply::Lines(
            lines
                .into_iter()
                .map(|line| line.replace(IP, &format!("::ffff:{IP}")))
                .collect(),
        ),
        reply => reply,
    })
    .await;
    let heos = connect(&fake).await;
    assert_eq!(heos.player_by_ip(IP.parse().unwrap()), Some(PID));
}

/// The command and the error code of a failed command.
fn failed(error: Error) -> (&'static str, Option<ErrorCode>) {
    let Error::Failed { command, failure } = error else {
        panic!("not a failure: {error:?}");
    };
    (command, failure.code)
}

#[tokio::test]
async fn commands_give_the_answer_or_the_failure() {
    let fake = Fake::start(|line| match name(line) {
        "player/play_previous" => Reply::Lines(vec![failure(
            "player/play_previous",
            "eid=2&text=ID Not Valid&pid=1234567",
        )]),
        // The device works on the command first. An answer to another
        // command does not count.
        "player/play_next" => Reply::Lines(vec![
            r#"{"heos": {"command": "player/play_next", "result": "success", "message": "command under process&pid=1234567"}}"#.to_owned(),
            answer("player/get_play_state"),
            answer("player/play_next"),
        ]),
        _ => from_data(line),
    })
    .await;
    let heos = connect(&fake).await;
    heos.set_play_state(PID, PlayState::Pause).await.unwrap();
    heos.play_next(PID).await.unwrap();
    let error = heos.play_previous(PID).await.unwrap_err();
    assert_eq!(
        failed(error),
        ("player/play_previous", Some(ErrorCode::InvalidId))
    );
    // A failure that is not a busy answer is not sent again.
    assert_eq!(fake.count("player/play_previous"), 1);
    // The answer to a read changes the state.
    let answer = heos.send(Command::GetPlayState { pid: PID }).await.unwrap();
    assert_eq!(answer.response().command(), "player/get_play_state");
    assert_eq!(heos.status(), HeosStatus::Connected);
}

#[tokio::test]
async fn an_invalid_command_is_not_sent() {
    let fake = Fake::start(from_data).await;
    let heos = connect(&fake).await;
    let before = fake.seen().len();
    let error = heos
        .send(Command::PlayStream {
            pid: PID,
            url: "http://a\r\nheos://system/reboot",
        })
        .await
        .unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    heos.play_next(PID).await.unwrap();
    assert_eq!(fake.seen().len(), before + 1);
}

#[tokio::test]
async fn a_command_whose_caller_stopped_waiting_is_not_sent() {
    let fake = Fake::start(|line| match name(line) {
        "player/play_next" => {
            Reply::Paced(Duration::from_millis(300), vec![answer("player/play_next")])
        }
        _ => from_data(line),
    })
    .await;
    let heos = connect(&fake).await;
    let (slow, given_up) = tokio::join!(heos.play_next(PID), async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        tokio::time::timeout(Duration::from_millis(50), heos.play_previous(PID)).await
    });
    slow.unwrap();
    assert!(given_up.is_err());
    heos.set_play_state(PID, PlayState::Pause).await.unwrap();
    assert_eq!(fake.count("player/play_previous"), 0);
}

/// A fake that counts the sends of `command` from 0. A send whose number is
/// in `busy` gets a busy failure with the error id `eid`. All other lines
/// get the answer from the data.
async fn busy_fake(command: &'static str, eid: u8, busy: Range<usize>) -> Fake {
    let sends = counter();
    Fake::start(move |line| {
        if name(line) == command && busy.contains(&sends()) {
            Reply::Lines(vec![failure(command, &format!("eid={eid}&text=Busy"))])
        } else {
            from_data(line)
        }
    })
    .await
}

/// Connects to the fake with this wait after a busy answer.
async fn connect_with_busy_retry(fake: &Fake, wait: Option<Duration>) -> Heos {
    let mut config = test_heos_config(fake.port);
    config.busy_retry = wait;
    connect_with(config).await
}

/// Collects the logs that show a busy answer, see [`busy_answer`].
fn busy_logs() -> (LogBuffer, impl Sized) {
    LogBuffer::capture("denon_marantz_heos=debug")
}

/// Waits until the client has read a failed answer. `logs` is from
/// [`busy_logs`].
async fn busy_answer(logs: &LogBuffer) {
    wait_until("the busy answer", || {
        logs.text().contains("HEOS command failed")
    })
    .await;
}

/// The names of the command lines of the fake that are in `names`.
fn seen_names(fake: &Fake, names: &[&str]) -> Vec<String> {
    let seen = fake.seen().into_iter().map(|line| name(&line).to_owned());
    seen.filter(|name| names.contains(&name.as_str())).collect()
}

#[tokio::test]
async fn a_busy_command_is_sent_once_more_and_keeps_its_place() {
    let fake = busy_fake("player/play_next", 13, 0..1).await;
    // Long enough that the second command comes during the wait.
    let wait = Duration::from_secs(1);
    let heos = connect_with_busy_retry(&fake, Some(wait)).await;
    let start = Instant::now();
    let (first, second) = tokio::join!(heos.play_next(PID), async {
        wait_until("the next command", || fake.count("player/play_next") == 1).await;
        heos.set_play_state(PID, PlayState::Pause).await
    });
    first.unwrap();
    second.unwrap();
    assert!(start.elapsed() >= wait);
    let (next, state) = ("player/play_next", "player/set_play_state");
    assert_eq!(seen_names(&fake, &[next, state]), [next, next, state]);
    // The same line is sent both times.
    let mut lines = fake.seen();
    lines.retain(|line| name(line) == next);
    assert_eq!(lines[0], lines[1]);
}

#[tokio::test]
async fn a_device_that_stays_busy_fails_the_command() {
    let fake = busy_fake("player/play_next", 16, 0..usize::MAX).await;
    let heos = connect(&fake).await;
    let error = heos.play_next(PID).await.unwrap_err();
    assert!(
        error.is_busy() && error.is_transient() && error.is_rejected(),
        "{error:?}"
    );
    assert_eq!(fake.count("player/play_next"), 2);
    heos.set_play_state(PID, PlayState::Pause).await.unwrap();
}

#[tokio::test]
async fn without_busy_retry_a_busy_command_is_sent_once() {
    let fake = busy_fake("player/play_next", 13, 0..1).await;
    let heos = connect_with_busy_retry(&fake, None).await;
    let error = heos.play_next(PID).await.unwrap_err();
    assert!(
        error.is_busy() && error.is_transient() && error.is_rejected(),
        "{error:?}"
    );
    heos.set_play_state(PID, PlayState::Pause).await.unwrap();
    assert_eq!(fake.count("player/play_next"), 1);
}

#[tokio::test]
async fn a_zero_busy_retry_still_sends_the_command_again() {
    let fake = busy_fake("player/play_next", 13, 0..1).await;
    let heos = connect_with_busy_retry(&fake, Some(Duration::ZERO)).await;
    heos.play_next(PID).await.unwrap();
    assert_eq!(fake.count("player/play_next"), 2);
}

/// A client whose wait after a busy answer does not end in a test.
async fn connect_with_long_busy_wait(fake: &Fake) -> Heos {
    connect_with_busy_retry(fake, Some(WAIT_LIMIT * 2)).await
}

#[tokio::test]
async fn a_busy_command_whose_caller_stopped_waiting_is_not_sent_again() {
    let fake = busy_fake("player/play_next", 13, 0..1).await;
    let (logs, _guard) = busy_logs();
    let heos = connect_with_long_busy_wait(&fake).await;
    // The caller stops waiting when the command is held.
    tokio::select! {
        result = heos.play_next(PID) => panic!("answered: {result:?}"),
        () = busy_answer(&logs) => {}
    }
    // The next command does not wait for the held one.
    tokio::time::timeout(WAIT_LIMIT, heos.set_play_state(PID, PlayState::Pause))
        .await
        .expect("the command waited for the held one")
        .unwrap();
    assert_eq!(fake.count("player/play_next"), 1);
}

/// Sends a command that the device refuses as busy, runs `end` during the
/// wait, and checks that the caller gets the busy answer.
async fn busy_command_fails_when(fake: &Fake, end: impl FnOnce(&Heos)) {
    let (logs, _guard) = busy_logs();
    let heos = connect_with_long_busy_wait(fake).await;
    let (error, ()) = tokio::join!(heos.play_next(PID), async {
        busy_answer(&logs).await;
        end(&heos);
    });
    let error = error.expect_err("the command must fail");
    assert_eq!(
        failed(error),
        (
            "player/play_next",
            Some(ErrorCode::ProcessingPreviousCommand)
        )
    );
    assert_eq!(fake.count("player/play_next"), 1);
}

#[tokio::test]
async fn a_busy_command_fails_if_the_task_stops_during_the_wait() {
    let fake = busy_fake("player/play_next", 13, 0..1).await;
    busy_command_fails_when(&fake, Heos::shutdown).await;
}

#[tokio::test]
async fn a_busy_command_fails_if_the_connection_closes_during_the_wait() {
    let fake = busy_fake("player/play_next", 13, 0..1).await;
    // The client drops a lost connection without a graceful close.
    fake.allow_plain_close();
    busy_command_fails_when(&fake, |_| fake.close_all()).await;
}

#[tokio::test]
async fn a_busy_read_of_the_state_is_sent_once_more() {
    let fake = busy_fake("player/get_play_state", 13, 0..1).await;
    let heos = connect(&fake).await;
    assert!(heos.player(PID).unwrap().play_state.is_some());
    assert_eq!(fake.count("player/get_play_state"), 2);
}

#[tokio::test]
async fn a_busy_read_of_the_players_is_sent_once_more() {
    let fake = busy_fake("player/get_players", 13, 0..1).await;
    let heos = connect(&fake).await;
    assert_eq!(heos.players().len(), 1);
    assert_eq!(fake.count("player/get_players"), 2);
}

#[tokio::test]
async fn a_held_read_of_the_players_is_not_queued_again() {
    // The read after the connect gets a busy answer.
    let fake = busy_fake("player/get_players", 13, 1..2).await;
    let (logs, _guard) = busy_logs();
    // Long enough that the second event comes during the wait.
    let heos = connect_with_busy_retry(&fake, Some(Duration::from_secs(1))).await;
    let mut events = heos.events();
    wait_for_registers(&fake, 1).await;
    fake.push(event("players_changed", ""));
    busy_answer(&logs).await;
    // This event comes while the read is held.
    fake.push(event("players_changed", ""));
    for _ in 0..2 {
        let seen = tokio::time::timeout(WAIT_LIMIT, events.recv()).await;
        assert_eq!(seen.unwrap().unwrap(), Event::PlayersChanged);
    }
    // A refresh waits for the held read too.
    heos.refresh().await.unwrap();
    assert_eq!(fake.count("player/get_players"), 3);
}

#[tokio::test]
async fn connect_fails_if_the_device_stays_busy_for_the_players() {
    let fake = busy_fake("player/get_players", 13, 0..usize::MAX).await;
    let error = Heos::connect_with("127.0.0.1", test_heos_config(fake.port))
        .await
        .unwrap_err();
    assert!(
        error.is_busy() && error.is_transient() && error.is_rejected(),
        "{error:?}"
    );
    assert_eq!(fake.count("player/get_players"), 2);
}

#[tokio::test]
async fn a_command_sent_when_the_connection_closes_may_be_done() {
    let fake = Fake::start(|line| match name(line) {
        "player/play_previous" => Reply::Hang,
        _ => from_data(line),
    })
    .await;
    let heos = connect(&fake).await;
    let (error, ()) = tokio::join!(heos.play_previous(PID), async {
        wait_until("the previous command", || {
            fake.count("player/play_previous") == 1
        })
        .await;
        fake.close_all();
    });
    let error = error.unwrap_err();
    assert!(
        matches!(
            error,
            Error::Disconnected {
                command: "player/play_previous"
            }
        ),
        "{error:?}"
    );
    assert!(!error.is_not_sent() && error.is_network());
}

#[tokio::test]
async fn a_command_without_an_answer_times_out_and_connects_again() {
    let fake = Fake::start(|line| match name(line) {
        "player/play_previous" => Reply::Hang,
        _ => from_data(line),
    })
    .await;
    // The client drops a lost connection without a graceful close.
    fake.allow_plain_close();
    let heos = connect(&fake).await;
    let mut status = heos.watch_status();
    // A command that waits behind it was not sent.
    let (error, waiting) = tokio::join!(heos.play_previous(PID), async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        heos.play_next(PID).await
    });
    let error = error.unwrap_err();
    assert!(
        matches!(error, Error::Timeout { sent: true, .. }),
        "{error:?}"
    );
    assert!(!error.is_not_sent());
    assert!(waiting.unwrap_err().is_not_connected());
    status
        .wait_for(|status| *status == HeosStatus::Connected)
        .await
        .unwrap();
    wait_until("the second now playing read", || {
        fake.count("player/get_now_playing_media") == 2
    })
    .await;
    assert_eq!(fake.connections(), 4);
    wait_for_registers(&fake, 2).await;
    heos.play_next(PID).await.unwrap();
}

#[tokio::test]
async fn a_closed_connection_is_opened_again() {
    let fake = Fake::start(from_data).await;
    let heos = connect(&fake).await;
    let mut status = heos.watch_status();
    fake.close_all();
    status
        .wait_for(|status| *status == HeosStatus::Disconnected)
        .await
        .unwrap();
    assert!(heos.play_next(PID).await.unwrap_err().is_not_connected());
    status
        .wait_for(|status| *status == HeosStatus::Connected)
        .await
        .unwrap();
    wait_until("the second now playing read", || {
        fake.count("player/get_now_playing_media") == 2
    })
    .await;
    // Events come again.
    let mut changes = heos.changes();
    fake.push(event("player_state_changed", "pid=1234567&state=play"));
    assert_eq!(next_change(&mut changes).await, Change::PlayState(PID));
}

#[tokio::test]
async fn a_refused_register_fails_the_connect() {
    // The players come late, so the refused register ends the first read.
    let fake = Fake::start(|line| match name(line) {
        "player/get_players" => Reply::Paced(Duration::from_millis(300), answer_lines(name(line))),
        _ => from_data(line),
    })
    .await;
    fake.refuse_registers(1);
    let error = Heos::connect_with("127.0.0.1", test_heos_config(fake.port))
        .await
        .err()
        .unwrap();
    assert_eq!(
        error.to_string(),
        "system/register_for_change_events failed: error 12: System error (syserrno -9)"
    );
}

#[tokio::test]
async fn a_refused_register_opens_the_connections_again() {
    let fake = Fake::start(from_data).await;
    // The client drops the connections after a refused register without a
    // graceful close.
    fake.allow_plain_close();
    let heos = connect(&fake).await;
    wait_for_registers(&fake, 1).await;
    let mut status = heos.watch_status();
    fake.refuse_registers(1);
    fake.close_all();
    // Without events the state would go stale, so both connections open a
    // third time.
    wait_for_registers(&fake, 3).await;
    status
        .wait_for(|status| *status == HeosStatus::Connected)
        .await
        .unwrap();
    assert_eq!(fake.connections(), 6);
    let mut changes = heos.changes();
    fake.push(event("player_state_changed", "pid=1234567&state=play"));
    // The state is read again after the reconnect, which gives other changes.
    while next_change(&mut changes).await != Change::PlayState(PID) {}
}

#[tokio::test]
async fn a_sent_command_is_not_failed_by_a_refused_register() {
    let fake = Fake::start(|line| match name(line) {
        "player/play_next" => Reply::Hang,
        _ => from_data(line),
    })
    .await;
    let mut config = test_heos_config(fake.port);
    config.command_timeout = Duration::from_secs(2);
    let heos = connect_with(config).await;
    wait_for_registers(&fake, 1).await;
    let mut status = heos.watch_status();
    // The refusal comes late, so that the command is written first.
    fake.refuse_registers(1);
    fake.delay_refusals(Duration::from_millis(300));
    fake.close_all();
    status
        .wait_for(|status| *status == HeosStatus::Disconnected)
        .await
        .unwrap();
    status
        .wait_for(|status| *status == HeosStatus::Connected)
        .await
        .unwrap();
    let error = heos.play_next(PID).await.unwrap_err();
    // The device may have done the command, so it is not `Failed`.
    assert!(
        matches!(
            error,
            Error::Disconnected {
                command: "player/play_next"
            }
        ),
        "{error:?}"
    );
    assert!(!error.is_not_sent());
    assert_eq!(fake.count("player/play_next"), 1);
}

#[tokio::test]
async fn the_wait_doubles_with_each_refused_register_in_a_row() {
    let fake = Fake::start(from_data).await;
    // The client drops the connections after a refused register without a
    // graceful close.
    fake.allow_plain_close();
    let mut config = test_heos_config(fake.port);
    config.reconnect_min = Duration::from_millis(100);
    config.reconnect_max = Duration::from_secs(2);
    let heos = connect_with(config).await;
    wait_for_registers(&fake, 1).await;
    let mut status = heos.watch_status();
    let mut reconnect = async |refusals: usize| {
        let registers = fake.count(REGISTER) + refusals + 1;
        fake.refuse_registers(refusals);
        let start = Instant::now();
        fake.close_all();
        wait_for_registers(&fake, registers).await;
        let waited = start.elapsed();
        status
            .wait_for(|status| *status == HeosStatus::Connected)
            .await
            .unwrap();
        waited
    };
    // Waits of 100, 100, 200 and 400 ms. Without doubling: 400 ms.
    let waited = reconnect(3).await;
    assert!(waited >= Duration::from_millis(700), "{waited:?}");
    // The register worked, so the wait starts again at 100 ms: 100 and 100 ms.
    let waited = reconnect(1).await;
    assert!(waited < Duration::from_millis(700), "{waited:?}");
}

#[tokio::test]
async fn idle_connections_send_heartbeats() {
    let fake = Fake::start(from_data).await;
    let mut config = test_heos_config(fake.port);
    config.keep_alive = Duration::from_millis(100);
    let heos = connect_with(config).await;
    // One on each connection.
    wait_until("two heart beats", || fake.count("system/heart_beat") >= 2).await;
    assert_eq!(heos.status(), HeosStatus::Connected);
}

#[tokio::test]
async fn a_silent_device_counts_as_lost() {
    let fake = Fake::start(|line| match name(line) {
        "system/heart_beat" => Reply::Hang,
        _ => from_data(line),
    })
    .await;
    // The client drops a lost connection without a graceful close.
    fake.allow_plain_close();
    let mut config = test_heos_config(fake.port);
    config.keep_alive = Duration::from_millis(100);
    // Above `WAIT_LIMIT`, so that only the silence can end the connection.
    config.command_timeout = WAIT_LIMIT * 2;
    let heos = connect_with(config).await;
    let mut status = heos.watch_status();
    tokio::time::timeout(
        WAIT_LIMIT,
        status.wait_for(|status| *status == HeosStatus::Disconnected),
    )
    .await
    .expect("no disconnect")
    .unwrap();
    wait_until("four connections", || fake.connections() >= 4).await;
}

#[tokio::test]
async fn shutdown_closes_the_connections_for_all_references() {
    let fake = Fake::start(from_data).await;
    let heos = std::sync::Arc::new(connect(&fake).await);
    let other = std::sync::Arc::clone(&heos);
    heos.shutdown();
    // Refused at once, before the task has ended.
    assert!(other.play_next(PID).await.unwrap_err().is_not_connected());
    assert_eq!(fake.count("player/play_next"), 0);
    let mut status = other.watch_status();
    let closed = status.wait_for(|now| *now == HeosStatus::Disconnected);
    tokio::time::timeout(WAIT_LIMIT, closed)
        .await
        .unwrap()
        .unwrap();
    assert!(other.play_next(PID).await.unwrap_err().is_not_connected());
    // It does not connect again.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(fake.connections(), 2);
}

/// Waits until the watch closes. Values that come before are skipped.
async fn until_watch_closed<T: Send + Sync>(receiver: &mut tokio::sync::watch::Receiver<T>) {
    let closed = async { while receiver.changed().await.is_ok() {} };
    tokio::time::timeout(WAIT_LIMIT, closed)
        .await
        .expect("not closed");
}

/// Waits until the receiver closes. Values sent before are skipped.
async fn until_closed<T: Clone>(receiver: &mut broadcast::Receiver<T>) {
    let closed = async {
        loop {
            match receiver.recv().await {
                Err(RecvError::Closed) => break,
                Ok(_) | Err(RecvError::Lagged(_)) => {}
            }
        }
    };
    tokio::time::timeout(WAIT_LIMIT, closed)
        .await
        .expect("not closed");
}

#[tokio::test]
async fn receivers_close_when_the_task_ends() {
    let fake = Fake::start(from_data).await;
    let heos = connect(&fake).await;
    let mut changes = heos.changes();
    let mut events = heos.events();
    let mut players = heos.watch_players();
    assert!(!heos.is_shut_down());
    heos.shutdown();
    assert!(heos.is_shut_down());
    until_closed(&mut changes).await;
    until_closed(&mut events).await;
    until_watch_closed(&mut players).await;
    // New receivers are closed at once.
    assert_eq!(heos.changes().try_recv(), Err(TryRecvError::Closed));
    assert!(matches!(
        heos.events().try_recv(),
        Err(TryRecvError::Closed)
    ));
    assert!(heos.watch_players().has_changed().is_err());
    // The last state can still be read.
    assert_eq!(heos.status(), HeosStatus::Disconnected);
    assert_eq!(heos.players().len(), 1);
}

#[tokio::test]
async fn receivers_close_after_close() {
    let fake = Fake::start(from_data).await;
    let heos = connect(&fake).await;
    let mut changes = heos.changes();
    let mut events = heos.events();
    let mut players = heos.watch_players();
    heos.close().await;
    until_closed(&mut changes).await;
    until_closed(&mut events).await;
    until_watch_closed(&mut players).await;
    fake.assert_closes(2).await;
}

#[tokio::test]
async fn an_ipv6_host_works_with_and_without_brackets() {
    let fake = Fake::start_on(LOOPBACK_V6, from_data).await;
    for host in ["[::1]", "::1"] {
        let heos = Heos::connect_with(host, test_heos_config(fake.port))
            .await
            .unwrap();
        assert_eq!(heos.status(), HeosStatus::Connected);
    }
}

#[tokio::test]
async fn bad_settings_are_refused_before_a_connect() {
    // The port is closed, so a connect attempt would give a network error.
    let mut config = test_heos_config(common::CLOSED_PORT);
    config.keep_alive = Duration::ZERO;
    let error = Heos::connect_with("127.0.0.1", config).await.unwrap_err();
    assert!(
        matches!(error, Error::InvalidConfig(ConfigRule::ZeroTime)),
        "{error:?}"
    );
}

#[tokio::test]
async fn connect_fails_without_a_device() {
    let error = Heos::connect_with("127.0.0.1", test_heos_config(common::CLOSED_PORT))
        .await
        .unwrap_err();
    // Windows reports a refused connection after about two seconds, so the
    // short timeout of the test can come first.
    assert!(
        matches!(error, Error::Network { .. })
            || (cfg!(windows) && matches!(error, Error::Timeout { .. })),
        "{error:?}"
    );
}

#[tokio::test]
async fn connect_fails_if_the_players_are_not_read() {
    let fake = Fake::start(|line| match name(line) {
        "player/get_players" => Reply::Hang,
        _ => from_data(line),
    })
    .await;
    let error = Heos::connect_with("127.0.0.1", test_heos_config(fake.port))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::Timeout { .. }), "{error:?}");
}

#[tokio::test]
async fn connect_fails_if_the_device_refuses_the_players() {
    let fake = Fake::start(|line| match name(line) {
        "player/get_players" => Reply::Lines(vec![failure(
            "player/get_players",
            "eid=11&text=System Internal Error",
        )]),
        _ => from_data(line),
    })
    .await;
    let error = Heos::connect_with("127.0.0.1", test_heos_config(fake.port))
        .await
        .unwrap_err();
    assert_eq!(
        failed(error),
        ("player/get_players", Some(ErrorCode::InternalError))
    );
    // The failed connect stops the task, so the players are not read again.
    assert_eq!(fake.count("player/get_players"), 1);
}

#[tokio::test]
async fn players_that_could_not_be_read_are_read_again() {
    let reads = counter();
    let fake = Fake::start(move |line| {
        // The second read of the players fails.
        if name(line) == "player/get_players" && reads() == 1 {
            return Reply::Lines(vec![failure(
                "player/get_players",
                "eid=10&text=System error",
            )]);
        }
        from_data(line)
    })
    .await;
    let heos = connect(&fake).await;
    wait_for_registers(&fake, 1).await;
    let mut changes = heos.changes();
    fake.push(event("players_changed", ""));
    assert_eq!(next_change(&mut changes).await, Change::PlayersNotRead);
    // No new event: the client asks again by itself.
    wait_until("the third player list", || {
        fake.count("player/get_players") == 3
    })
    .await;
    wait_until("the reads of the player", || {
        fake.count("player/get_play_state") == 2
            && fake.count("player/get_now_playing_media") == 2
            && fake.count("player/get_play_mode") == 2
    })
    .await;
    heos.refresh().await.unwrap();
    assert_eq!(fake.count("player/get_players"), 4);
}

#[tokio::test]
async fn refresh_fails_if_the_players_are_not_valid() {
    let reads = counter();
    let fake = Fake::start(move |line| {
        // The second read of the players gives a player without an id.
        if name(line) == "player/get_players" && reads() == 1 {
            return Reply::Lines(vec![
                r#"{"heos": {"command": "player/get_players", "result": "success", "message": ""}, "payload": [{"name": "A"}]}"#.to_owned(),
            ]);
        }
        from_data(line)
    })
    .await;
    let heos = connect(&fake).await;
    let mut changes = heos.changes();
    let error = heos.refresh().await.unwrap_err();
    assert_eq!(next_change(&mut changes).await, Change::PlayersNotRead);
    assert!(
        matches!(
            error,
            Error::Protocol {
                command: "player/get_players",
                ..
            }
        ),
        "{error:?}"
    );
    // The players stay as they were.
    assert_eq!(heos.players().len(), 1);
}

#[tokio::test]
async fn an_item_without_text_is_no_media() {
    let reads = counter();
    let fake = Fake::start(move |line| {
        if name(line) != "player/get_now_playing_media" {
            return from_data(line);
        }
        // The first read gives a track, the second the AirPlay item without
        // text.
        let song = if reads() == 0 { "Track 2.wav" } else { "" };
        Reply::Lines(vec![now_playing(song)])
    })
    .await;
    let heos = connect(&fake).await;
    assert!(heos.player(PID).unwrap().now_playing.is_some());
    let mut changes = heos.changes();
    fake.push(event("player_now_playing_changed", "pid=1234567"));
    assert_eq!(next_change(&mut changes).await, Change::NowPlaying(PID));
    assert_eq!(heos.player(PID).unwrap().now_playing, None);
}

#[tokio::test]
async fn a_negative_position_or_length_is_skipped() {
    let fake = Fake::start(from_data).await;
    let heos = connect(&fake).await;
    let mut changes = heos.changes();
    let mut events = heos.events();
    let position = || {
        heos.player(PID)
            .unwrap()
            .progress
            .map(|progress| progress.position_ms)
    };
    fake.push(progress_event(2_000));
    assert_eq!(next_change(&mut changes).await, Change::Progress(PID));
    // -30000 as the device sends it, as the position and as the length,
    // then a valid position.
    fake.push(progress_event(4_294_937_296));
    fake.push(event(
        "player_now_playing_progress",
        "pid=1234567&cur_pos=3000&duration=4294937296",
    ));
    fake.push(progress_event(7_000));
    wait_until("the position 7000", || position() == Some(7_000)).await;
    // Only the valid position changed the state.
    let received: Vec<_> = std::iter::from_fn(|| changes.try_recv().ok()).collect();
    assert_eq!(received, [Change::Progress(PID)]);
    // Subscribers of the events still get it as the device sent it.
    let positions: Vec<_> = std::iter::from_fn(|| events.try_recv().ok())
        .filter_map(|event| match event {
            Event::NowPlayingProgress { progress, .. } => Some(progress.position_ms),
            _ => None,
        })
        .collect();
    assert_eq!(positions, [2_000, 4_294_937_296, 3_000, 7_000]);
}

#[tokio::test]
async fn the_worker_logs_in_the_heos_span() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz_heos=debug");
    let fake = Fake::start(from_data).await;
    let _heos = connect(&fake).await;
    wait_until("the connect log", || logs.text().contains("HEOS connected")).await;
    let span = logs.span_of("HEOS connected", 0, "heos");
    assert!(span.contains("host=127.0.0.1"), "{span}");
    logs.assert_all_in(0, &[&span]);
}

/// The logs at `filter` after an answer with a text where a list must be.
async fn logs_of_an_answer_that_is_not_valid(filter: &str) -> String {
    let (logs, _guard) = LogBuffer::capture(filter);
    let reads = counter();
    let fake = Fake::start(move |line| {
        // The second read of the players has a text where a list must be.
        if name(line) == "player/get_players" && reads() == 1 {
            return Reply::Lines(vec![
                r#"{"heos": {"command": "player/get_players", "result": "success", "message": ""}, "payload": "Private Song"}"#
                    .to_owned(),
            ]);
        }
        from_data(line)
    })
    .await;
    let heos = connect(&fake).await;
    wait_for_registers(&fake, 1).await;
    fake.push(event("players_changed", ""));
    wait_until("the log of the answer", || {
        logs.text().contains("HEOS players not valid")
    })
    .await;
    heos.close().await;
    logs.text()
}

#[cfg(not(feature = "sensitive-logs"))]
#[tokio::test]
async fn logs_hide_the_text_of_an_answer_that_is_not_valid() {
    let text = logs_of_an_answer_that_is_not_valid("denon_marantz_heos=trace").await;
    assert!(text.contains("invalid JSON at line"), "{text}");
    assert!(!text.contains("Private Song"), "{text}");
}

#[cfg(feature = "sensitive-logs")]
#[tokio::test]
async fn logs_show_the_text_of_an_answer_that_is_not_valid() {
    // Debug level only: with sensitive-logs, the trace line of the answer has
    // the text too.
    let text = logs_of_an_answer_that_is_not_valid("denon_marantz_heos=debug").await;
    assert!(text.contains("invalid JSON: "), "{text}");
    assert!(text.contains("Private Song"), "{text}");
}

#[cfg(not(feature = "sensitive-logs"))]
#[tokio::test]
async fn logs_hide_titles_and_the_account_name() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz_heos=trace");
    let reads = counter();
    let fake = Fake::start(move |line| {
        if name(line) != "player/get_now_playing_media" {
            return from_data(line);
        }
        // The read after the event gives another item, so the state changes.
        let song = if reads() == 0 {
            "Track 2.wav"
        } else {
            "Song A"
        };
        Reply::Lines(vec![now_playing(song)])
    })
    .await;
    let heos = connect(&fake).await;
    let mut events = heos.events();
    let song = |heos: &Heos| {
        heos.player(PID)
            .and_then(|state| state.now_playing)
            .map(|now| now.song.clone())
    };
    wait_until("the song Track 2.wav", || {
        song(&heos).as_deref() == Some("Track 2.wav")
    })
    .await;
    fake.push(event(
        "user_changed",
        "signed_in&un=private.person@example.com",
    ));
    fake.push(event("player_now_playing_changed", "pid=1234567"));
    assert!(matches!(
        events.recv().await.unwrap(),
        Event::UserChanged { .. }
    ));
    wait_until("the song Song A", || {
        song(&heos).as_deref() == Some("Song A")
    })
    .await;
    heos.close().await;
    let text = logs.text();
    assert!(text.contains("HEOS line"), "{text}");
    for secret in [
        "private.person",
        "Track 2",
        "Song A",
        "Artist A",
        "Example Radio",
    ] {
        assert!(!text.contains(secret), "{secret} in logs:\n{text}");
    }
}
