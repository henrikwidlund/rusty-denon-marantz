//! The HEOS player of an `Avr` against a fake HEOS device.

#![cfg(all(feature = "heos", feature = "telnet"))]
#![allow(clippy::unwrap_used, reason = "test code")]

mod common;
#[path = "../../denon-marantz-heos/tests/common/mod.rs"]
mod heos_fake;

use std::sync::Arc;
use std::time::Duration;

use common::{
    Fake as FakeReceiver, LogBuffer, assert_no_requests, avr_x_receiver, avr_x_receiver_with_info,
    fake_builder, no_heos,
};
use denon_marantz::heos::{
    Change, ConfigRule as HeosRule, Error as HeosError, Heos, HeosConfig, HeosStatus, PlayState,
    PlayerId, PlayerState, RepeatMode,
};
use denon_marantz::proto::telnet::Message;
use denon_marantz::{
    Avr, ConfigRule, Error, HeosFailure, HeosPlayer, HeosPlayerStatus, HeosRetry, HeosStart,
    ReceiverType, StartOptions, State, heos_in_use,
};
use heos_fake::{
    Fake, IP, PID, Reply, WAIT_LIMIT, answer_lines, counter, echo, event, from_data, name,
    now_playing, test_heos_config, wait_until,
};
use tokio::sync::watch;
use tokio::time::Instant;

/// The receiver without HEOS.
const NO_HEOS_INFO: &[u8] = b"<Device_Info><CommApiVers>0300</CommApiVers>\
    <ModelName>AVR-X2100W</ModelName><DeviceZones>2</DeviceZones></Device_Info>";

/// Answers from the recorded data, with the player at the address of the
/// fake receiver.
fn player_here(line: &str) -> Reply {
    Reply::Lines(player_here_lines(line))
}

/// The lines of [`player_here`].
fn player_here_lines(line: &str) -> Vec<String> {
    answer_lines(name(line))
        .into_iter()
        .map(|line| line.replace(IP, "127.0.0.1"))
        .collect()
}

/// Answers from the recorded data, with a player that has neither the
/// address nor the serial number of the receiver.
fn other_player(line: &str) -> Reply {
    Reply::Lines(other_player_lines(line))
}

/// The lines of [`other_player`].
fn other_player_lines(line: &str) -> Vec<String> {
    lines_with_serial(line, "YYY")
}

/// Answers from the recorded data, with this serial number for the player.
fn lines_with_serial(line: &str, serial: &str) -> Vec<String> {
    let serial = format!(r#""serial": "{serial}""#);
    answer_lines(name(line))
        .into_iter()
        .map(|line| line.replace(r#""serial": "XXX""#, &serial))
        .collect()
}

/// An `Avr` for a receiver with HEOS, with `heos` as its HEOS device.
async fn avr_with(heos: &Fake) -> (Arc<Avr>, FakeReceiver) {
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .heos_config(test_heos_config(heos.port))
        .connect()
        .await
        .unwrap();
    (Arc::new(avr), http)
}

/// A start without telnet and without the signal pages.
const fn options() -> StartOptions {
    StartOptions::new().telnet(false).signal_pages(false)
}

/// HEOS settings with no fake on the port, and a connect limit long enough
/// for the refusal: Windows refuses only after about 2 s.
fn refusing_heos() -> HeosConfig {
    refusing_heos_on(no_heos().port)
}

/// [`test_heos_config`] on `port`, with the connect limit of
/// [`refusing_heos`].
fn refusing_heos_on(port: u16) -> HeosConfig {
    let mut config = test_heos_config(port);
    config.connect_timeout = Duration::from_secs(5);
    config
}

/// Waits until the status is `wanted`. Fails the test after [`WAIT_LIMIT`],
/// which leaves time for a refusal on Windows.
async fn status_is(status: &mut watch::Receiver<HeosPlayerStatus>, wanted: HeosPlayerStatus) {
    status_matches(status, &format!("{wanted:?}"), |now| *now == wanted).await;
}

/// Waits until `matches` is true for the status, see [`status_is`]. `what`
/// names the wanted status in the failure.
async fn status_matches(
    status: &mut watch::Receiver<HeosPlayerStatus>,
    what: &str,
    matches: impl FnMut(&HeosPlayerStatus) -> bool,
) {
    let wait = async { status.wait_for(matches).await.is_ok() };
    let reached = tokio::time::timeout(WAIT_LIMIT, wait).await;
    assert_eq!(reached, Ok(true), "{what}, now {:?}", *status.borrow());
}

#[tokio::test]
async fn the_start_opens_heos_and_finds_the_player() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    assert!(avr.info().has_heos());
    let mut status = avr.watch_heos_status();
    assert_eq!(*status.borrow(), HeosPlayerStatus::Disconnected);
    let mut started = avr.start_with(options()).await.unwrap();
    let report = started.basic_synced().await;
    assert_eq!(report.heos, HeosStart::Started);
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    let player = avr.heos().unwrap();
    assert_eq!(player.pid(), PID);
    assert!(player.state().is_some());
    assert_eq!(player.with_state(PlayerState::pid), Some(PID));
    player.play_next().await.unwrap();
    assert_eq!(heos.count("player/play_next"), 1);
    // The main zone state is not known, so HEOS does not count as in use.
    assert!(!avr.heos_in_use());
}

/// Checks that the first HEOS connect after line `after` logs in a `heos`
/// span inside `avr_span`.
fn assert_heos_in_avr(logs: &LogBuffer, after: usize, avr_span: &str) {
    assert_eq!(logs.span_of("HEOS connected", after, "avr"), avr_span);
    // The line has both spans, so `heos` is inside `avr`.
    let heos_span = logs.span_of("HEOS connected", after, "heos");
    assert!(heos_span.contains("host=127.0.0.1"), "{heos_span}");
}

#[tokio::test]
async fn the_heos_link_logs_in_a_heos_span_inside_the_avr_span() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz=trace,denon_marantz_heos=debug");
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let avr_span = logs.span_of("request", 0, "avr");
    let mut status = avr.watch_heos_status();
    // The start connects in a task.
    avr.start_with(options())
        .await
        .unwrap()
        .basic_synced()
        .await;
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    assert_heos_in_avr(&logs, 0, &avr_span);
    avr.heos_disconnect().await;
    let before = logs.line_count();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    assert_heos_in_avr(&logs, before, &avr_span);
    logs.assert_all_in(0, &[&avr_span]);
}

#[tokio::test]
async fn the_player_is_found_when_the_list_has_it() {
    let calls = counter();
    let heos = Fake::start(move |line| {
        if name(line) == "player/get_players" && calls() == 0 {
            other_player(line)
        } else {
            player_here(line)
        }
    })
    .await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::WaitingForPlayer).await;
    assert!(avr.heos().is_none());
    heos.push(event("players_changed", ""));
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    assert!(avr.heos().is_some());
}

#[tokio::test]
async fn a_player_with_a_mapped_ipv6_address_is_found_by_address() {
    let heos = Fake::start(|line| {
        Reply::Lines(
            other_player_lines(line)
                .into_iter()
                .map(|line| line.replace(IP, "::ffff:127.0.0.1"))
                .collect(),
        )
    })
    .await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
}

#[tokio::test]
async fn the_player_is_found_by_the_serial_number() {
    // The recorded player has another address but the same serial number.
    let heos = Fake::start(from_data).await;
    let (avr, _http) = avr_with(&heos).await;
    assert_eq!(avr.info().serial_number.as_deref(), Some("XXX"));
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
}

#[tokio::test]
async fn a_padded_player_serial_number_matches() {
    let heos = Fake::start(|line| Reply::Lines(lines_with_serial(line, " XXX "))).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
}

#[tokio::test]
async fn changes_come_from_each_connection() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut changes = avr.heos_changes();
    let mut status = avr.watch_heos_status();
    for _ in 0..2 {
        avr.heos_connect().await.unwrap();
        status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
        heos.push(event("player_state_changed", "pid=1234567&state=play"));
        loop {
            let change = tokio::time::timeout(WAIT_LIMIT, changes.recv())
                .await
                .unwrap()
                .unwrap();
            if change == Change::PlayState(PID) {
                break;
            }
        }
        avr.heos_disconnect().await;
    }
}

#[tokio::test]
async fn a_disconnect_also_closes_a_kept_client() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    let client = avr.heos().unwrap().client().unwrap();
    avr.heos_disconnect().await;
    assert!(matches!(
        client.play_next(PID).await,
        Err(HeosError::NotConnected)
    ));
    let mut connection = client.watch_status();
    let closed = connection.wait_for(|now| *now == HeosStatus::Disconnected);
    tokio::time::timeout(WAIT_LIMIT, closed)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn a_kept_client_dropped_after_a_disconnect_closes_gracefully() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    let client = avr.heos().unwrap().client().unwrap();
    avr.heos_disconnect().await;
    drop(client);
    heos.assert_closes(2).await;
}

// Several threads, so that the watcher can still run when the status changes.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_shutdown_through_a_kept_client_allows_a_new_connect() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    let player = avr.heos().unwrap();
    let client = player.client().unwrap();
    client.shutdown();
    status_is(&mut status, HeosPlayerStatus::Disconnected).await;
    // A shut down client is not given out, nor its old state.
    assert!(player.client().is_none() && player.state().is_none());
    drop(client);
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    // Two connections each time: commands and events.
    assert_eq!(heos.connections(), 4);
    heos.assert_closes(2).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_connect_right_after_a_kept_client_shutdown_stays_ready() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    let client = avr.heos().unwrap().client().unwrap();
    client.shutdown();
    drop(client);
    // No wait for the old watcher.
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    // The old watcher cannot change it later.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(*status.borrow(), HeosPlayerStatus::Ready(PID));
    assert!(avr.heos().is_some());
    heos.assert_closes(2).await;
}

#[tokio::test]
async fn a_lost_connection_is_opened_again() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    heos.close_all();
    status_is(&mut status, HeosPlayerStatus::Connecting).await;
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
}

#[tokio::test]
async fn a_second_connect_does_nothing() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    avr.heos_connect().await.unwrap();
    let mut started = avr.start_with(options()).await.unwrap();
    let report = started.basic_synced().await;
    assert!(
        matches!(report.heos, HeosStart::AlreadyRunning),
        "{:?}",
        report.heos
    );
    avr.heos_connect().await.unwrap();
    // Two connections: commands and events.
    assert_eq!(heos.connections(), 2);
}

#[tokio::test]
async fn the_start_can_leave_heos_closed() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut started = avr.start_with(options().heos(false)).await.unwrap();
    let report = started.basic_synced().await;
    assert!(
        matches!(report.heos, HeosStart::Disabled),
        "{:?}",
        report.heos
    );
    assert_eq!(heos.connections(), 0);
    assert_eq!(
        *avr.watch_heos_status().borrow(),
        HeosPlayerStatus::Disconnected
    );
}

#[tokio::test]
async fn invalid_heos_settings_are_refused_by_the_builder() {
    let http = avr_x_receiver().await;
    let mut invalid = HeosConfig::default();
    invalid.keep_alive = Duration::ZERO;
    let error = fake_builder(&http, ReceiverType::AvrX)
        .heos_config(invalid)
        .connect()
        .await
        .unwrap_err();
    assert!(
        matches!(
            error,
            Error::InvalidConfig(ConfigRule::Heos(HeosRule::ZeroTime))
        ),
        "{error:?}"
    );
    assert!(error.is_invalid_config() && !error.is_invalid_input());
    assert_no_requests(&http);
}

#[tokio::test]
async fn a_receiver_without_heos_is_not_asked() {
    let http = avr_x_receiver_with_info(NO_HEOS_INFO).await;
    let heos = Fake::start(player_here).await;
    let avr = Arc::new(
        fake_builder(&http, ReceiverType::AvrX)
            .heos_config(test_heos_config(heos.port))
            .connect()
            .await
            .unwrap(),
    );
    assert!(!avr.info().has_heos());
    assert_eq!(
        *avr.watch_heos_status().borrow(),
        HeosPlayerStatus::NotSupported
    );
    let mut started = avr.start_with(options()).await.unwrap();
    let report = started.basic_synced().await;
    assert!(
        matches!(report.heos, HeosStart::NotSupported),
        "{:?}",
        report.heos
    );
    let error = avr.heos_connect().await.unwrap_err();
    assert!(matches!(error, Error::HeosNotSupported), "{error:?}");
    assert!(error.is_unsupported());
    assert_eq!(heos.connections(), 0);
}

#[tokio::test]
async fn a_dropped_connect_leaves_heos_disconnected() {
    let (avr, _http, heos) = avr_with_hanging_heos().await;
    let mut status = avr.watch_heos_status();
    // The connect is dropped while the task of the client waits for the
    // player list.
    tokio::select! {
        connect = avr.heos_connect() => panic!("the connect ended: {connect:?}"),
        () = wait_until("the player list", || heos.count("player/get_players") == 1) => {}
    }
    assert_eq!(*status.borrow_and_update(), HeosPlayerStatus::Disconnected);
    assert!(avr.heos().is_none());
    heos.assert_closes(heos.connections()).await;
}

#[tokio::test]
async fn a_failed_start_shows_in_the_status_and_keeps_the_error() {
    // No fake listens on the HEOS port.
    let http = avr_x_receiver().await;
    let avr = Arc::new(
        fake_builder(&http, ReceiverType::AvrX)
            .heos_config(refusing_heos())
            .connect()
            .await
            .unwrap(),
    );
    let mut status = avr.watch_heos_status();
    let failed = HeosPlayerStatus::Failed(HeosFailure::Refused);
    // The error is there as soon as the status says that it failed.
    let watcher = {
        let avr = Arc::clone(&avr);
        let mut status = avr.watch_heos_status();
        tokio::spawn(async move {
            let _ = status.wait_for(|now| *now == failed).await;
            avr.heos_start_error().is_some()
        })
    };
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    status_is(&mut status, failed).await;
    assert!(watcher.await.unwrap());
    let error = avr.heos_start_error().unwrap();
    assert!(
        matches!(*error, Error::Heos(HeosError::Network { .. })),
        "{error:?}"
    );
}

#[tokio::test]
async fn the_start_does_not_wait_for_heos_that_never_answers() {
    let heos = Fake::start(|line| match name(line) {
        "player/get_players" => Reply::Hang,
        _ => player_here(line),
    })
    .await;
    let http = avr_x_receiver().await;
    let mut config = test_heos_config(heos.port);
    config.command_timeout = Duration::from_secs(3);
    let avr = Arc::new(
        fake_builder(&http, ReceiverType::AvrX)
            // A closed port takes about 2 s to refuse on Windows.
            .web_interface_port(http.port)
            .heos_config(config)
            .connect()
            .await
            .unwrap(),
    );
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    // The status is set before the start returns.
    assert_eq!(*status.borrow(), HeosPlayerStatus::Connecting);
    let report = tokio::time::timeout(Duration::from_secs(1), started.basic_synced())
        .await
        .expect("the start waited for HEOS");
    assert_eq!(report.heos, HeosStart::Started);
    assert_eq!(*status.borrow(), HeosPlayerStatus::Connecting);
    let failed = HeosPlayerStatus::Failed(HeosFailure::Timeout);
    status_is(&mut status, failed).await;
    let error = avr.heos_start_error().unwrap();
    assert!(error.is_timeout(), "{error:?}");
}

/// An `Avr` whose HEOS device never answers the player list, so that the
/// connect of the start does not end by itself during a test.
async fn avr_with_hanging_heos() -> (Arc<Avr>, FakeReceiver, Fake) {
    let heos = Fake::start(|line| match name(line) {
        "player/get_players" => Reply::Hang,
        _ => player_here(line),
    })
    .await;
    let http = avr_x_receiver().await;
    let mut config = test_heos_config(heos.port);
    // Above `WAIT_LIMIT`, so that the connect does not end during a wait.
    config.command_timeout = WAIT_LIMIT * 2;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .heos_config(config)
        .connect()
        .await
        .unwrap();
    (Arc::new(avr), http, heos)
}

#[tokio::test]
async fn a_disconnect_stops_the_connect_of_the_start() {
    let (avr, _http, heos) = avr_with_hanging_heos().await;
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    wait_until("the player list", || heos.count("player/get_players") == 1).await;
    // The connect waits longer than this limit.
    tokio::time::timeout(WAIT_LIMIT, avr.heos_disconnect())
        .await
        .expect("the disconnect waited for the connect");
    assert_eq!(*status.borrow_and_update(), HeosPlayerStatus::Disconnected);
    heos.assert_closes(heos.connections()).await;
    assert!(avr.heos().is_none());
    assert!(avr.heos_start_error().is_none());
    assert!(!status.has_changed().unwrap());
}

#[tokio::test]
async fn dropping_the_avr_stops_the_connect_of_the_start() {
    let (avr, _http, heos) = avr_with_hanging_heos().await;
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    wait_until("the player list", || heos.count("player/get_players") == 1).await;
    let status = avr.watch_heos_status();
    let weak = Arc::downgrade(&avr);
    drop(started);
    drop(avr);
    // The connect of the start does not keep the `Avr`.
    assert!(weak.upgrade().is_none());
    heos.assert_closes(heos.connections()).await;
    assert_eq!(*status.borrow(), HeosPlayerStatus::Disconnected);
}

#[tokio::test]
async fn a_connect_waits_for_the_connect_of_the_start() {
    let calls = counter();
    let heos = Fake::start(move |line| match name(line) {
        "player/get_players" if calls() == 0 => {
            Reply::Paced(Duration::from_millis(300), player_here_lines(line))
        }
        _ => player_here(line),
    })
    .await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    wait_until("the player list", || heos.count("player/get_players") == 1).await;
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    // Two connections: commands and events.
    assert_eq!(heos.connections(), 2);
}

#[tokio::test]
async fn a_failed_connect_returns_its_error() {
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .heos_config(refusing_heos())
        .connect()
        .await
        .unwrap();
    let error = avr.heos_connect().await.unwrap_err();
    assert!(matches!(error, Error::Heos(_)), "{error:?}");
    assert_eq!(
        *avr.watch_heos_status().borrow(),
        HeosPlayerStatus::Failed(HeosFailure::Refused)
    );
    assert!(avr.heos_start_error().is_none());
}

#[tokio::test]
async fn a_disconnect_closes_heos_for_the_player_too() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    let player = avr.heos().unwrap();
    avr.heos_disconnect().await;
    assert_eq!(*status.borrow(), HeosPlayerStatus::Disconnected);
    assert!(avr.heos().is_none());
    assert!(player.client().is_none());
    assert!(matches!(
        player.play_next().await,
        Err(HeosError::NotConnected)
    ));
    // It can be opened again.
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
}

#[tokio::test]
async fn a_bad_argument_is_invalid_also_without_a_connection() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    let player = avr.heos().unwrap();
    avr.heos_disconnect().await;
    let invalid = |result: Result<(), HeosError>| {
        let error = result.unwrap_err();
        assert!(matches!(error, HeosError::InvalidCommand(_)), "{error:?}");
        assert!(error.is_invalid_input() && !error.is_not_sent());
    };
    invalid(player.remove_from_queue(&[]).await);
    invalid(player.play_quick_select(0).await);
    invalid(player.play_quick_select(7).await);
    invalid(player.play_preset(0).await);
    let error = player.queue(Some((5, 2))).await.unwrap_err();
    assert!(matches!(error, HeosError::InvalidCommand(_)), "{error:?}");
    let error = player.favorites(Some((5, 2))).await.unwrap_err();
    assert!(matches!(error, HeosError::InvalidCommand(_)), "{error:?}");
    // A good argument shows the closed connection.
    assert!(matches!(
        player.play_quick_select(1).await,
        Err(HeosError::NotConnected)
    ));
}

#[tokio::test]
async fn a_disconnect_clears_the_error_of_the_start() {
    // No fake listens on the HEOS port.
    let http = avr_x_receiver().await;
    let avr = Arc::new(
        fake_builder(&http, ReceiverType::AvrX)
            .heos_config(refusing_heos())
            .connect()
            .await
            .unwrap(),
    );
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    status_is(&mut status, HeosPlayerStatus::Failed(HeosFailure::Refused)).await;
    assert!(avr.heos_start_error().is_some());
    avr.heos_disconnect().await;
    assert!(avr.heos_start_error().is_none());
    assert_eq!(*status.borrow(), HeosPlayerStatus::Disconnected);
}

/// Tries again after each wait of `waits`, without fast tries.
fn retry_after(waits: &'static [Duration]) -> HeosRetry {
    let mut retry = HeosRetry::default();
    retry.waits = waits;
    retry.fast_window = Duration::ZERO;
    retry
}

/// A local port that refuses connections until a fake starts on it.
fn free_port() -> u16 {
    std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap()
        .port()
}

/// An `Avr` whose HEOS is on `port`, with `retry`. The connect limit is long
/// enough for a refusal on Windows.
async fn avr_retrying(port: u16, retry: HeosRetry) -> (Arc<Avr>, FakeReceiver) {
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .heos_config(refusing_heos_on(port))
        .heos_retry(Some(retry))
        .connect()
        .await
        .unwrap();
    (Arc::new(avr), http)
}

/// Waits until the status is `Failed`, for any reason.
async fn status_failed(status: &mut watch::Receiver<HeosPlayerStatus>) {
    status_matches(status, "Failed", |now| {
        matches!(now, HeosPlayerStatus::Failed(_))
    })
    .await;
}

#[tokio::test]
async fn a_failed_start_tries_again_until_heos_answers() {
    // Long enough to read the next try before it starts.
    const WAITS: &[Duration] = &[Duration::from_millis(500)];
    let port = free_port();
    let (avr, _http) = avr_retrying(port, retry_after(WAITS)).await;
    let mut status = avr.watch_heos_status();
    // The next try is there as soon as the status says that it failed.
    let watcher = {
        let avr = Arc::clone(&avr);
        let mut status = avr.watch_heos_status();
        tokio::spawn(async move {
            let _ = status
                .wait_for(|now| matches!(now, HeosPlayerStatus::Failed(_)))
                .await;
            let error = avr.heos_start_error().is_some();
            (Instant::now(), avr.heos_next_try(), error)
        })
    };
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    let (failed_at, next, error) = watcher.await.unwrap();
    let next = next.expect("the next try");
    assert!(next <= failed_at + WAITS[0], "{next:?}, {failed_at:?}");
    assert!(error);
    // The next try fails too and gives a new next try.
    wait_until("the second try", || {
        avr.heos_next_try().is_some_and(|later| later > next)
    })
    .await;
    let heos = Fake::start_on(&format!("127.0.0.1:{port}"), player_here).await;
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    assert_eq!(avr.heos_next_try(), None);
    assert!(avr.heos_start_error().is_none());
    // Two connections: commands and events.
    assert_eq!(heos.connections(), 2);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_next_try_and_the_error_are_set_while_the_status_says_failed() {
    // Short waits give many tries in the test time.
    const WAITS: &[Duration] = &[Duration::from_millis(1)];
    let (avr, _http) = avr_retrying(free_port(), retry_after(WAITS)).await;
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    status_failed(&mut status).await;
    // The tries run on another thread. A read counts only if the status did
    // not change during it. A refusal takes about 2 s on Windows, so the
    // loop ends after some changes or after a time limit.
    let (mut reads, mut changes) = (0, 0);
    let end = Instant::now() + Duration::from_secs(5);
    while changes < 400 && Instant::now() < end {
        let now = *status.borrow_and_update();
        let next = avr.heos_next_try();
        let error = avr.heos_start_error();
        if status.has_changed().unwrap() {
            changes += 1;
            continue;
        }
        if matches!(now, HeosPlayerStatus::Failed(_)) {
            reads += 1;
            assert!(next.is_some(), "no next try while {now:?}");
            assert!(error.is_some(), "no error while {now:?}");
        }
    }
    assert!(reads > 0, "{reads} reads, {changes} changes");
}

#[tokio::test]
async fn a_disconnect_stops_the_tries_of_the_start() {
    const WAITS: &[Duration] = &[Duration::from_millis(100)];
    let (avr, _http) = avr_retrying(free_port(), retry_after(WAITS)).await;
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    status_failed(&mut status).await;
    avr.heos_disconnect().await;
    assert_eq!(avr.heos_next_try(), None);
    assert_eq!(*status.borrow_and_update(), HeosPlayerStatus::Disconnected);
    // Time for more tries that must not come.
    tokio::time::sleep(WAITS[0] * 3).await;
    assert!(!status.has_changed().unwrap());
}

#[tokio::test]
async fn a_start_while_the_start_waits_to_try_again_does_not_connect() {
    // Longer than the test.
    const WAITS: &[Duration] = &[Duration::from_secs(600)];
    let (avr, _http) = avr_retrying(free_port(), retry_after(WAITS)).await;
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    status_failed(&mut status).await;
    let next = avr.heos_next_try().expect("the next try");
    drop(started);
    let mut again = avr.start_with(options()).await.unwrap();
    assert_eq!(again.basic_synced().await.heos, HeosStart::AlreadyRunning);
    assert_eq!(avr.heos_next_try(), Some(next));
    assert!(matches!(
        *status.borrow_and_update(),
        HeosPlayerStatus::Failed(_)
    ));
}

#[tokio::test]
async fn a_connect_while_the_start_waits_ends_the_tries() {
    // Longer than a refusal on Windows, so the connect runs in the wait.
    const WAITS: &[Duration] = &[Duration::from_secs(5)];
    let port = free_port();
    let (avr, _http) = avr_retrying(port, retry_after(WAITS)).await;
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    status_failed(&mut status).await;
    assert!(avr.heos_next_try().is_some());
    let heos = Fake::start_on(&format!("127.0.0.1:{port}"), player_here).await;
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    assert_eq!(avr.heos_next_try(), None);
    assert_eq!(heos.connections(), 2);
    // The tries ended: after a shutdown, a new start opens HEOS.
    avr.heos().unwrap().client().unwrap().shutdown();
    status_is(&mut status, HeosPlayerStatus::Disconnected).await;
    let mut again = avr.start_with(options()).await.unwrap();
    assert_eq!(again.basic_synced().await.heos, HeosStart::Started);
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    assert_eq!(heos.connections(), 4);
}

#[tokio::test]
async fn a_failed_connect_while_the_start_waits_keeps_the_tries() {
    // Longer than a refusal on Windows, so the connect runs in the wait.
    const WAITS: &[Duration] = &[Duration::from_secs(5)];
    let (avr, _http) = avr_retrying(free_port(), retry_after(WAITS)).await;
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    status_failed(&mut status).await;
    let next = avr.heos_next_try().expect("the next try");
    avr.heos_connect().await.unwrap_err();
    assert!(matches!(
        *status.borrow_and_update(),
        HeosPlayerStatus::Failed(_)
    ));
    // The error of the connect goes to the caller, the tries go on.
    assert!(avr.heos_start_error().is_none());
    assert_eq!(avr.heos_next_try(), Some(next));
}

#[tokio::test]
async fn dropping_the_avr_stops_the_tries_of_the_start() {
    const WAITS: &[Duration] = &[Duration::from_millis(100)];
    let (avr, _http) = avr_retrying(free_port(), retry_after(WAITS)).await;
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    status_failed(&mut status).await;
    let weak = Arc::downgrade(&avr);
    drop(started);
    drop(avr);
    // The tries do not keep the `Avr`.
    assert!(weak.upgrade().is_none());
    // The task of the start drops the link when it ends after the abort.
    status_is(&mut status, HeosPlayerStatus::Disconnected).await;
    // The link is gone, so no task can try again.
    let gone = tokio::time::timeout(WAIT_LIMIT, status.changed()).await;
    assert!(matches!(gone, Ok(Err(_))), "{gone:?}");
}

#[tokio::test]
async fn a_failed_connect_does_not_try_again() {
    const WAITS: &[Duration] = &[Duration::from_millis(100)];
    let (avr, _http) = avr_retrying(free_port(), retry_after(WAITS)).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap_err();
    assert!(matches!(
        *status.borrow_and_update(),
        HeosPlayerStatus::Failed(_)
    ));
    assert_eq!(avr.heos_next_try(), None);
    // Time for a try that must not come.
    tokio::time::sleep(WAITS[0] * 3).await;
    assert!(!status.has_changed().unwrap());
}

#[tokio::test]
async fn a_start_without_retry_does_not_try_again() {
    let http = avr_x_receiver().await;
    let avr = Arc::new(
        fake_builder(&http, ReceiverType::AvrX)
            .heos_config(refusing_heos())
            .heos_retry(None)
            .connect()
            .await
            .unwrap(),
    );
    let mut status = avr.watch_heos_status();
    let mut started = avr.start_with(options()).await.unwrap();
    assert_eq!(started.basic_synced().await.heos, HeosStart::Started);
    status_failed(&mut status).await;
    assert_eq!(avr.heos_next_try(), None);
    status.borrow_and_update();
    // Time for a try that must not come: the first wait of the default.
    tokio::time::sleep(HeosRetry::default().waits[0] * 2).await;
    assert!(!status.has_changed().unwrap());
}

#[tokio::test]
async fn invalid_retry_settings_are_refused_by_the_builder() {
    const ZERO_WAIT: &[Duration] = &[Duration::from_secs(1), Duration::ZERO];
    let http = avr_x_receiver().await;
    let mut empty = HeosRetry::default();
    empty.waits = &[];
    let mut zero_wait = HeosRetry::default();
    zero_wait.waits = ZERO_WAIT;
    let mut zero_interval = HeosRetry::default();
    zero_interval.fast_interval = Duration::ZERO;
    let cases = [
        (empty, ConfigRule::HeosRetryNoWaits),
        (zero_wait, ConfigRule::HeosRetryZeroTime),
        (zero_interval, ConfigRule::HeosRetryZeroTime),
    ];
    for (retry, rule) in cases {
        let error = fake_builder(&http, ReceiverType::AvrX)
            .heos_retry(Some(retry))
            .connect()
            .await
            .unwrap_err();
        assert!(
            matches!(error, Error::InvalidConfig(found) if found == rule),
            "{error:?}"
        );
    }
    assert_no_requests(&http);
    // No fast tries is valid.
    let mut no_fast = HeosRetry::default();
    no_fast.fast_window = Duration::ZERO;
    assert!(no_fast.check().is_ok());
}

#[tokio::test]
async fn dropping_the_avr_closes_heos() {
    let heos = Fake::start(player_here).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    let player = avr.heos().unwrap();
    drop(avr);
    assert!(player.client().is_none());
    assert_eq!(*status.borrow(), HeosPlayerStatus::Disconnected);
    heos.assert_closes(2).await;
}

/// Answers from the recorded data. The commands that change the player get
/// [`echo`]. With `station`, the item is a station that can only play and
/// stop.
fn transport_device(station: bool) -> impl Fn(&str) -> Reply + Send + Sync + 'static {
    move |line| match name(line) {
        "player/set_play_state"
        | "player/play_next"
        | "player/play_previous"
        | "player/set_play_mode" => Reply::Lines(vec![echo(line)]),
        "player/get_now_playing_media" if station => Reply::Lines(vec![now_playing("Song A")]),
        _ => from_data(line),
    }
}

/// A client of `fake` and the player `pid` of it.
async fn player_of(fake: &Fake, pid: PlayerId) -> (Arc<Heos>, HeosPlayer) {
    let heos = Arc::new(
        Heos::connect_with("127.0.0.1", test_heos_config(fake.port))
            .await
            .unwrap(),
    );
    let player = HeosPlayer::of(&heos, pid);
    (heos, player)
}

#[tokio::test]
async fn play_pause_plays_a_stopped_player_and_pauses_a_playing_one() {
    let fake = Fake::start(transport_device(false)).await;
    let (_heos, player) = player_of(&fake, PID).await;
    assert_eq!(player.play_pause().await.unwrap(), PlayState::Play);
    fake.push(event("player_state_changed", "pid=1234567&state=play"));
    wait_until("the play state Play", || {
        player.with_state(|state| state.play_state) == Some(Some(PlayState::Play))
    })
    .await;
    assert_eq!(player.play_pause().await.unwrap(), PlayState::Pause);
    let sent: Vec<_> = fake
        .seen()
        .into_iter()
        .filter(|line| name(line) == "player/set_play_state")
        .collect();
    assert_eq!(
        sent,
        [
            "heos://player/set_play_state?pid=1234567&state=play",
            "heos://player/set_play_state?pid=1234567&state=pause",
        ]
    );
}

#[tokio::test]
async fn controls_of_the_item_refuse_transport_commands() {
    let fake = Fake::start(transport_device(true)).await;
    let (_heos, player) = player_of(&fake, PID).await;
    fake.push(event("player_state_changed", "pid=1234567&state=play"));
    wait_until("the play state Play", || {
        player.with_state(|state| state.play_state) == Some(Some(PlayState::Play))
    })
    .await;
    let not_possible = |error: HeosError| {
        assert!(matches!(error, HeosError::NotPossible { .. }), "{error:?}");
        assert!(error.is_not_possible() && !error.is_not_sent());
    };
    not_possible(player.play_pause().await.unwrap_err());
    not_possible(player.play_next().await.unwrap_err());
    not_possible(player.play_previous().await.unwrap_err());
    for command in [
        "player/set_play_state",
        "player/play_next",
        "player/play_previous",
    ] {
        assert_eq!(fake.count(command), 0, "{command}");
    }
}

#[tokio::test]
async fn repeat_and_shuffle_keep_the_other_mode() {
    let fake = Fake::start(transport_device(false)).await;
    let (_heos, player) = player_of(&fake, PID).await;
    player.set_repeat(RepeatMode::OnAll).await.unwrap();
    player.set_shuffle(true).await.unwrap();
    let sent: Vec<_> = fake
        .seen()
        .into_iter()
        .filter(|line| name(line) == "player/set_play_mode")
        .collect();
    assert_eq!(
        sent,
        [
            "heos://player/set_play_mode?pid=1234567&repeat=on_all&shuffle=off",
            "heos://player/set_play_mode?pid=1234567&repeat=on_all&shuffle=on",
        ]
    );
}

#[tokio::test]
async fn a_player_that_is_not_known_allows_transport_but_not_one_mode() {
    let fake = Fake::start(transport_device(true)).await;
    let (_heos, player) = player_of(&fake, PlayerId(1)).await;
    let unknown = |error: HeosError| {
        assert!(matches!(error, HeosError::StateUnknown { .. }), "{error:?}");
        assert!(error.is_state_unknown() && !error.is_not_sent());
    };
    unknown(player.set_repeat(RepeatMode::Off).await.unwrap_err());
    unknown(player.set_shuffle(false).await.unwrap_err());
    assert_eq!(fake.count("player/set_play_mode"), 0);
    player.play_next().await.unwrap();
    assert_eq!(player.play_pause().await.unwrap(), PlayState::Play);
}

#[tokio::test]
async fn a_dropped_client_closes_a_player_of_it() {
    let fake = Fake::start(transport_device(false)).await;
    let (heos, player) = player_of(&fake, PID).await;
    drop(heos);
    assert!(matches!(
        player.play_pause().await,
        Err(HeosError::NotConnected)
    ));
    fake.assert_closes(2).await;
}

#[tokio::test]
async fn heos_is_in_use_while_network_audio_has_a_player_item() {
    let fake = Fake::start(transport_device(false)).await;
    let (heos, _player) = player_of(&fake, PID).await;
    let mut state = State::new(false);
    let mut apply = |line: &str| {
        state.apply_message(&Message::parse(line).unwrap());
        state.clone()
    };
    apply("ZMON");
    // Bluetooth counts as network audio, so only the player tells.
    let bluetooth = apply("SIBT");
    let net = apply("SINET");
    let main_off = apply("ZMOFF");
    let net_again = apply("ZMON");
    let stopped = heos.player(PID).unwrap();
    // The recorded player is stopped and keeps its last item, which a stop
    // hides.
    assert_eq!(stopped.play_state, Some(PlayState::Stop));
    assert!(!heos_in_use(&net, &stopped));
    assert!(!heos_in_use(&bluetooth, &stopped));
    fake.push(event("player_state_changed", "pid=1234567&state=pause"));
    wait_until("the pause state", || {
        heos.player(PID).unwrap().play_state == Some(PlayState::Pause)
    })
    .await;
    let paused = heos.player(PID).unwrap();
    assert!(heos_in_use(&net, &paused));
    assert!(heos_in_use(&net_again, &paused));
    // The player can play for zone 2 while the main zone is in standby.
    assert!(!heos_in_use(&main_off, &paused));
    let cd = apply("SICD");
    assert!(!heos_in_use(&cd, &paused));
    let mut unknown = paused;
    unknown.play_state = None;
    // While the play state is not known, the item counts.
    assert!(heos_in_use(&net, &unknown));
    unknown.now_playing = None;
    assert!(!heos_in_use(&net, &unknown));
}

/// Answers from the recorded data, with the player here and this version.
fn lines_with_version(line: &str, version: &str) -> Vec<String> {
    let version = format!(r#""version": "{version}""#);
    player_here_lines(line)
        .into_iter()
        .map(|line| line.replace(r#""version": "3.139.173""#, &version))
        .collect()
}

#[tokio::test]
async fn the_firmware_has_the_trimmed_heos_version() {
    let heos = Fake::start(|line| Reply::Lines(lines_with_version(line, " 4.0.1 "))).await;
    let (avr, _http) = avr_with(&heos).await;
    assert_eq!(avr.firmware().heos, None);
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    assert_eq!(avr.firmware().heos.as_deref(), Some("4.0.1"));
}

#[tokio::test]
async fn a_blank_heos_version_gives_no_firmware() {
    let heos = Fake::start(|line| Reply::Lines(lines_with_version(line, " "))).await;
    let (avr, _http) = avr_with(&heos).await;
    let mut status = avr.watch_heos_status();
    avr.heos_connect().await.unwrap();
    status_is(&mut status, HeosPlayerStatus::Ready(PID)).await;
    assert_eq!(avr.firmware().heos, None);
}
