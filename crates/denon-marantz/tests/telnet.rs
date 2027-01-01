//! The telnet connection against a fake telnet port.

#![cfg(feature = "telnet")]
#![allow(clippy::unwrap_used, reason = "test code")]

mod common;
#[path = "../../denon-marantz-heos/tests/common/local.rs"]
mod local;

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use common::{
    AUDIO_PAGE, AVR_X_DIRAC_INFO, AVR_X_INFO, AVR_X_OUTPUT_SETTINGS_INFO, AVR_X_SETTINGS_INFO,
    CHANNEL_LEVELS_PAGE, DISTANCES_PAGE, FakeTelnet, LOOPBACK, LOOPBACK_V6, LogBuffer, Reply,
    TUNER_PAGE, WAIT_LIMIT, appcommand0300_answer, assert_no_requests, avr_x_receiver,
    avr_x_receiver_on, avr_x_receiver_with_info, avr_x_receiver_with_pages, contains, count_lines,
    fake_builder, fake_group_queries, fake_receiver_gets, local_builder, output_settings_item,
    quick_follow_up, receiver_with_audyssey, receiver_with_info_and_signal_answers, src,
    test_telnet_config, wait_until,
};
use denon_marantz::{
    Argument, Ask, AskWait, Avr, AvrBuilder, Blocker, Command, ConfigRule, Error, Feature,
    PageStatus, Probe, Query, QueryGroup, QuerySet, SettingStatus, SkipReason, Source,
    TelnetConfig, TelnetEvent, TelnetStatus, Toggle, ToneBlocker,
};
use denon_marantz_proto::telnet::{
    Event, EventZone, MAX_LINE_LEN, SignalMisses, group_queries, is_query_line, state_queries,
};
use denon_marantz_proto::{
    AUDIO_CHANNELS_PATH, AudioRestorer, AudysseyDsx, Auro3dMode, AuroMatic3dPreset, AutoStandby,
    BluetoothOutputMode, Brand, Channel, ChannelLevel, ContainmentAmount, DabDrc, DabStationOrder,
    DeviceFeature, DeviceFeatures, DigitalCodec, DimmerMode, DiracFilter, DynamicCompression,
    DynamicVolume, EcoMode, FrontSpeakers, HdRadioBand, HdTuningMode, HdmiAudioDecode, HdmiOutput,
    HdmiUpscaler, Illumination, InputMode, Mdax, MultiEq, MuteLevel, NoiseReduction, PanelLock,
    PictureMode, PliizHeightGain, Power, PowerOnVolume, PresetForm, ProLogicMode, ReceiverType,
    ReferenceLevelOffset, RemoteKey, RoomSize, Setting, Sleep, SoundModeGroup, SoundSettingValue,
    SpeakerPreset, SpecGeneration, SurroundBackMode, ToneLevel, Trigger, TunerBand, TunerBands,
    TunerFrequency, TunerInfo, TunerMode, VIDEO_SIGNAL_PATH, ValueRange, VideoProcessingMode,
    Volume, VolumeDisplay, VolumeMode, Zone, ZoneChannelMode, ZoneHdmiAudio,
};
use tokio::time::timeout;

/// [`test_telnet_config`] with all query groups and a short `answer_quiet`.
fn telnet_config(port: u16) -> TelnetConfig {
    let mut config = test_telnet_config(port);
    config.answer_quiet = Duration::from_millis(200);
    config.query_groups = QueryGroup::DEFAULT_ORDER;
    config
}

/// [`telnet_config`] with only the query groups of the start.
fn start_order_config(port: u16) -> TelnetConfig {
    let mut config = telnet_config(port);
    config.query_groups = QueryGroup::START_ORDER;
    config
}

/// An `Avr` with a telnet connection to the port of `config`.
async fn connected(config: TelnetConfig) -> (Avr, common::Fake) {
    connected_with_pause(config, Duration::ZERO).await
}

/// An `Avr` with a telnet connection to the port of `config` and the pause
/// after a command.
async fn connected_with_pause(config: TelnetConfig, pause: Duration) -> (Avr, common::Fake) {
    connected_with(config, |builder| builder.background_pause(pause)).await
}

/// An `Avr` with a telnet connection to the port of `config`, with `build`
/// applied to its builder.
async fn connected_with(
    config: TelnetConfig,
    build: impl FnOnce(AvrBuilder) -> AvrBuilder,
) -> (Avr, common::Fake) {
    let http = avr_x_receiver().await;
    let avr = build(fake_builder(&http, ReceiverType::AvrX))
        .telnet_config(config)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    (avr, http)
}

async fn status_is(avr: &Avr, wanted: TelnetStatus) {
    let mut status = avr.telnet_status();
    timeout(WAIT_LIMIT, status.wait_for(|status| *status == wanted))
        .await
        .unwrap_or_else(|_| panic!("timed out waiting for {wanted:?}"))
        .unwrap();
}

/// Checks that `error` is [`Error::NumberOutOfRange`] for `what`.
#[track_caller]
fn assert_out_of_range(error: &Error, what: Argument) {
    assert!(
        matches!(error, Error::NumberOutOfRange { what: named } if *named == what),
        "{error:?}"
    );
}

/// Checks that `error` is [`Error::InvalidCommand`] for text that is empty or
/// has a control character.
#[track_caller]
fn assert_invalid_text(error: &Error) {
    assert!(
        matches!(
            error,
            Error::InvalidCommand(denon_marantz_proto::Error::InvalidCommandText)
        ),
        "{error:?}"
    );
}

#[tokio::test]
async fn an_audyssey_command_over_http_is_not_read_while_telnet_is_open() {
    // A blank answer would clear what telnet reported, and telnet reports the
    // change itself. Tone control is still read.
    const PAGES: &[(&str, &[u8])] = &[
        ("/goform/formiPhoneAppDirect.xml?PSDYNEQ%20ON", b""),
        ("/goform/formiPhoneAppDirect.xml?PSBAS%20UP", b""),
    ];
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver_with_pages(AVR_X_INFO, PAGES).await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .follow_up_read(Some(quick_follow_up()))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    status_is(&avr, TelnetStatus::Connected).await;
    let asked = |text: &str| {
        http.requests()
            .iter()
            .filter(|seen| contains(&seen.body, text))
            .count()
    };
    avr.http_send(Zone::Main, Command::DynamicEq(true))
        .await
        .unwrap();
    avr.http_send(Zone::Main, Command::BassUp).await.unwrap();
    wait_until("the tone read", || asked("GetToneControl") > 0).await;
    assert_eq!(asked("GetAudyssey"), 0);
}

#[tokio::test]
async fn settings_commands_over_http_read_no_settings_while_telnet_is_open() {
    const PAGES: &[(&str, &[u8])] = &[
        ("/goform/formiPhoneAppDirect.xml?PSCINEMA%20EQ.OFF", b""),
        ("/goform/formiPhoneAppDirect.xml?SIGAME", b""),
    ];
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver_with_pages(AVR_X_SETTINGS_INFO, PAGES).await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .follow_up_read(Some(quick_follow_up()))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    status_is(&avr, TelnetStatus::Connected).await;
    let asked = |text: &str| {
        http.requests()
            .iter()
            .filter(|seen| contains(&seen.body, text))
            .count()
    };
    avr.http_send(Zone::Main, Command::Raw("PSCINEMA EQ.OFF"))
        .await
        .unwrap();
    avr.http_send(Zone::Main, Command::SelectSource(&Source::Game))
        .await
        .unwrap();
    // Longer than the reads after the commands take.
    tokio::time::sleep(Duration::from_millis(500)).await;
    assert_eq!(asked("GetSurroundParameter") + asked("GetRestorerMode"), 0);
}

#[tokio::test]
async fn send_uses_telnet_while_it_is_open_and_http_otherwise() {
    const PAGES: &[(&str, &[u8])] = &[("/goform/formiPhoneAppDirect.xml?MVUP", b"")];
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver_with_pages(AVR_X_INFO, PAGES).await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .follow_up_read(None)
        .connect()
        .await
        .unwrap();
    let http_commands = || {
        http.requests()
            .iter()
            .filter(|seen| seen.path.starts_with("/goform/formiPhoneAppDirect"))
            .count()
    };
    // Telnet is not open yet.
    avr.send(Zone::Main, Command::VolumeUp).await.unwrap();
    assert_eq!(http_commands(), 1);
    assert!(!telnet.was_sent("MVUP"));

    avr.telnet_connect().await.unwrap();
    status_is(&avr, TelnetStatus::Connected).await;
    avr.send(Zone::Main, Command::VolumeUp).await.unwrap();
    wait_until("the command on telnet", || telnet.was_sent("MVUP")).await;
    assert_eq!(http_commands(), 1);

    avr.telnet_disconnect().await;
    avr.zone(Zone::Main).unwrap().volume_up().await.unwrap();
    assert_eq!(http_commands(), 2);
}

#[tokio::test]
#[expect(
    clippy::disallowed_methods,
    reason = "a plain socket that connects without the shared helper"
)]
async fn a_dropped_socket_is_a_plain_close_for_the_fake() {
    let telnet = FakeTelnet::start().await;
    let socket = tokio::net::TcpStream::connect(("127.0.0.1", telnet.port))
        .await
        .unwrap();
    drop(socket);
    wait_until("the close", || telnet.closed_by_client() == 1).await;
    assert_eq!(telnet.graceful(), 0);
    let dropped = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| drop(telnet)));
    assert!(
        dropped.is_err_and(|panic| common::is_plain_close_panic(&*panic)),
        "the fake did not see the plain close"
    );
}

#[tokio::test]
async fn a_connect_during_a_disconnect_stays_connected() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    status_is(&avr, TelnetStatus::Connected).await;
    let ((), connect) = tokio::join!(avr.telnet_disconnect(), avr.telnet_connect());
    connect.unwrap();
    wait_until("the second connection", || telnet.connections() == 2).await;
    // The old task has ended and did not overwrite the status.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(*avr.telnet_status().borrow(), TelnetStatus::Connected);
}

#[tokio::test]
async fn a_connect_after_a_dropped_disconnect_opens_a_new_connection() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    status_is(&avr, TelnetStatus::Connected).await;
    // The disconnect tells the task to stop, then its future is dropped
    // while the task still runs.
    tokio::select! {
        biased;
        () = avr.telnet_disconnect() => {}
        () = std::future::ready(()) => {}
    }
    avr.telnet_connect().await.unwrap();
    wait_until("the second connection", || telnet.connections() == 2).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(*avr.telnet_status().borrow(), TelnetStatus::Connected);
    telnet.assert_closes(1).await;
}

#[tokio::test]
async fn dropping_the_avr_after_a_dropped_disconnect_closes_gracefully() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    status_is(&avr, TelnetStatus::Connected).await;
    // The task is told to stop, then the `Avr` is dropped while the task
    // closes the connection.
    tokio::select! {
        biased;
        () = avr.telnet_disconnect() => {}
        () = std::future::ready(()) => {}
    }
    tokio::time::sleep(Duration::from_millis(10)).await;
    drop(avr);
    telnet.assert_closes(1).await;
}

#[tokio::test]
async fn events_change_the_state() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    status_is(&avr, TelnetStatus::Connected).await;

    telnet.send(b"MV435\rMUON\rZ2ON\rSIGAME\rMSDOLBY  ATMOS\r");
    wait_until("the events", || {
        avr.snapshot().zone(Zone::Main).sound_mode.is_some()
    })
    .await;
    let state = avr.snapshot();
    let main = state.zone(Zone::Main);
    assert_eq!(main.volume.map(Volume::db), Some(-36.5));
    assert_eq!(main.muted, Some(true));
    assert_eq!(main.source, Some(Source::Game));
    assert_eq!(main.sound_mode.as_deref(), Some("DOLBY ATMOS"));
    assert_eq!(state.zone(Zone::Zone2).power, Some(Power::On));
}

#[tokio::test]
async fn a_line_split_over_several_reads_is_joined() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    telnet.send(b"MV4");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(avr.snapshot().zone(Zone::Main).volume, None);
    telnet.send(b"35\r");
    wait_until("the volume", || {
        avr.snapshot().zone(Zone::Main).volume.is_some()
    })
    .await;
    assert_eq!(
        avr.snapshot().zone(Zone::Main).volume.map(Volume::db),
        Some(-36.5)
    );
}

#[tokio::test]
async fn garbage_does_not_end_the_connection() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    telnet.send(b"\xff\xfe\r\rXX\rP\rMV435\r");
    wait_until("the volume", || {
        avr.snapshot().zone(Zone::Main).volume.is_some()
    })
    .await;
    assert_eq!(telnet.connections(), 1);
}

#[tokio::test]
async fn changes_and_events_are_published() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    let mut changes = avr.changes();
    let mut events = avr.telnet_events();
    avr.telnet_connect().await.unwrap();

    telnet.send(b"SIGAME\r");
    let change = timeout(WAIT_LIMIT, changes.recv()).await.unwrap().unwrap();
    assert_eq!(
        (change.zone, change.setting),
        (Some(Zone::Main), Setting::Source)
    );
    let event = timeout(WAIT_LIMIT, events.recv()).await.unwrap().unwrap();
    assert_eq!(
        event,
        TelnetEvent {
            zone: EventZone::Main,
            event: Event::Si,
            parameter: "GAME".into(),
        }
    );

    // The same source again is an event but not a change.
    telnet.send(b"SIGAME\rMUON\r");
    let change = timeout(WAIT_LIMIT, changes.recv()).await.unwrap().unwrap();
    assert_eq!(change.setting, Setting::Muted);
    let event = timeout(WAIT_LIMIT, events.recv()).await.unwrap().unwrap();
    assert_eq!(event.event, Event::Si);
}

#[tokio::test]
async fn repeated_events_from_a_query_are_left_out() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    let mut events = avr.telnet_events();
    avr.telnet_connect().await.unwrap();

    telnet.send(b"SSINFSIGRES I 4K\rSSINFSIGRES I 4K\rSSINFSIGRES I 8K\r");
    for expected in ["INFSIGRES I 4K", "INFSIGRES I 8K"] {
        let event = timeout(WAIT_LIMIT, events.recv()).await.unwrap().unwrap();
        assert_eq!(&*event.parameter, expected);
    }
    assert!(
        timeout(Duration::from_millis(150), events.recv())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn telnet_and_http_agree_on_values() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    // The same sound mode in the way each source writes it.
    telnet.send(b"MSDOLBY ATMOS\rMV435\r");
    wait_until("the events", || {
        avr.snapshot().zone(Zone::Main).volume.is_some()
    })
    .await;
    let mut changes = avr.changes();
    avr.update().await.unwrap();
    let mut seen = Vec::new();
    while let Ok(change) = changes.try_recv() {
        seen.push((change.zone, change.setting));
    }
    assert!(
        !seen.contains(&(Some(Zone::Main), Setting::SoundMode)),
        "{seen:?}"
    );
    assert!(
        !seen.contains(&(Some(Zone::Main), Setting::Volume)),
        "{seen:?}"
    );
    assert!(
        seen.contains(&(Some(Zone::Main), Setting::Power)),
        "{seen:?}"
    );
}

/// An `AppCommand0300.xml` answer with blank Audyssey values. A receiver
/// that is calibrated with Dirac answers so.
fn blank_audyssey_answer() -> String {
    appcommand0300_answer(
        "<param name=\"dynamiceq\" control=\"0\"></param>\
        <param name=\"reflevoffset\" control=\"0\"></param>\
        <param name=\"dynamicvol\" control=\"0\"></param>\
        <param name=\"multeq\" control=\"0\"></param>",
    )
}

/// Opens telnet and lets the fake receiver report the Audyssey values.
async fn report_audyssey_on_telnet(avr: &Avr, telnet: &FakeTelnet) {
    avr.telnet_connect().await.unwrap();
    status_is(avr, TelnetStatus::Connected).await;
    telnet.send(b"PSDYNEQ OFF\rPSMULTEQ:OFF\rPSREFLEV 0\rPSDYNVOL OFF\r");
    wait_until("the events", || {
        avr.snapshot().device().dynamic_volume.is_some()
    })
    .await;
}

/// Checks that the state has the values of [`report_audyssey_on_telnet`].
fn assert_telnet_audyssey_values(avr: &Avr) {
    let state = avr.snapshot();
    let device = state.device();
    assert_eq!(device.dynamic_eq, Some(false));
    assert_eq!(device.multi_eq, Some(MultiEq::Off));
    assert_eq!(
        device.reference_level_offset,
        Some(ReferenceLevelOffset::Db0)
    );
    assert_eq!(device.dynamic_volume, Some(DynamicVolume::Off));
}

#[tokio::test]
async fn blank_audyssey_values_over_http_keep_the_telnet_values() {
    let telnet = FakeTelnet::start().await;
    let answer: &'static str = Box::leak(blank_audyssey_answer().into_boxed_str());
    let http = receiver_with_audyssey(Some(answer), true).await;
    let avr = fake_builder(&http, ReceiverType::AvrX2016)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    report_audyssey_on_telnet(&avr, &telnet).await;

    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    assert_telnet_audyssey_values(&avr);
}

#[tokio::test]
async fn blank_audyssey_values_keep_the_telnet_values_if_telnet_opens_during_the_request() {
    let telnet = FakeTelnet::start().await;
    // The receiver answers the request when the flag is set.
    let release = Arc::new(AtomicBool::new(false));
    let held = Arc::clone(&release);
    let answer = blank_audyssey_answer().into_bytes();
    let http = receiver_with_info_and_signal_answers(AVR_X_INFO, true, move |_| {
        Reply::Held(Arc::clone(&held), answer.clone())
    })
    .await;
    let avr = fake_builder(&http, ReceiverType::AvrX2016)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    let avr = Arc::new(avr);
    let known = http.requests().len();
    let reader = Arc::clone(&avr);
    let read = tokio::spawn(async move { reader.update_signal_and_settings().await });
    wait_until("the request", || http.requests().len() > known).await;
    report_audyssey_on_telnet(&avr, &telnet).await;
    release.store(true, Ordering::SeqCst);

    assert_eq!(read.await.unwrap().unwrap(), PageStatus::Read);
    assert_telnet_audyssey_values(&avr);
}

#[tokio::test]
async fn blank_audyssey_values_after_a_command_keep_the_telnet_values_if_telnet_opens_then() {
    let telnet = FakeTelnet::start().await;
    // The receiver answers the request when the flag is set.
    let release = Arc::new(AtomicBool::new(false));
    let held = Arc::clone(&release);
    let answer = blank_audyssey_answer().into_bytes();
    let http = receiver_with_info_and_signal_answers(AVR_X_INFO, true, move |_| {
        Reply::Held(Arc::clone(&held), answer.clone())
    })
    .await;
    let avr = fake_builder(&http, ReceiverType::AvrX2016)
        .telnet_config(telnet_config(telnet.port))
        .follow_up_read(Some(quick_follow_up()))
        .connect()
        .await
        .unwrap();
    let known = http.requests().len();
    let audyssey_reads = || {
        common::bodies_after(&http, known, |seen| {
            seen.path == "/goform/AppCommand0300.xml" && contains(&seen.body, "GetAudyssey")
        })
        .len()
    };
    // Telnet is not open, so the command goes over HTTP and a read follows.
    avr.http_send(Zone::Main, Command::DynamicEq(true))
        .await
        .unwrap();
    wait_until("the read after the command", || audyssey_reads() == 1).await;
    report_audyssey_on_telnet(&avr, &telnet).await;
    release.store(true, Ordering::SeqCst);

    // The blank answer changes nothing.
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(audyssey_reads(), 1);
    assert_telnet_audyssey_values(&avr);
}

#[tokio::test]
async fn a_blank_hdmi_output_over_http_keeps_the_telnet_value() {
    let telnet = FakeTelnet::start().await;
    let answer = appcommand0300_answer("").replace("</rx>", &(output_settings_item("") + "</rx>"));
    let http = receiver_with_info_and_signal_answers(AVR_X_OUTPUT_SETTINGS_INFO, true, move |_| {
        Reply::Body(answer.clone().into_bytes())
    })
    .await;
    let avr = fake_builder(&http, ReceiverType::AvrX2016)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    status_is(&avr, TelnetStatus::Connected).await;
    telnet.send(b"VSMONI2\r");
    wait_until("the event", || {
        avr.snapshot().device().video_settings.hdmi_output.is_some()
    })
    .await;

    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    assert_eq!(
        avr.snapshot().device().video_settings.hdmi_output,
        Some(HdmiOutput::Hdmi2)
    );
}

#[tokio::test]
async fn the_connection_is_opened_again_after_it_is_lost() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    status_is(&avr, TelnetStatus::Connected).await;

    telnet.close();
    status_is(&avr, TelnetStatus::Disconnected).await;
    status_is(&avr, TelnetStatus::Connected).await;
    wait_until("the second connection", || telnet.connections() == 2).await;

    telnet.send(b"MV435\r");
    wait_until("the volume", || {
        avr.snapshot().zone(Zone::Main).volume.is_some()
    })
    .await;
}

/// An `Avr` whose telnet port accepted one connection and is then closed,
/// with these waits. Gives the fake web interface and the address to open
/// the port again.
async fn closed_after_one_connection(
    reconnect_min: Duration,
    reconnect_max: Duration,
) -> (Avr, common::Fake, std::net::SocketAddr) {
    let listener = common::listener(LOOPBACK).await;
    let address = listener.local_addr().unwrap();
    // No fake of another test gets the port after the listener is dropped.
    common::port_left(address.port());
    let mut config = telnet_config(address.port());
    // A refused try ends within this time on every system.
    config.connect_timeout = Duration::from_millis(200);
    config.reconnect_min = reconnect_min;
    config.reconnect_max = reconnect_max;
    // The listener ends after the first connection, so the port is closed.
    let first = tokio::spawn(async move { listener.accept().await.unwrap().0 });
    let (avr, http) = connected(config).await;
    drop(first.await.unwrap());
    status_is(&avr, TelnetStatus::Disconnected).await;
    (avr, http, address)
}

#[tokio::test]
async fn telnet_connect_ends_the_wait_to_connect_again() {
    let (avr, _http, address) =
        closed_after_one_connection(Duration::from_millis(500), Duration::from_secs(30)).await;

    // Tries at 0.5 s and at most 1.7 s fail, each within 0.2 s. The task
    // then waits 2 s.
    tokio::time::sleep(Duration::from_millis(2300)).await;
    let listener = tokio::net::TcpListener::bind(address).await.unwrap();
    avr.telnet_connect().await.unwrap();
    // With the call, the try comes within 0.1 s. Without it, 1.2 s or more
    // from now.
    let _second = timeout(Duration::from_secs(1), listener.accept())
        .await
        .expect("the call ends the wait")
        .unwrap();
    status_is(&avr, TelnetStatus::Connected).await;
}

#[tokio::test]
async fn calls_in_a_loop_do_not_make_a_tight_loop_of_tries() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz=debug");
    let (avr, _http, _address) =
        closed_after_one_connection(Duration::from_millis(200), Duration::from_secs(10)).await;

    let start = tokio::time::Instant::now();
    while start.elapsed() < Duration::from_millis(1500) {
        avr.telnet_connect().await.unwrap();
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    // At most one try per 0.2 s.
    let tries = logs.text().matches("telnet reconnect failed").count();
    assert!((1..=9).contains(&tries), "{tries} tries");
}

#[tokio::test]
async fn telnet_connect_keeps_the_first_wait_to_connect_again() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.reconnect_min = Duration::from_secs(1);
    config.reconnect_max = Duration::from_secs(2);
    let (avr, _http) = connected(config).await;

    telnet.close();
    status_is(&avr, TelnetStatus::Disconnected).await;
    avr.telnet_connect().await.unwrap();
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(telnet.connections(), 1, "no try before reconnect_min");
    wait_until("the second connection", || telnet.connections() == 2).await;
}

#[tokio::test]
async fn a_call_while_connected_does_not_end_a_later_wait() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.reconnect_max = Duration::from_secs(2);
    config.stable_after = Duration::from_secs(10);
    let (avr, _http) = connected(config).await;
    status_is(&avr, TelnetStatus::Connected).await;
    // Waits of 50, 100, 200 and 400 ms.
    for _ in 0..4 {
        telnet.close();
    }
    wait_until("the fifth connection", || telnet.connections() == 5).await;

    avr.telnet_connect().await.unwrap();
    let start = tokio::time::Instant::now();
    telnet.close();
    wait_until("the sixth connection", || telnet.connections() == 6).await;
    // The fifth connection was short, so the wait is 800 ms. A kept call
    // would end it after 50 ms.
    assert!(
        start.elapsed() >= Duration::from_millis(750),
        "{:?}",
        start.elapsed()
    );
}

#[tokio::test]
async fn short_connections_keep_the_shortest_wait_by_default() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.reconnect_max = Duration::from_secs(2);
    let (avr, _http) = connected(config).await;
    status_is(&avr, TelnetStatus::Connected).await;

    let start = tokio::time::Instant::now();
    for _ in 0..5 {
        telnet.close();
    }
    wait_until("the sixth connection", || telnet.connections() == 6).await;
    // Five waits of 50 ms. Growing waits would take 1.55 s.
    assert!(
        start.elapsed() < Duration::from_millis(1000),
        "{:?}",
        start.elapsed()
    );
}

#[tokio::test]
async fn short_connections_make_the_wait_grow() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.reconnect_max = Duration::from_secs(1);
    config.stable_after = Duration::from_secs(10);
    let (avr, _http) = connected(config).await;
    status_is(&avr, TelnetStatus::Connected).await;

    // The first connection and the next three are closed at once.
    let start = tokio::time::Instant::now();
    for _ in 0..4 {
        telnet.close();
    }
    wait_until("the fifth connection", || telnet.connections() == 5).await;
    // Waits of 50, 100, 200 and 400 ms. With a reset after each short
    // connection, the four waits would take 200 ms.
    assert!(
        start.elapsed() >= Duration::from_millis(750),
        "{:?}",
        start.elapsed()
    );
}

#[tokio::test]
async fn a_connection_that_lasts_starts_the_wait_again() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.reconnect_max = Duration::from_secs(2);
    config.stable_after = Duration::from_millis(300);
    let (avr, _http) = connected(config).await;
    status_is(&avr, TelnetStatus::Connected).await;
    // Waits of 50, 100, 200, 400 and 800 ms.
    for _ in 0..5 {
        telnet.close();
    }
    wait_until("the sixth connection", || telnet.connections() == 6).await;

    // The sixth connection lasts longer than `stable_after`.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let start = tokio::time::Instant::now();
    telnet.close();
    wait_until("the seventh connection", || telnet.connections() == 7).await;
    // 50 ms, not the 1.6 s that would follow a short connection.
    assert!(
        start.elapsed() < Duration::from_millis(1200),
        "{:?}",
        start.elapsed()
    );
}

#[tokio::test]
async fn the_connection_is_kept_alive_with_a_query() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.keep_alive = Duration::from_millis(100);
    let (_avr, _http) = connected(config).await;
    wait_until("the first query", || telnet.was_sent("PW?")).await;

    // The receiver answers, so the connection counts as alive.
    telnet.send(b"PWON\r");
    wait_until("the second query", || telnet.count_sent("PW?") == 2).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert_eq!(telnet.connections(), 1);
}

#[tokio::test]
async fn a_silent_connection_is_replaced() {
    let telnet = FakeTelnet::start().await;
    // The client drops a lost connection without a graceful close.
    telnet.allow_plain_close();
    let mut config = telnet_config(telnet.port);
    config.keep_alive = Duration::from_millis(100);
    let (_avr, _http) = connected(config).await;
    wait_until("a new connection", || telnet.connections() >= 2).await;
    wait_until("the client to close", || telnet.closed_by_client() >= 1).await;
}

const NO_ANSWER_WARNING: &str = "the receiver does not answer on telnet; it may need a restart";

#[tokio::test]
async fn two_silent_connections_in_a_row_log_one_warning() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz=warn");
    let telnet = FakeTelnet::start().await;
    telnet.allow_plain_close();
    let mut config = telnet_config(telnet.port);
    config.keep_alive = Duration::from_millis(100);
    let (_avr, _http) = connected(config).await;
    wait_until("the second connection", || telnet.connections() >= 2).await;
    assert!(!logs.text().contains(NO_ANSWER_WARNING), "{}", logs.text());
    // The second silent end logs the warning, the ones after it do not.
    wait_until("the fourth connection", || telnet.connections() >= 4).await;
    assert_eq!(
        logs.text().matches(NO_ANSWER_WARNING).count(),
        1,
        "{}",
        logs.text()
    );
}

#[tokio::test]
async fn data_between_silent_connections_resets_the_warning_count() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz=warn");
    let telnet = FakeTelnet::start().await;
    telnet.allow_plain_close();
    let mut config = telnet_config(telnet.port);
    config.keep_alive = Duration::from_millis(100);
    let (_avr, _http) = connected(config).await;
    wait_until("the second connection", || telnet.connections() >= 2).await;
    telnet.send(b"PWON\r");
    wait_until("the third connection", || telnet.connections() >= 3).await;
    assert!(!logs.text().contains(NO_ANSWER_WARNING), "{}", logs.text());
    wait_until("the warning", || logs.text().contains(NO_ANSWER_WARNING)).await;
}

#[tokio::test]
async fn a_closed_connection_resets_the_warning_count() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz=warn");
    let telnet = FakeTelnet::start().await;
    telnet.allow_plain_close();
    let mut config = telnet_config(telnet.port);
    config.keep_alive = Duration::from_millis(100);
    let (_avr, _http) = connected(config).await;
    wait_until("the second connection", || telnet.connections() >= 2).await;
    telnet.close();
    wait_until("the fourth connection", || telnet.connections() >= 4).await;
    assert!(!logs.text().contains(NO_ANSWER_WARNING), "{}", logs.text());
    wait_until("the warning", || logs.text().contains(NO_ANSWER_WARNING)).await;
}

#[tokio::test]
async fn disconnect_stops_the_task() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    status_is(&avr, TelnetStatus::Connected).await;

    avr.telnet_disconnect().await;
    status_is(&avr, TelnetStatus::Disconnected).await;
    telnet.assert_closes(1).await;
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(
        telnet.connections(),
        1,
        "no new connection after disconnect"
    );

    avr.telnet_connect().await.unwrap();
    status_is(&avr, TelnetStatus::Connected).await;
    wait_until("the second connection", || telnet.connections() == 2).await;
}

#[tokio::test]
async fn connecting_twice_opens_one_connection() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    avr.telnet_connect().await.unwrap();
    avr.telnet_connect().await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(telnet.connections(), 1);
}

#[tokio::test]
async fn dropping_the_avr_closes_the_connection() {
    let telnet = FakeTelnet::start().await;
    let (avr, http) = connected(telnet_config(telnet.port)).await;
    let status = avr.telnet_status();
    wait_until("the connection", || {
        *status.borrow() == TelnetStatus::Connected
    })
    .await;
    drop(avr);
    telnet.assert_closes(1).await;
    tokio::time::sleep(Duration::from_millis(250)).await;
    assert_eq!(telnet.connections(), 1, "the task is gone");
    drop(http);
}

#[tokio::test]
async fn a_failed_first_connection_is_an_error() {
    let port = common::CLOSED_PORT;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(port))
        .connect()
        .await
        .unwrap();
    let error = avr.telnet_connect().await.unwrap_err();
    assert!(error.is_unreachable(), "{error:?}");
    assert!(
        error.to_string().contains("telnet connect 127.0.0.1"),
        "{error}"
    );
    assert_eq!(*avr.telnet_status().borrow(), TelnetStatus::Disconnected);
}

#[tokio::test]
async fn invalid_settings_are_refused() {
    let http = avr_x_receiver().await;
    let invalid = [
        (
            {
                let mut config = TelnetConfig::default();
                config.keep_alive = Duration::ZERO;
                // So that only the rule of this case is broken.
                config.power_on_hold = Duration::ZERO;
                config
            },
            ConfigRule::TelnetZeroTime,
        ),
        (
            {
                let mut config = TelnetConfig::default();
                config.power_on_hold = config.keep_alive + Duration::from_millis(1);
                config
            },
            ConfigRule::TelnetPowerOnHoldAboveKeepAlive,
        ),
    ];
    for (config, rule) in invalid {
        let error = fake_builder(&http, ReceiverType::AvrX)
            .telnet_config(config)
            .connect()
            .await
            .unwrap_err();
        assert!(
            matches!(
                &error,
                Error::InvalidConfig(found) if *found == rule
            ),
            "{error:?}"
        );
    }
    assert_no_requests(&http);
}

/// The queries of the default order that the 0301 fake receiver gets: the
/// queries that only older specs have and those of zone 3 are left out.
fn current_state_queries() -> impl Iterator<Item = &'static str> {
    state_queries(Brand::Denon)
        .filter(|query| SpecGeneration::Current.allows(query) && fake_receiver_gets(query))
}

/// The last query of [`current_state_queries`] that a receiver with these
/// features gets.
fn last_current_query(features: DeviceFeatures) -> &'static str {
    current_state_queries()
        .filter(|query| features.allows(query))
        .last()
        .unwrap()
}

/// The lines that the client sent.
fn sent_lines(telnet: &FakeTelnet) -> Vec<String> {
    common::lines(&telnet.received())
        .into_iter()
        .map(str::to_owned)
        .collect()
}

#[tokio::test]
async fn the_queries_that_fill_the_state_are_sent_after_a_connect() {
    let telnet = FakeTelnet::start().await;
    let (_avr, _http) = connected(telnet_config(telnet.port)).await;
    let expected: Vec<String> = std::iter::once("ZM?")
        .chain(current_state_queries())
        .map(str::to_owned)
        .collect();
    wait_until("all queries", || {
        sent_lines(&telnet).len() >= expected.len()
    })
    .await;
    assert_eq!(sent_lines(&telnet), expected);
}

#[tokio::test]
async fn the_connection_fetches_the_chosen_groups_in_the_chosen_order() {
    static CHOSEN: [QueryGroup; 2] = [QueryGroup::Signal, QueryGroup::Core];
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.query_groups = &CHOSEN;
    let (_avr, _http) = connected(config).await;
    let expected: Vec<String> = std::iter::once("ZM?")
        .chain(fake_group_queries(QueryGroup::Signal))
        .chain(fake_group_queries(QueryGroup::Core))
        .map(str::to_owned)
        .collect();
    wait_until("the chosen queries", || {
        sent_lines(&telnet).len() >= expected.len()
    })
    .await;
    // Nothing else follows.
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(sent_lines(&telnet), expected);
}

#[tokio::test]
async fn a_group_that_was_left_out_can_be_fetched_later() {
    static CHOSEN: [QueryGroup; 1] = [QueryGroup::Core];
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.query_groups = &CHOSEN;
    let (avr, _http) = connected(config).await;
    let core = 1 + fake_group_queries(QueryGroup::Core).count();
    wait_until("the core queries", || sent_lines(&telnet).len() >= core).await;
    avr.telnet_refresh_group(QueryGroup::Names).await.unwrap();
    assert_sent_after(&telnet, core, &names_queries()).await;
}

/// The queries of the names group that the fake receiver gets.
fn names_queries() -> Vec<String> {
    let names: Vec<String> = fake_group_queries(QueryGroup::Names)
        .map(str::to_owned)
        .collect();
    assert_ne!(names, Vec::<String>::new());
    names
}

/// Waits until `expected` follows the first `before` sent lines, and checks
/// that nothing else follows.
async fn assert_sent_after(telnet: &FakeTelnet, before: usize, expected: &[String]) {
    wait_until("the expected queries", || {
        sent_lines(telnet).len() >= before + expected.len()
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(sent_lines(telnet)[before..], *expected);
}

/// An `Avr` with a connection that fetched nothing at connect.
async fn connected_without_queries(telnet: &FakeTelnet) -> Avr {
    connected_without_queries_with(telnet, telnet_config(telnet.port)).await
}

/// As [`connected_without_queries`], with this
/// [`TelnetConfig::answer_quiet`]. A long time leaves room for a slow test
/// machine before an answer counts as missed.
async fn connected_with_quiet(telnet: &FakeTelnet, answer_quiet: Duration) -> Avr {
    let mut config = telnet_config(telnet.port);
    config.answer_quiet = answer_quiet;
    connected_without_queries_with(telnet, config).await
}

/// As [`connected_without_queries`], with `config` for the other settings.
async fn connected_without_queries_with(telnet: &FakeTelnet, config: TelnetConfig) -> Avr {
    let http = avr_x_receiver().await;
    without_queries(telnet, fake_builder(&http, ReceiverType::AvrX), config).await
}

/// Connects `builder` to `telnet` with `config` and no query groups, and
/// waits for the first start query.
async fn without_queries(
    telnet: &FakeTelnet,
    builder: AvrBuilder,
    mut config: TelnetConfig,
) -> Avr {
    static NONE: [QueryGroup; 0] = [];
    config.query_groups = &NONE;
    let avr = builder
        .background_pause(Duration::ZERO)
        .telnet_config(config)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    wait_until("the first query", || !sent_lines(telnet).is_empty()).await;
    avr
}

#[tokio::test]
async fn ask_sends_exactly_the_values_and_the_raw_queries() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let before = sent_lines(&telnet).len();
    avr.telnet_ask(&[
        Query::DiracFilter.into(),
        Ask::Raw("XYZ ?"),
        Query::DynamicEq.into(),
    ])
    .await
    .unwrap();
    wait_until("the three queries", || {
        sent_lines(&telnet).len() >= before + 3
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(
        sent_lines(&telnet)[before..],
        ["PSDIRAC ?", "XYZ ?", "PSDYNEQ ?"].map(str::to_owned)
    );
}

#[tokio::test]
async fn ask_sends_nothing_if_one_entry_is_not_valid() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let before = sent_lines(&telnet).len();
    // A Marantz value on a Denon receiver.
    let error = avr
        .telnet_ask(&[Query::DynamicEq.into(), Query::Mdax.into()])
        .await
        .unwrap_err();
    assert!(
        matches!(
            &error,
            Error::InvalidRequest(text) if text == "Mdax has no query for Denon"
        ),
        "{error}"
    );
    // A raw text that is not a query.
    let error = avr.telnet_ask(&[Ask::Raw("PWON")]).await.unwrap_err();
    assert!(
        matches!(
            &error,
            Error::InvalidRequest(text) if text == r#"query "PWON" does not end with ?"#
        ),
        "{error}"
    );
    // A carriage return would start a new command.
    let error = avr
        .telnet_ask(&[Ask::Raw("MV?\rPWSTANDBY?")])
        .await
        .unwrap_err();
    assert_invalid_text(&error);
    // Nothing may follow the question mark.
    let error = avr.telnet_ask(&[Ask::Raw("PW? ")]).await.unwrap_err();
    assert!(
        matches!(
            &error,
            Error::InvalidRequest(text) if text == r#"query "PW? " does not end with ?"#
        ),
        "{error}"
    );
    let error = avr.telnet_ask(&[Ask::Raw("")]).await.unwrap_err();
    assert_invalid_text(&error);
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(sent_lines(&telnet).len(), before);
}

/// Checks that a wait for `waited` ended with each of them answered.
fn assert_answered(result: &AskWait, waited: &[&str]) {
    assert_eq!(result.waited, waited);
    assert_eq!(result.unanswered, Vec::<String>::new());
    assert!(!result.timed_out);
}

#[tokio::test]
async fn ask_wait_gives_the_queries_without_an_answer() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, Duration::from_secs(1)).await;
    let mut events = avr.telnet_events();
    let answer = async {
        wait_sent(&telnet, &["MU?", "XYZ ?"]).await;
        telnet.send(b"MUOFF\r");
    };
    let asks = [Query::Mute.into(), Ask::Raw("XYZ ?")];
    let (missed, ()) = tokio::join!(avr.telnet_ask_wait(&asks, Duration::from_secs(5)), answer);
    let missed = missed.unwrap();
    assert_eq!(missed.waited, ["MU?", "XYZ ?"]);
    assert_eq!(missed.unanswered, ["XYZ ?"]);
    assert!(!missed.timed_out);
    assert!(!missed.none_answered());
    // The answer came before the wait ended.
    let event = events.try_recv().unwrap();
    assert_eq!((event.event, &*event.parameter), (Event::Mu, "OFF"));
}

#[tokio::test]
async fn ask_wait_does_not_give_a_digital_codec_without_an_answer() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, Duration::from_secs(1)).await;
    let asks = [Query::DigitalCodec.into(), Ask::Raw("XYZ ?")];
    let missed = avr
        .telnet_ask_wait(&asks, Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(missed.waited, ["DC?", "XYZ ?"]);
    assert_eq!(missed.unanswered, ["XYZ ?"]);
    assert!(!missed.timed_out);
    assert!(missed.none_answered());
}

#[tokio::test]
async fn ask_wait_for_only_a_silent_digital_codec_tells_that_none_answered() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, Duration::from_millis(300)).await;
    let asks = [Query::DigitalCodec.into()];
    let missed = avr
        .telnet_ask_wait(&asks, Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(missed.waited, ["DC?"]);
    assert_eq!(missed.unanswered, [""; 0]);
    assert_eq!(missed.quiet_missed, ["DC?"]);
    assert!(!missed.timed_out);
    assert!(missed.none_answered());
}

#[tokio::test]
async fn ask_wait_tells_that_a_digital_codec_was_answered() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, Duration::from_secs(1)).await;
    let answer = async {
        wait_sent(&telnet, &["DC?", "XYZ ?"]).await;
        telnet.send(b"DCAUTO\r");
    };
    let asks = [Query::DigitalCodec.into(), Ask::Raw("XYZ ?")];
    let (missed, ()) = tokio::join!(avr.telnet_ask_wait(&asks, Duration::from_secs(5)), answer);
    let missed = missed.unwrap();
    assert_eq!(missed.unanswered, ["XYZ ?"]);
    assert_eq!(missed.quiet_missed, [""; 0]);
    assert!(!missed.none_answered());
}

#[tokio::test]
async fn ask_wait_sends_nothing_if_one_entry_is_not_valid() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let before = sent_lines(&telnet).len();
    let error = avr
        .telnet_ask_wait(
            &[Query::Mute.into(), Ask::Raw("PWON")],
            Duration::from_secs(5),
        )
        .await
        .unwrap_err();
    assert!(matches!(error, Error::InvalidRequest(_)), "{error}");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(sent_lines(&telnet).len(), before);
}

#[tokio::test]
async fn ask_wait_with_a_zero_limit_gives_the_queries_and_still_asks_them() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let mut events = avr.telnet_events();
    let open = avr
        .telnet_ask_wait(&[Query::Mute.into(), Ask::Raw("XYZ ?")], Duration::ZERO)
        .await
        .unwrap();
    assert_eq!(open.unanswered, ["MU?", "XYZ ?"]);
    assert_eq!(open.waited, open.unanswered);
    assert!(open.timed_out);
    assert!(open.none_answered());
    wait_sent(&telnet, &["MU?", "XYZ ?"]).await;
    // The answer comes as an event.
    telnet.send(b"MUOFF\r");
    let event = timeout(WAIT_LIMIT, events.recv()).await.unwrap().unwrap();
    assert_eq!((event.event, &*event.parameter), (Event::Mu, "OFF"));
}

#[tokio::test]
async fn ask_wait_does_not_wait_for_a_query_that_is_only_a_question_mark() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let open = avr
        .telnet_ask_wait(&[Ask::Raw("?"), Query::Mute.into()], Duration::ZERO)
        .await
        .unwrap();
    assert_eq!(open.waited, ["MU?"]);
    assert_eq!(open.unanswered, ["MU?"]);
}

#[tokio::test]
async fn ask_wait_with_an_empty_list_needs_no_connection() {
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .connect()
        .await
        .unwrap();
    let none = avr.telnet_ask_wait(&[], Duration::ZERO).await.unwrap();
    assert_eq!(none, AskWait::default());
    assert!(!none.none_answered());
}

#[tokio::test]
async fn ask_wait_with_a_huge_limit_waits_for_the_answer() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, Duration::from_secs(5)).await;
    let answer = async {
        wait_sent(&telnet, &["MU?"]).await;
        telnet.send(b"MUOFF\r");
    };
    let asks = [Query::Mute.into()];
    let (missed, ()) = tokio::join!(avr.telnet_ask_wait(&asks, Duration::MAX), answer);
    assert_answered(&missed.unwrap(), &["MU?"]);
}

#[tokio::test]
async fn ask_sends_the_offered_queries_of_a_group() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let before = sent_lines(&telnet).len();
    avr.telnet_ask(&[QueryGroup::Names.into()]).await.unwrap();
    assert_sent_after(&telnet, before, &names_queries()).await;
}

#[tokio::test]
async fn refresh_wait_asks_and_gives_the_offered_queries_of_a_group() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let before = sent_lines(&telnet).len();
    let power = sent_lines(&telnet)[0].clone();
    let open = avr
        .telnet_refresh_wait(&[QueryGroup::Names.into()], Duration::ZERO)
        .await
        .unwrap();
    assert!(open.timed_out);
    let mut expected = vec![power];
    expected.extend(names_queries());
    assert_eq!(open.unanswered, expected);
    assert_eq!(open.waited, expected);
    assert_sent_after(&telnet, before, &expected).await;
}

#[tokio::test]
async fn ask_wait_skips_group_queries_that_the_sound_mode_does_not_answer() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let mut events = avr.telnet_events();
    telnet.send(b"MSSTEREO\r");
    timeout(WAIT_LIMIT, events.recv()).await.unwrap().unwrap();
    assert_eq!(
        avr.snapshot().zone(Zone::Main).sound_mode.as_deref(),
        Some("STEREO")
    );
    let sound = [QueryGroup::Sound.into()];
    let open = avr.telnet_ask_wait(&sound, Duration::ZERO).await.unwrap();
    let has = |open: &AskWait, text: &str| open.waited.iter().any(|query| query == text);
    // Stereo uses neither room size nor center level.
    assert!(!has(&open, "PSRSZ ?"));
    assert!(!has(&open, "PSCLV ?"));
    assert!(has(&open, "PSBAS ?"));
    // They are still asked.
    wait_sent(&telnet, &["PSRSZ ?", "PSCLV ?"]).await;
    // A named query is waited for in every sound mode.
    let named = [QueryGroup::Sound.into(), Query::RoomSize.into()];
    let open = avr.telnet_ask_wait(&named, Duration::ZERO).await.unwrap();
    assert!(has(&open, "PSRSZ ?"));
    assert!(!has(&open, "PSCLV ?"));
}

#[tokio::test]
async fn ask_wait_for_a_group_without_offered_queries_sends_nothing() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let mut older = group_queries(Brand::Denon, QueryGroup::Older).peekable();
    assert!(older.peek().is_some());
    assert!(older.all(|query| !SpecGeneration::Current.allows(query)));
    let before = sent_lines(&telnet).len();
    let group = [QueryGroup::Older.into()];
    let none = avr
        .telnet_ask_wait(&group, Duration::from_secs(5))
        .await
        .unwrap();
    assert_eq!(none, AskWait::default());
    avr.telnet_ask(&group).await.unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(sent_lines(&telnet).len(), before);
    // Without a connection too.
    avr.telnet_disconnect().await;
    assert_eq!(
        avr.telnet_ask_wait(&group, Duration::ZERO).await.unwrap(),
        AskWait::default()
    );
    avr.telnet_ask(&group).await.unwrap();
}

#[tokio::test]
async fn refresh_wait_waits_for_the_refresh_queries() {
    refresh_wait_waits_for_the_last_answer(false).await;
}

#[tokio::test]
async fn refresh_wait_waits_for_the_extra_queries() {
    refresh_wait_waits_for_the_last_answer(true).await;
}

/// Answers the power query of the refresh and the extra mute query of a
/// refresh wait, the power query first if `power_first`. The wait must not
/// end before the second answer.
async fn refresh_wait_waits_for_the_last_answer(power_first: bool) {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, Duration::from_secs(5)).await;
    // Without query groups, the refresh asks only the power query.
    let power = sent_lines(&telnet)[0].clone();
    // One answer for each of the two power queries.
    let answer = power.replace('?', "ON\r");
    let power_answers = format!("{answer}{answer}");
    let (first, second) = if power_first {
        (power_answers.as_str(), "MUOFF\r")
    } else {
        ("MUOFF\r", power_answers.as_str())
    };
    let asks = [Query::Mute.into()];
    let mut wait = std::pin::pin!(avr.telnet_refresh_wait(&asks, Duration::from_secs(10)));
    let first_answered = async {
        wait_until("the power query again", || telnet.count_sent(&power) == 2).await;
        wait_sent(&telnet, &["MU?"]).await;
        telnet.send(first.as_bytes());
        // Longer than the settle time after the last answer.
        tokio::time::sleep(Duration::from_millis(800)).await;
    };
    tokio::select! {
        result = &mut wait => panic!("the wait ended before the second answer: {result:?}"),
        () = first_answered => {}
    }
    telnet.send(second.as_bytes());
    assert_answered(&wait.await.unwrap(), &[&power, "MU?"]);
}

#[tokio::test]
async fn refresh_wait_with_a_zero_limit_gives_each_query_once() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    wait_until("the first query", || !sent_lines(&telnet).is_empty()).await;
    let open = avr
        .telnet_refresh_wait(&[Query::Mute.into(), Ask::Raw("XYZ ?")], Duration::ZERO)
        .await
        .unwrap();
    assert!(open.timed_out);
    // The power query of the refresh is given first, and the mute query once.
    assert_eq!(open.unanswered[0], sent_lines(&telnet)[0]);
    assert_eq!(open.unanswered.iter().filter(|q| *q == "MU?").count(), 1);
    assert_eq!(open.unanswered.last().unwrap(), "XYZ ?");
    let refresh = 1 + current_state_queries().count();
    assert_eq!(open.unanswered.len(), refresh + 1);
    assert_eq!(open.waited, open.unanswered);
}

#[tokio::test]
async fn refresh_wait_sends_nothing_if_an_extra_query_is_not_valid() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let before = sent_lines(&telnet).len();
    let error = avr
        .telnet_refresh_wait(&[Ask::Raw("PWON")], Duration::from_secs(5))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::InvalidRequest(_)), "{error}");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(sent_lines(&telnet).len(), before);
}

#[tokio::test]
async fn refresh_wait_needs_a_connection() {
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .connect()
        .await
        .unwrap();
    let error = avr
        .telnet_refresh_wait(&[], Duration::ZERO)
        .await
        .unwrap_err();
    assert!(error.is_not_connected(), "{error:?}");
}

#[tokio::test]
async fn huge_times_in_the_config_keep_the_connection_working() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.keep_alive = Duration::MAX;
    config.query_quiet = Duration::MAX;
    config.signal_wait_min = Duration::MAX;
    config.signal_wait_max = Duration::MAX;
    config.answer_quiet = Duration::MAX;
    config.signal_check = None;
    let avr = connected_without_queries_with(&telnet, config).await;
    let answer = async {
        wait_sent(&telnet, &["MU?"]).await;
        // A hint starts the wait for the video signal.
        telnet.send(b"MSDOLBY ATMOS\rMUOFF\r");
    };
    let asks = [Query::Mute.into()];
    let (missed, ()) = tokio::join!(avr.telnet_ask_wait(&asks, Duration::from_secs(5)), answer);
    assert_answered(&missed.unwrap(), &["MU?"]);
}

#[tokio::test]
async fn ask_wait_fails_when_the_connection_ends() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, Duration::from_secs(5)).await;
    let close = async {
        wait_sent(&telnet, &["XYZ ?"]).await;
        telnet.close();
    };
    let asks = [Ask::Raw("XYZ ?")];
    let (result, ()) = tokio::join!(
        timeout(
            WAIT_LIMIT,
            avr.telnet_ask_wait(&asks, Duration::from_secs(60))
        ),
        close
    );
    let error = result.unwrap().unwrap_err();
    assert!(matches!(error, Error::NotConnected), "{error}");
}

#[tokio::test]
async fn ask_wait_gives_the_open_queries_at_its_limit() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, Duration::from_secs(5)).await;
    let missed = timeout(
        WAIT_LIMIT,
        avr.telnet_ask_wait(&[Ask::Raw("XYZ ?")], Duration::from_millis(300)),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(missed.waited, ["XYZ ?"]);
    assert_eq!(missed.unanswered, ["XYZ ?"]);
    assert!(missed.timed_out);
    assert!(missed.none_answered());
}

#[tokio::test]
async fn repeated_asks_do_not_grow_the_queue() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let mut config = telnet_config(telnet.port);
    config.query_groups = &[];
    config.query_interval = Duration::from_millis(60);
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(config)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    // The queue is slower than the requests, so these would pile up. A typed
    // value and the same query as text count as one.
    for _ in 0..3 {
        avr.telnet_ask(&[Query::DynamicEq.into(), Ask::Raw("XYZ ?")])
            .await
            .unwrap();
        avr.telnet_ask(&[Ask::Raw("PSDYNEQ ?")]).await.unwrap();
    }
    wait_sent(&telnet, &["XYZ ?"]).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let received = telnet.received();
    let written = common::lines(&received);
    let count = |query: &str| count_lines(&written, query);
    assert_eq!(count("PSDYNEQ ?"), 1, "{written:?}");
    assert_eq!(count("XYZ ?"), 1, "{written:?}");
}

#[tokio::test]
async fn a_late_answer_is_not_reported_as_missed() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    // The second query is written long after the first one is missed, so the
    // wait goes on. The unit test in `telnet.rs` checks the late answer step
    // by step; this test checks the whole path.
    let mut config = telnet_config(telnet.port);
    config.query_groups = &[];
    config.query_interval = Duration::from_millis(1200);
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(config)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    wait_until("the power query", || telnet.count_sent("ZM?") == 1).await;
    telnet.send(b"ZMON\r");
    avr.telnet_ask(&[Ask::Raw("PSIMAXSWM ?"), Ask::Raw("PSDYNEQ ?")])
        .await
        .unwrap();
    let sync = avr.telnet_sync();
    let answers = async {
        wait_until("the first query", || telnet.count_sent("PSIMAXSWM ?") == 1).await;
        // After the quiet time of 200 ms the first query counts as missed.
        // The answer comes long after that.
        tokio::time::sleep(Duration::from_millis(800)).await;
        telnet.send(b"PSIMAXSWM AUTO\r");
        wait_until("the second query", || telnet.count_sent("PSDYNEQ ?") == 1).await;
        telnet.send(b"PSDYNEQ ON\r");
    };
    let (missed, ()) = tokio::join!(sync, answers);
    let missed = missed.unwrap();
    assert!(missed.is_empty(), "{missed:?}");
}

#[tokio::test]
async fn ask_needs_an_open_connection() {
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .connect()
        .await
        .unwrap();
    let error = avr
        .telnet_ask(&[Query::DiracFilter.into()])
        .await
        .unwrap_err();
    assert!(matches!(error, Error::NotConnected), "{error}");
}

#[tokio::test]
async fn ask_wait_needs_an_open_connection() {
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .connect()
        .await
        .unwrap();
    let error = avr
        .telnet_ask_wait(&[Query::Mute.into()], Duration::from_secs(1))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::NotConnected), "{error}");
}

#[tokio::test]
async fn the_tuner_state_is_asked_for_when_the_source_changes_to_the_tuner() {
    let telnet = FakeTelnet::start().await;
    let (_avr, _http) = connected(telnet_config(telnet.port)).await;
    let count = 1 + current_state_queries().count();
    wait_until("all queries", || sent_lines(&telnet).len() >= count).await;
    telnet.send(b"SITUNER\r");
    wait_until("the tuner queries", || {
        sent_lines(&telnet).ends_with(&["TFAN?".to_owned(), "TPAN?".to_owned(), "TMAN?".to_owned()])
    })
    .await;
}

#[tokio::test]
async fn a_tuner_answer_fills_an_unknown_tuner() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    assert_eq!(avr.info().tuner, TunerInfo::Unknown);
    assert_eq!(avr.tuner_info(), TunerInfo::Unknown);
    telnet.send(b"TMANAM\r");
    wait_until("the band", || avr.tuner_info() != TunerInfo::Unknown).await;
    assert_eq!(
        avr.tuner_info(),
        TunerInfo::Present(TunerBands::default().with(TunerBand::Am))
    );
}

#[tokio::test]
async fn a_known_tuner_info_wins_over_the_state() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver_with_info(
        b"<Device_Info><ModelName>AVR-X2100W</ModelName><DeviceZones>2</DeviceZones>\
        <TunerOperation><Control>0</Control></TunerOperation></Device_Info>",
    )
    .await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    assert_eq!(avr.info().tuner, TunerInfo::Absent);
    telnet.send(b"TMANAM\r");
    wait_until("the band", || avr.snapshot().device().tuner.band.is_some()).await;
    assert_eq!(avr.tuner_info(), TunerInfo::Absent);
}

#[tokio::test]
async fn an_hd_radio_answer_fills_an_unknown_tuner() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    telnet.send(b"TFHD008750MC1\r");
    wait_until("the frequency", || avr.tuner_info() != TunerInfo::Unknown).await;
    assert_eq!(
        avr.tuner_info(),
        TunerInfo::Present(TunerBands::default().with(TunerBand::Fm))
    );
}

#[tokio::test]
async fn the_hd_radio_state_is_asked_for_when_the_source_changes_to_hd_radio() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let count = 1 + current_state_queries().count();
    wait_until("all queries", || sent_lines(&telnet).len() >= count).await;
    telnet.send(b"SIHDRADIO\r");
    let hd = ["HD?", "TFHD?", "TPHD?", "TMHD?"].map(str::to_owned);
    wait_until("the HD Radio queries", || {
        sent_lines(&telnet).ends_with(&hd)
    })
    .await;
    avr.tuner().request_hd().await.unwrap();
    avr.tuner().request_presets().await.unwrap();
    let mut wanted = hd.to_vec();
    wanted.push("OPTPN ?".to_owned());
    wait_until("the requests", || sent_lines(&telnet).ends_with(&wanted)).await;
}

#[tokio::test]
async fn the_queries_are_sent_again_after_a_reconnect() {
    let telnet = FakeTelnet::start().await;
    let (_avr, _http) = connected(telnet_config(telnet.port)).await;
    let count = 1 + current_state_queries().count();
    wait_until("all queries", || sent_lines(&telnet).len() >= count).await;
    telnet.close();
    wait_until("all queries again", || {
        sent_lines(&telnet).len() >= 2 * count
    })
    .await;
    wait_until("the second connection", || telnet.connections() == 2).await;
}

#[tokio::test]
async fn refresh_sends_the_queries_again() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let count = 1 + current_state_queries().count();
    wait_until("all queries", || sent_lines(&telnet).len() >= count).await;
    avr.telnet_refresh().await.unwrap();
    wait_until("all queries again", || {
        sent_lines(&telnet).len() >= 2 * count
    })
    .await;
}

#[tokio::test]
async fn a_repeated_event_is_shown_again_after_a_refresh() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    let mut events = avr.telnet_events();
    avr.telnet_connect().await.unwrap();
    telnet.send(b"SSINFSIGRES I 4K\rSSINFSIGRES I 4K\r");
    timeout(WAIT_LIMIT, events.recv()).await.unwrap().unwrap();
    assert!(
        timeout(Duration::from_millis(100), events.recv())
            .await
            .is_err()
    );
    avr.telnet_refresh().await.unwrap();
    telnet.send(b"SSINFSIGRES I 4K\r");
    timeout(WAIT_LIMIT, events.recv()).await.unwrap().unwrap();
}

#[tokio::test]
async fn an_empty_ask_does_nothing() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    // No connection is needed.
    avr.telnet_ask(&[]).await.unwrap();
    let mut events = avr.telnet_events();
    avr.telnet_connect().await.unwrap();
    telnet.send(b"SSINFSIGRES I 4K\r");
    timeout(WAIT_LIMIT, events.recv()).await.unwrap().unwrap();
    avr.telnet_ask(&[]).await.unwrap();
    // A group of queries that the receiver does not have is empty too.
    assert!(
        group_queries(Brand::Denon, QueryGroup::Older)
            .all(|query| !SpecGeneration::Current.allows(query))
    );
    avr.telnet_refresh_group(QueryGroup::Older).await.unwrap();
    // The sync request comes after the refresh request, so the worker has
    // handled the refresh when it returns.
    avr.telnet_sync().await.unwrap();
    // The repeated event stays hidden.
    telnet.send(b"SSINFSIGRES I 4K\r");
    assert!(
        timeout(Duration::from_millis(200), events.recv())
            .await
            .is_err()
    );
}

#[tokio::test]
async fn send_writes_the_command_for_the_zone() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    avr.telnet_send(Zone::Main, Command::VolumeUp)
        .await
        .unwrap();
    avr.telnet_send(Zone::Zone2, Command::Mute(true))
        .await
        .unwrap();
    avr.telnet_send(Zone::Main, Command::SelectSource(&Source::Game))
        .await
        .unwrap();
    wait_until("the commands", || telnet.was_sent("SIGAME")).await;
    let lines = sent_lines(&telnet);
    for command in ["MVUP", "Z2MUON", "SIGAME"] {
        assert!(telnet.was_sent(command), "{command} in {lines:?}");
    }
}

#[tokio::test]
async fn too_many_waiting_commands_are_refused() {
    let telnet = FakeTelnet::start().await;
    // The first line waits for a long time, so the other lines stay in the
    // queue.
    let mut config = telnet_config(telnet.port);
    config.command_interval = Duration::from_secs(60);
    let (avr, _http) = connected(config).await;
    let avr = Arc::new(avr);
    let mut sends = tokio::task::JoinSet::new();
    for _ in 0..300 {
        let avr = avr.clone();
        sends.spawn(async move { avr.telnet_send(Zone::Main, Command::VolumeUp).await });
    }
    // Only the refused sends end, and at most one line is written. The
    // others wait for their write. At least 300 - 256 end; after them, a
    // gap of 1 s ends the wait.
    let (mut full, mut written) = (0, 0);
    loop {
        let gap = if full + written < 300 - 256 {
            WAIT_LIMIT
        } else {
            Duration::from_secs(1)
        };
        let Ok(Some(result)) = timeout(gap, sends.join_next()).await else {
            break;
        };
        match result.unwrap() {
            Ok(()) => written += 1,
            Err(error) => {
                assert!(matches!(error, Error::QueueFull), "{error}");
                assert!(error.is_not_sent() && error.is_transient());
                full += 1;
            }
        }
    }
    assert!(written <= 1, "{written} written");
    // 256 wait at most, and the queue is full before a send is refused.
    assert!(
        (300 - 256 - written..=300 - 256).contains(&full),
        "{full} refused"
    );
    assert_eq!(sends.len(), 300 - full - written);
}

#[tokio::test]
async fn commands_go_before_the_remaining_queries() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.query_interval = Duration::from_millis(20);
    let (avr, _http) = connected(config).await;
    // The queries take about 1.6 s at this speed.
    wait_until("a few queries", || sent_lines(&telnet).len() >= 3).await;
    avr.telnet_send(Zone::Main, Command::VolumeDown)
        .await
        .unwrap();
    wait_until("the command", || telnet.was_sent("MVDOWN")).await;
    let lines = sent_lines(&telnet);
    let position = lines.iter().position(|line| line == "MVDOWN").unwrap();
    assert!(
        position < 20,
        "command at {position}, only {} queries are due",
        lines.len()
    );
    let total = 1 + current_state_queries().count();
    assert!(
        lines.len() < total,
        "the command did not wait for all {total} queries"
    );
}

#[tokio::test]
async fn queries_wait_after_a_command() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.command_interval = Duration::from_millis(10);
    config.query_interval = Duration::from_millis(20);
    let (avr, _http) = connected_with_pause(config, Duration::from_millis(300)).await;
    wait_until("a few queries", || sent_lines(&telnet).len() >= 3).await;
    avr.telnet_send(Zone::Main, Command::VolumeUp)
        .await
        .unwrap();
    wait_until("the command", || telnet.was_sent("MVUP")).await;
    let after_command = sent_lines(&telnet).len();
    tokio::time::sleep(Duration::from_millis(200)).await;
    // The pause is 300 ms, so no query has followed the command yet.
    assert_eq!(sent_lines(&telnet).len(), after_command);
    wait_until("queries to go on", || {
        sent_lines(&telnet).len() > after_command
    })
    .await;
}

#[tokio::test]
async fn writes_keep_the_spacing() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.command_interval = Duration::from_millis(100);
    let (avr, _http) = connected(config).await;
    // The first query is sent at once. Wait for the commands to be next in line.
    let started = tokio::time::Instant::now();
    for _ in 0..4 {
        avr.telnet_send(Zone::Main, Command::VolumeUp)
            .await
            .unwrap();
    }
    // Four commands and the queries in between need at least three gaps.
    assert!(
        started.elapsed() >= Duration::from_millis(300),
        "{:?}",
        started.elapsed()
    );
}

/// Power lines that say that no zone is on.
const ALL_OFF: &[u8] = b"ZMOFF\rZ2OFF\rZ3OFF\r";

/// The time from the start of `command` to the end of the next send.
/// `power` has the power lines that the receiver sends first, or is `None`
/// to keep the power state unknown. The state keeps the zone 3 power also on
/// a receiver with two zones.
async fn wait_after_power_on(power: Option<&[u8]>, zone: Zone, command: Command<'_>) -> Duration {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.power_on_hold = Duration::from_millis(400);
    let avr = connected_without_queries_with(&telnet, config).await;
    if let Some(lines) = power {
        telnet.send(lines);
        let zones: Vec<Zone> = lines
            .split(|&byte| byte == b'\r')
            .filter_map(|line| match line.get(..2) {
                Some(b"ZM") => Some(Zone::Main),
                Some(b"Z2") => Some(Zone::Zone2),
                Some(b"Z3") => Some(Zone::Zone3),
                _ => None,
            })
            .collect();
        wait_until("the power lines", || {
            let state = avr.snapshot();
            zones.iter().all(|&each| state.zone(each).power.is_some())
        })
        .await;
    } else {
        let state = avr.snapshot();
        assert!(
            Zone::ALL
                .iter()
                .all(|&each| state.zone(each).power.is_none())
        );
    }
    let start = tokio::time::Instant::now();
    avr.telnet_send(zone, command).await.unwrap();
    avr.telnet_send(zone, Command::VolumeUp).await.unwrap();
    start.elapsed()
}

#[tokio::test]
async fn a_power_on_while_no_zone_is_on_holds_the_next_line() {
    let off = Some(ALL_OFF);
    for (power, zone, command) in [
        (off, Zone::Zone2, Command::PowerOn),
        (off, Zone::Main, Command::DevicePowerOn),
        (None, Zone::Zone2, Command::PowerOn),
    ] {
        let waited = wait_after_power_on(power, zone, command).await;
        assert!(
            waited >= Duration::from_millis(400),
            "{command:?} {power:?}: {waited:?}"
        );
    }
}

#[tokio::test]
async fn other_lines_and_a_power_on_while_a_zone_is_on_do_not_hold() {
    for (power, zone, command) in [
        (b"ZMON\rZ2OFF\r".as_slice(), Zone::Zone2, Command::PowerOn),
        (
            b"ZMOFF\rZ2ON\r".as_slice(),
            Zone::Main,
            Command::DevicePowerOn,
        ),
        (
            b"ZMOFF\rZ2OFF\rZ3ON\r".as_slice(),
            Zone::Main,
            Command::PowerOn,
        ),
        (ALL_OFF, Zone::Main, Command::VolumeUp),
        (ALL_OFF, Zone::Main, Command::Raw("PWON")),
    ] {
        let waited = wait_after_power_on(Some(power), zone, command).await;
        assert!(
            waited < Duration::from_millis(400),
            "{command:?} {power:?}: {waited:?}"
        );
    }
}

#[tokio::test]
async fn nothing_is_sent_while_the_connection_is_not_open() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    // Not connected yet.
    let error = avr
        .telnet_send(Zone::Main, Command::VolumeUp)
        .await
        .unwrap_err();
    assert!(error.is_not_connected(), "{error:?}");
    assert!(avr.telnet_refresh().await.unwrap_err().is_not_connected());

    avr.telnet_connect().await.unwrap();
    avr.telnet_send(Zone::Main, Command::VolumeUp)
        .await
        .unwrap();

    // While the task connects again.
    telnet.close();
    status_is(&avr, TelnetStatus::Disconnected).await;
    let error = avr
        .telnet_send(Zone::Main, Command::VolumeUp)
        .await
        .unwrap_err();
    assert!(error.is_not_connected(), "{error:?}");

    // After a disconnect.
    status_is(&avr, TelnetStatus::Connected).await;
    avr.telnet_disconnect().await;
    let error = avr
        .telnet_send(Zone::Main, Command::VolumeUp)
        .await
        .unwrap_err();
    assert!(error.is_not_connected(), "{error:?}");
}

#[tokio::test]
async fn invalid_commands_are_refused_before_anything_is_sent() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    // `ZM?` and the queries that fill the state.
    let queries = 1 + current_state_queries().count();
    wait_until("the queries", || sent_lines(&telnet).len() >= queries).await;
    for text in ["", "A\rMVUP", "A\nB"] {
        let error = avr
            .telnet_send(Zone::Main, Command::Raw(text))
            .await
            .unwrap_err();
        assert_invalid_text(&error);
        assert!(error.is_invalid_input());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!telnet.was_sent("MVUP"));
}

#[tokio::test]
async fn a_waiting_command_fails_when_the_connection_ends() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    // Slow writes, so that the command is still waiting when the
    // connection ends.
    config.command_interval = Duration::from_millis(400);
    let (avr, _http) = connected(config).await;
    wait_until("the first query", || !sent_lines(&telnet).is_empty()).await;
    let waiting = avr.telnet_send(Zone::Main, Command::VolumeUp);
    let (result, ()) = tokio::join!(waiting, async {
        tokio::time::sleep(Duration::from_millis(100)).await;
        telnet.close();
    });
    let error = result.unwrap_err();
    assert!(error.is_not_connected(), "{error:?}");
    // The command is not sent later, after the reconnect.
    tokio::time::sleep(Duration::from_millis(600)).await;
    assert!(!telnet.was_sent("MVUP"), "{:?}", sent_lines(&telnet));
}

#[tokio::test]
async fn queries_keep_their_own_interval() {
    let telnet = FakeTelnet::start().await;
    let mut config = telnet_config(telnet.port);
    config.query_interval = Duration::from_millis(80);
    let (_avr, _http) = connected(config).await;
    wait_until("the first query", || !sent_lines(&telnet).is_empty()).await;
    let first = tokio::time::Instant::now();
    wait_until("four queries", || sent_lines(&telnet).len() >= 4).await;
    // Three gaps of 80 ms. The test allows for the clock of the fake.
    assert!(
        first.elapsed() >= Duration::from_millis(200),
        "{:?}",
        first.elapsed()
    );
}

#[tokio::test]
async fn zone_methods_send_the_commands_of_the_zone() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let main = avr.zone(Zone::Main).unwrap();
    let zone2 = avr.zone(Zone::Zone2).unwrap();
    assert_eq!(zone2.zone(), Zone::Zone2);
    main.power_on().await.unwrap();
    main.set_volume_db(-36.5).await.unwrap();
    main.select_sound_mode("MOVIE").await.unwrap();
    zone2.set_mute(true).await.unwrap();
    zone2.volume_up().await.unwrap();
    zone2.select_source(&Source::Game).await.unwrap();
    zone2.power_standby().await.unwrap();
    // Queries can come between the commands.
    wait_until("the commands", || commands_sent(&telnet).len() >= 7).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "ZMON", "MV435", "MSMOVIE", "Z2MUON", "Z2UP", "Z2GAME", "Z2OFF"
        ]
    );
}

#[tokio::test]
async fn zone_methods_refuse_what_cannot_work() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    // The receiver of the test has two zones.
    let error = avr.zone(Zone::Zone3).unwrap_err();
    assert!(matches!(error, Error::NoSuchZone(Zone::Zone3)), "{error:?}");
    assert!(error.is_unsupported());
    let zone2 = avr.zone(Zone::Zone2).unwrap();
    let error = zone2.select_sound_mode("MOVIE").await.unwrap_err();
    assert!(
        matches!(error, Error::NoSoundMode(Zone::Zone2)),
        "{error:?}"
    );
    for db in [18.5, f32::NAN] {
        let error = zone2.set_volume_db(db).await.unwrap_err();
        // Bits, so that NaN is equal too.
        assert!(
            matches!(error, Error::VolumeOutOfRange(value) if value.to_bits() == db.to_bits()),
            "{error:?}"
        );
        assert!(error.is_invalid_input());
    }
    let error = zone2
        .select_source(&Source::Other("".into()))
        .await
        .unwrap_err();
    assert_invalid_text(&error);
    // Only the queries after the connect went out.
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        sent_lines(&telnet).iter().all(|line| is_query_line(line)),
        "{:?}",
        sent_lines(&telnet)
    );
}

#[tokio::test]
async fn remote_keys_use_the_category_of_the_zone() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let main = avr.zone(Zone::Main).unwrap();
    let zone2 = avr.zone(Zone::Zone2).unwrap();
    main.press(RemoteKey::NextTrack).await.unwrap();
    zone2.press(RemoteKey::PageUp).await.unwrap();
    zone2.press_denon_code(5).await.unwrap();
    let error = zone2.press(RemoteKey::HdmiCecOn).await.unwrap_err();
    assert!(error.is_unsupported(), "{error:?}");
    let error = main.press_marantz_code("6012").await.unwrap_err();
    assert!(error.is_unsupported(), "{error:?}");
    wait_until("the keys", || commands_sent(&telnet).len() >= 3).await;
    assert_eq!(
        commands_sent(&telnet),
        ["RCKSK0470776", "RCKSK0430945", "RCKSK0430005"]
    );
}

#[tokio::test]
async fn video_methods_send_their_commands_and_events_fill_the_state() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let video = avr.video();
    video
        .set_processing_mode(VideoProcessingMode::Movie)
        .await
        .unwrap();
    video.set_hdmi_output(HdmiOutput::Hdmi2).await.unwrap();
    video.set_hdmi_audio(HdmiAudioDecode::Tv).await.unwrap();
    video.set_vertical_stretch(true).await.unwrap();
    video.set_hdmi_upscaler(HdmiUpscaler::Off).await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 5).await;
    assert_eq!(
        commands_sent(&telnet),
        ["VSVPMMOVI", "VSMONI2", "VSAUDIO TV", "VSVST ON", "VSSCHOFF"]
    );
    telnet.send(b"VSVPMBYP\rVSAUDIO AMP\r");
    wait_until("the video values", || {
        avr.snapshot().device().video_settings.hdmi_audio.is_some()
    })
    .await;
    let video = avr.snapshot().device().video_settings;
    assert_eq!(video.processing_mode, Some(VideoProcessingMode::Bypass));
    assert_eq!(video.hdmi_audio, Some(HdmiAudioDecode::Amp));
}

#[tokio::test]
async fn triggers_are_sent_and_read() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    avr.device().set_trigger(Trigger::Two, true).await.unwrap();
    avr.device().set_trigger(Trigger::One, false).await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 2).await;
    assert_eq!(commands_sent(&telnet), ["TR2 ON", "TR1 OFF"]);
    telnet.send(b"TR2 ON\rTR3 OFF\r");
    wait_until("the trigger values", || {
        avr.snapshot().device().trigger(Trigger::Three).is_some()
    })
    .await;
    let state = avr.snapshot();
    assert_eq!(state.device().trigger(Trigger::Two), Some(true));
    assert_eq!(state.device().trigger(Trigger::Three), Some(false));
}

#[tokio::test]
async fn presets_use_the_form_that_the_receiver_reports() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let tuner = avr.tuner();
    telnet.send(b"TPANA2\rTPHDB1\r");
    wait_until("the lettered forms", || {
        let state = avr.snapshot();
        let tuner = &state.device().tuner;
        tuner.preset_form() == Some(PresetForm::Lettered)
            && tuner.hd.preset_form() == Some(PresetForm::Lettered)
    })
    .await;
    tuner.select_preset(3, None).await.unwrap();
    tuner.store_preset(56, None).await.unwrap();
    tuner.select_hd_preset(9, None).await.unwrap();
    tuner.store_hd_preset(1, None).await.unwrap();
    telnet.send(b"TPAN02\r");
    wait_until("the numbered form", || {
        avr.snapshot().device().tuner.presets_lettered == Some(false)
    })
    .await;
    tuner.select_preset(3, None).await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 5).await;
    assert_eq!(
        commands_sent(&telnet),
        ["TPANA3", "TPANMEMG8", "TPHDB1", "TPHDMEMA1", "TPAN03"]
    );
}

#[tokio::test]
async fn the_preset_form_comes_from_the_state_then_the_given_form_then_the_generation() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver_with_info(
        b"<Device_Info><CommApiVers>0300</CommApiVers><ModelName>AVR-X2100W</ModelName>\
        <DeviceZones>2</DeviceZones></Device_Info>",
    )
    .await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    assert_ne!(avr.info().spec_generation(), SpecGeneration::Current);
    let tuner = avr.tuner();
    for error in [
        tuner.select_preset(3, None).await.unwrap_err(),
        tuner.store_preset(3, None).await.unwrap_err(),
        tuner.select_hd_preset(3, None).await.unwrap_err(),
        tuner.store_hd_preset(3, None).await.unwrap_err(),
    ] {
        assert!(matches!(error, Error::PresetFormUnknown), "{error:?}");
    }
    let lettered = Some(PresetForm::Lettered);
    tuner.select_preset(3, lettered).await.unwrap();
    tuner
        .store_hd_preset(1, Some(PresetForm::Numbered))
        .await
        .unwrap();
    telnet.send(b"TPAN02\r");
    wait_until("the numbered form", || {
        avr.snapshot().device().tuner.presets_lettered == Some(false)
    })
    .await;
    // The reported form wins over the given one.
    tuner.select_preset(3, lettered).await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 3).await;
    assert_eq!(commands_sent(&telnet), ["TPANA3", "TPHDMEM01", "TPAN03"]);
    assert_eq!(PresetForm::from(true), PresetForm::Lettered);
    assert!(!PresetForm::from(false).is_lettered());
}

#[tokio::test]
async fn tuner_methods_send_their_commands_and_events_fill_the_state() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let tuner = avr.tuner();
    tuner.set_band(TunerBand::Fm).await.unwrap();
    tuner.frequency_up().await.unwrap();
    tuner.select_preset(3, None).await.unwrap();
    tuner.store_preset(12, None).await.unwrap();
    tuner.select_lettered_preset(9).await.unwrap();
    tuner.store_lettered_preset(56).await.unwrap();
    let error = tuner.select_preset(57, None).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    let error = tuner.select_lettered_preset(0).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    wait_until("the commands", || commands_sent(&telnet).len() >= 6).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "TMANFM",
            "TFANUP",
            "TPAN03",
            "TPANMEM12",
            "TPANB1",
            "TPANMEMG8"
        ]
    );
    tuner.request().await.unwrap();
    wait_until("the queries", || telnet.was_sent("TMAN?")).await;
    let lines = sent_lines(&telnet);
    let first = lines.iter().position(|line| line == "TFAN?").unwrap();
    assert_eq!(lines[first..first + 3], ["TFAN?", "TPAN?", "TMAN?"]);
    telnet.send(b"TFAN008750\rTPAN05\r");
    wait_until("the tuner values", || {
        avr.snapshot().device().tuner.preset.is_some()
    })
    .await;
    let state = avr.snapshot();
    assert_eq!(state.device().tuner.preset, Some(5));
    assert_eq!(state.device().tuner.band, Some(TunerBand::Fm));
}

#[tokio::test]
async fn zone_setting_methods_send_their_commands() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let zone2 = avr.zone(Zone::Zone2).unwrap();
    zone2
        .set_bass(ToneLevel::from_db(8).unwrap())
        .await
        .unwrap();
    zone2.treble_down().await.unwrap();
    zone2.set_left_level(2).await.unwrap();
    zone2.set_high_pass_filter(true).await.unwrap();
    zone2.set_channel_mode(ZoneChannelMode::Mono).await.unwrap();
    zone2.set_hdmi_audio(ZoneHdmiAudio::Pcm).await.unwrap();
    zone2
        .set_volume_limit(Volume::from_db_rounded(-10.0))
        .await
        .unwrap();
    zone2.set_volume_limit(None).await.unwrap();
    zone2
        .set_power_on_volume(PowerOnVolume::Last)
        .await
        .unwrap();
    zone2.set_mute_level(MuteLevel::Minus20Db).await.unwrap();
    zone2
        .set_volume_mode(VolumeMode::Fixed(Volume::from_db_rounded(-70.0).unwrap()))
        .await
        .unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 11).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "Z2PSBAS 58",
            "Z2PSTRE DOWN",
            "Z2CVFL 52",
            "Z2HPFON",
            "Z2CSMONO",
            "Z2HDA PCM",
            "SSVCTZ2SLIM 070",
            "SSVCTZ2SLIM OFF",
            "SSVCTZ2SPON LAS",
            "SSVCTZ2SMLV 060",
            "SSVCTZ2SLEV 10",
        ]
    );
}

#[tokio::test]
async fn main_zone_volume_settings_send_their_commands() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let main = avr.zone(Zone::Main).unwrap();
    main.set_volume_limit(Volume::from_db_rounded(-20.0))
        .await
        .unwrap();
    main.set_volume_limit(None).await.unwrap();
    main.set_power_on_volume(PowerOnVolume::Level(
        Volume::from_db_rounded(-45.0).unwrap(),
    ))
    .await
    .unwrap();
    main.set_mute_level(MuteLevel::Minus40Db).await.unwrap();
    main.set_volume_display(VolumeDisplay::Absolute)
        .await
        .unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 5).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "SSVCTZMALIM 60",
            "SSVCTZMALIM OFF",
            "SSVCTZMAPON 35",
            "SSVCTZMAMLV 040",
            "SSVCTZMADIS ABS",
        ]
    );
}

#[tokio::test]
async fn zone_setting_methods_refuse_what_the_zone_does_not_have() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let main = avr.zone(Zone::Main).unwrap();
    let error = main.bass_up().await.unwrap_err();
    assert!(error.is_unsupported(), "{error:?}");
    let error = main
        .set_volume_mode(VolumeMode::Variable)
        .await
        .unwrap_err();
    assert!(error.is_unsupported(), "{error:?}");
    let zone2 = avr.zone(Zone::Zone2).unwrap();
    let error = zone2
        .set_volume_display(VolumeDisplay::Absolute)
        .await
        .unwrap_err();
    assert!(error.is_unsupported(), "{error:?}");
    let error = zone2.set_left_level(13).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    let half = Volume::from_db_rounded(-9.5);
    let error = zone2.set_volume_limit(half).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    // The main zone has its own range for the tone control.
    let error = avr
        .tone()
        .set_bass(ToneLevel::from_db(8).unwrap())
        .await
        .unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        commands_sent(&telnet).is_empty(),
        "{:?}",
        commands_sent(&telnet)
    );
}

#[tokio::test]
async fn zone_bass_up_to_10_db_fills_the_state() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    telnet.send(b"Z2PSBAS 58\rZ2PSTRE 42\r");
    wait_until("the zone tone", || {
        avr.snapshot().zone(Zone::Zone2).treble.is_some()
    })
    .await;
    let state = avr.snapshot();
    assert_eq!(state.zone(Zone::Zone2).bass, ToneLevel::from_db(8));
    assert_eq!(state.zone(Zone::Zone2).treble, ToneLevel::from_db(-8));
}

#[tokio::test]
async fn device_methods_send_their_commands() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let device = avr.device();
    device.set_dimmer(DimmerMode::Dim).await.unwrap();
    device.dimmer_next().await.unwrap();
    device.set_eco_mode(EcoMode::Auto).await.unwrap();
    device.set_remote_lock(true).await.unwrap();
    device.set_video_select(false).await.unwrap();
    device.select_video_source(&Source::Game).await.unwrap();
    device.select_last_video_source().await.unwrap();
    device.select_record_source(&Source::Cd).await.unwrap();
    device.end_record_select().await.unwrap();
    let error = device
        .select_video_source(&Source::AirPlay)
        .await
        .unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    device
        .set_panel_lock(PanelLock::PanelAndVolume)
        .await
        .unwrap();
    device.set_panel_lock(PanelLock::Off).await.unwrap();
    device.channel_level_menu().await.unwrap();
    device.show_status().await.unwrap();
    device.restart_network().await.unwrap();
    avr.zone(Zone::Main)
        .unwrap()
        .sound_mode_next()
        .await
        .unwrap();
    avr.zone(Zone::Main)
        .unwrap()
        .sound_mode_previous()
        .await
        .unwrap();
    let error = avr
        .zone(Zone::Zone2)
        .unwrap()
        .sound_mode_next()
        .await
        .unwrap_err();
    assert!(error.is_unsupported(), "{error:?}");
    wait_until("the commands", || commands_sent(&telnet).len() >= 16).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "DIM DIM",
            "DIM SEL",
            "ECOAUTO",
            "SYREMOTE LOCK ON",
            "SVOFF",
            "SVGAME",
            "SVLAST",
            "SRCD",
            "SRSOURCE",
            "SYPANEL+V LOCK ON",
            "SYPANEL LOCK OFF",
            "MNCHL",
            "RCSHP0230030",
            "NSRBT",
            "MSRIGHT",
            "MSLEFT",
        ]
    );
}

#[tokio::test]
async fn bluetooth_and_quick_select_are_sent_and_read() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let device = avr.device();
    device.set_bluetooth_transmitter(true).await.unwrap();
    device
        .set_bluetooth_output(BluetoothOutputMode::BluetoothOnly)
        .await
        .unwrap();
    // The illumination is for Marantz receivers.
    let error = device
        .set_illumination(Illumination::Dim)
        .await
        .unwrap_err();
    assert!(error.is_unsupported(), "{error:?}");
    let main = avr.zone(Zone::Main).unwrap();
    let zone2 = avr.zone(Zone::Zone2).unwrap();
    main.select_quick_select(3).await.unwrap();
    zone2.store_quick_select(2).await.unwrap();
    let error = main.select_quick_select(7).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    wait_until("the commands", || commands_sent(&telnet).len() >= 4).await;
    assert_eq!(
        commands_sent(&telnet),
        ["BTTX ON", "BTTX BT", "MSQUICK3", "Z2QUICK2 MEMORY"]
    );
    telnet.send(b"BTTX OFF\rBTTX SP\rMSQUICK1\rZ2QUICK4\r");
    wait_until("the values", || {
        avr.snapshot().zone(Zone::Zone2).quick_select.is_some()
    })
    .await;
    let state = avr.snapshot();
    assert_eq!(state.device().bluetooth_transmitter, Some(false));
    assert_eq!(
        state.device().bluetooth_output,
        Some(BluetoothOutputMode::BluetoothAndSpeakers)
    );
    assert_eq!(state.zone(Zone::Main).quick_select, Some(1));
    assert_eq!(state.zone(Zone::Zone2).quick_select, Some(4));
}

#[tokio::test]
async fn picture_settings_are_sent_and_read() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let video = avr.video();
    video.set_picture_mode(PictureMode::Custom).await.unwrap();
    video.set_contrast(-5).await.unwrap();
    video.brightness_up().await.unwrap();
    video
        .set_noise_reduction(NoiseReduction::Mid)
        .await
        .unwrap();
    video.set_enhancer(12).await.unwrap();
    let error = video.set_enhancer(13).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    let error = video.set_contrast(51).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    wait_until("the commands", || commands_sent(&telnet).len() >= 5).await;
    assert_eq!(
        commands_sent(&telnet),
        ["PVCTM", "PVCN 045", "PVBR UP", "PVDNR MID", "PVENH 12"]
    );
    telnet.send(b"PVMOV\rPVCN 060\rPVDNR HI\r");
    wait_until("the picture values", || {
        avr.snapshot()
            .device()
            .picture_settings
            .noise_reduction
            .is_some()
    })
    .await;
    let picture = avr.snapshot().device().picture_settings;
    assert_eq!(picture.mode, Some(PictureMode::Movie));
    assert_eq!(picture.contrast, Some(10));
    assert_eq!(picture.noise_reduction, Some(NoiseReduction::High));
}

#[tokio::test]
async fn digital_codec_and_favorites_are_sent_and_read() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let device = avr.device();
    device.set_digital_codec(DigitalCodec::Dts).await.unwrap();
    device.select_favorite(2).await.unwrap();
    device.store_favorite(3).await.unwrap();
    let error = device.select_favorite(5).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    wait_until("the commands", || commands_sent(&telnet).len() >= 3).await;
    assert_eq!(
        commands_sent(&telnet),
        ["DCDTS", "ZMFAVORITE2", "ZMFAVORITE3 MEMORY"]
    );
    telnet.send(b"DCPCM\r");
    wait_until("the digital codec", || {
        avr.snapshot().device().digital_codec.is_some()
    })
    .await;
    assert_eq!(
        avr.snapshot().device().digital_codec,
        Some(DigitalCodec::Pcm)
    );
}

#[tokio::test]
async fn sound_steps_and_the_effect_level_are_sent_and_read() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let sound = avr.sound();
    sound.lfe_level_up().await.unwrap();
    sound.center_level_down().await.unwrap();
    sound.subwoofer_level_up(2).await.unwrap();
    sound.audio_delay_down().await.unwrap();
    sound.dialog_control_up().await.unwrap();
    sound.set_effect_level(10).await.unwrap();
    let error = sound.subwoofer_level_down(5).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    let error = sound.set_effect_level(0).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    wait_until("the commands", || commands_sent(&telnet).len() >= 6).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "PSLFE UP",
            "PSCLV DOWN",
            "PSSWL2 UP",
            "PSDELAY DOWN",
            "PSDIC UP",
            "PSEFF 10",
        ]
    );
    telnet.send(b"PSEFF 12\rPSEFF ON\r");
    wait_until("the effect", || {
        avr.snapshot().device().sound_settings.effect.is_some()
    })
    .await;
    let settings = avr.snapshot().device().sound_settings.clone();
    assert_eq!(settings.effect_level, Some(12));
    assert_eq!(settings.effect, Some(true));
}

#[tokio::test]
async fn dialog_level_dsx_and_height_gain_are_sent() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let sound = avr.sound();
    sound.set_dialog_level_adjust(true).await.unwrap();
    sound.set_dialog_level(-3).await.unwrap();
    sound.dialog_level_up().await.unwrap();
    sound.set_audyssey_dsx(AudysseyDsx::Wide).await.unwrap();
    sound.set_stage_width(2).await.unwrap();
    sound.stage_width_down().await.unwrap();
    sound.set_stage_height(-1).await.unwrap();
    sound.stage_height_up().await.unwrap();
    sound
        .set_height_gain(PliizHeightGain::Medium)
        .await
        .unwrap();
    sound
        .set_pro_logic_mode(ProLogicMode::ProLogic)
        .await
        .unwrap();
    sound
        .set_surround_back_mode(SurroundBackMode::MatrixOn)
        .await
        .unwrap();
    sound.set_front_height(true).await.unwrap();
    sound
        .set_dynamic_compression(DynamicCompression::Low)
        .await
        .unwrap();
    sound.set_auto_flag_detect(false).await.unwrap();
    let error = sound.set_dialog_level(13).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    let error = sound.set_stage_width(-11).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    wait_until("the commands", || commands_sent(&telnet).len() >= 14).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "PSDIL ON",
            "PSDIL 47",
            "PSDIL UP",
            "PSDSX ONW",
            "PSSTW 52",
            "PSSTW DOWN",
            "PSSTH 49",
            "PSSTH UP",
            "PSPHG MID",
            "PSMODE:PRO LOGIC",
            "PSSB:MTRX ON",
            "PSFH:ON",
            "PSDCO LOW",
            "PSAFD OFF",
        ]
    );
}

#[tokio::test]
async fn the_factory_reset_needs_the_last_key_once() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let device = avr.device();
    let old = device.reset_key();
    let key = device.reset_key();
    // The old key stopped being valid when the new one came.
    let error = device.factory_reset(old).await.unwrap_err();
    assert!(matches!(error, Error::ResetKeyInvalid), "{error:?}");
    assert!(error.is_invalid_input());
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        commands_sent(&telnet).is_empty(),
        "{:?}",
        commands_sent(&telnet)
    );
    device.factory_reset(key).await.unwrap();
    wait_until("the reset", || !commands_sent(&telnet).is_empty()).await;
    assert_eq!(commands_sent(&telnet), ["SYRST"]);
    // The next reset needs a new key.
    let used = device.reset_key();
    device.factory_reset(used).await.unwrap();
    wait_until("the second reset", || commands_sent(&telnet).len() >= 2).await;
}

#[tokio::test]
async fn auto_standby_and_sleep_work_in_every_zone() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let main = avr.zone(Zone::Main).unwrap();
    let zone2 = avr.zone(Zone::Zone2).unwrap();
    main.set_auto_standby(AutoStandby::Minutes30).await.unwrap();
    main.set_sleep(Sleep::minutes(45).unwrap()).await.unwrap();
    zone2.set_auto_standby(AutoStandby::Hours4).await.unwrap();
    zone2.set_sleep(Sleep::Off).await.unwrap();
    let error = zone2
        .set_auto_standby(AutoStandby::Minutes15)
        .await
        .unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    wait_until("the commands", || commands_sent(&telnet).len() >= 4).await;
    assert_eq!(
        commands_sent(&telnet),
        ["STBY30M", "SLP045", "Z2STBY4H", "Z2SLPOFF"]
    );
}

/// The commands that the client sent, without the queries.
fn commands_sent(telnet: &FakeTelnet) -> Vec<String> {
    sent_lines(telnet)
        .into_iter()
        .filter(|line| !is_query_line(line))
        .collect()
}

#[tokio::test]
async fn tone_events_change_the_state() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    telnet.send(b"PSTONE CTRL ON\rPSBAS 53\rPSTRE 44\r");
    wait_until("the tone values", || {
        avr.snapshot().zone(Zone::Main).treble.is_some()
    })
    .await;
    let state = avr.snapshot();
    assert_eq!(state.device().tone_control, Some(true));
    assert_eq!(state.zone(Zone::Main).bass, ToneLevel::from_db(3));
    assert_eq!(state.zone(Zone::Main).treble, Some(ToneLevel::MAIN_MIN));
}

#[tokio::test]
async fn tone_methods_turn_tone_control_on_first() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let tone = avr.tone();
    // The state does not say that tone control is on.
    tone.set_bass_db(-6).await.unwrap();
    tone.treble_up().await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 4).await;
    assert_eq!(
        commands_sent(&telnet),
        ["PSTONE CTRL ON", "PSBAS 44", "PSTONE CTRL ON", "PSTRE UP"]
    );
    // The receiver says that it is on. Then no switch command goes first.
    telnet.send(b"PSTONE CTRL ON\r");
    wait_until("tone control on", || {
        avr.snapshot().device().tone_control == Some(true)
    })
    .await;
    tone.bass_down().await.unwrap();
    tone.set_treble(ToneLevel::MAIN_MAX).await.unwrap();
    tone.set_enabled(false).await.unwrap();
    wait_until("more commands", || commands_sent(&telnet).len() >= 7).await;
    assert_eq!(
        commands_sent(&telnet)[4..],
        ["PSBAS DOWN", "PSTRE 56", "PSTONE CTRL OFF"]
    );
}

#[tokio::test]
async fn tone_steps_are_sent_at_the_ends() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    telnet.send(b"PSTONE CTRL ON\rPSBAS 56\rPSTRE 44\r");
    wait_until("the tone values", || {
        avr.snapshot().zone(Zone::Main).treble.is_some()
    })
    .await;
    let tone = avr.tone();
    tone.bass_up().await.unwrap();
    tone.treble_down().await.unwrap();
    telnet.send(b"PSBAS 44\rPSTRE 56\r");
    wait_until("the other ends", || {
        avr.snapshot().zone(Zone::Main).treble == Some(ToneLevel::MAIN_MAX)
    })
    .await;
    tone.bass_down().await.unwrap();
    tone.treble_up().await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 4).await;
    assert_eq!(
        commands_sent(&telnet),
        ["PSBAS UP", "PSTRE DOWN", "PSBAS DOWN", "PSTRE UP"]
    );
}

#[tokio::test]
async fn a_tone_level_out_of_range_is_refused() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    for db in [-7, 7, i8::MIN, i8::MAX] {
        let error = avr.tone().set_bass_db(db).await.unwrap_err();
        assert!(
            matches!(error, Error::ToneOutOfRange(value) if value == db),
            "{error:?}"
        );
        assert!(error.is_invalid_input());
        let error = avr.tone().set_treble_db(db).await.unwrap_err();
        assert!(
            matches!(error, Error::ToneOutOfRange(value) if value == db),
            "{error:?}"
        );
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        commands_sent(&telnet).is_empty(),
        "{:?}",
        sent_lines(&telnet)
    );
}

#[tokio::test]
async fn audyssey_methods_send_their_commands() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let audyssey = avr.audyssey();
    audyssey.set_dynamic_eq(true).await.unwrap();
    audyssey.set_multi_eq(MultiEq::Reference).await.unwrap();
    audyssey
        .set_reference_level_offset(ReferenceLevelOffset::Db5)
        .await
        .unwrap();
    audyssey
        .set_dynamic_volume(DynamicVolume::Medium)
        .await
        .unwrap();
    audyssey.set_lfc(false).await.unwrap();
    audyssey.set_containment_level(3).await.unwrap();
    audyssey.containment_amount_up().await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 7).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "PSDYNEQ ON",
            "PSMULTEQ:AUDYSSEY",
            "PSREFLEV 5",
            "PSDYNVOL MED",
            "PSLFC OFF",
            "PSCNTAMT 03",
            "PSCNTAMT UP"
        ]
    );
}

#[tokio::test]
async fn sound_methods_send_their_commands() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let sound = avr.sound();
    sound.set_room_size(RoomSize::Large).await.unwrap();
    sound.set_audio_restorer(AudioRestorer::Off).await.unwrap();
    sound.set_graphic_eq(true).await.unwrap();
    sound.set_cinema_eq(false).await.unwrap();
    sound.set_audio_delay(5).await.unwrap();
    sound.set_imax_high_pass(80).await.unwrap();
    sound.set_input_mode(InputMode::Hdmi).await.unwrap();
    sound.set_tactile_transducer(true).await.unwrap();
    sound.set_front_speakers(FrontSpeakers::B).await.unwrap();
    sound.set_speaker_preset(SpeakerPreset::Two).await.unwrap();
    sound.tactile_level_up().await.unwrap();
    sound.set_tactile_low_pass(60).await.unwrap();
    let level = ChannelLevel::from_half_db(-1).unwrap();
    sound.set_subwoofer_level(2, level).await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 13).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "PSRSZ L",
            "PSRSTR OFF",
            "PSGEQ ON",
            "PSCINEMA EQ.OFF",
            "PSDELAY 005",
            "PSIMAXHPF 080",
            "SDHDMI",
            "SSTTR ON",
            "PSFRONT SPB",
            "SPPR 2",
            "SSTTRLEV UP",
            "SSTTRLPF 060",
            "PSSWL2 495"
        ]
    );
}

#[tokio::test]
async fn sound_methods_refuse_numbers_out_of_range() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let sound = avr.sound();
    let level = ChannelLevel::from_half_db(0).unwrap();
    let errors = [
        (
            sound.set_audio_delay(501).await.unwrap_err(),
            Argument::AudioDelay,
        ),
        (
            sound.set_center_width(8).await.unwrap_err(),
            Argument::CenterWidth,
        ),
        (
            sound.set_imax_high_pass(65).await.unwrap_err(),
            Argument::ImaxHighPass,
        ),
        (
            sound.set_subwoofer_level(5, level).await.unwrap_err(),
            Argument::SubwooferNumber,
        ),
    ];
    for (error, what) in errors {
        assert_out_of_range(&error, what);
        assert!(error.is_invalid_input());
    }
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(
        commands_sent(&telnet).is_empty(),
        "{:?}",
        sent_lines(&telnet)
    );
}

#[tokio::test]
async fn center_width_uses_the_reported_name() {
    // Before the receiver reports a name, both names are sent.
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    avr.sound().set_center_width(3).await.unwrap();
    avr.sound().center_width_up().await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 4).await;
    assert_eq!(
        commands_sent(&telnet),
        ["PSCEN 03", "PSCEW 03", "PSCEN UP", "PSCEW UP"]
    );
    // After a report, only that name is sent.
    for (report, expected) in [
        (&b"PSCEW 02\r"[..], ["PSCEW 04", "PSCEW DOWN"]),
        (&b"PSCEN 02\r"[..], ["PSCEN 04", "PSCEN DOWN"]),
    ] {
        let telnet = FakeTelnet::start().await;
        let (avr, _http) = connected(telnet_config(telnet.port)).await;
        telnet.send(report);
        wait_until("the state", || {
            avr.snapshot()
                .device()
                .sound_settings
                .center_width_name
                .is_some()
        })
        .await;
        avr.sound().set_center_width(4).await.unwrap();
        avr.sound().center_width_down().await.unwrap();
        wait_until("the commands", || commands_sent(&telnet).len() >= 2).await;
        assert_eq!(commands_sent(&telnet), expected);
    }
}

#[tokio::test]
async fn mdax_medium_uses_the_reported_text() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let sound = avr.sound();
    sound.set_mdax(Mdax::Medium).await.unwrap();
    telnet.send(b"PSMDAX MED\r");
    wait_until("the state", || {
        avr.snapshot().device().sound_settings.mdax_medium_med
    })
    .await;
    assert_eq!(
        avr.snapshot().device().sound_settings.mdax,
        Some(Mdax::Medium)
    );
    sound.set_mdax(Mdax::Medium).await.unwrap();
    sound.set_mdax(Mdax::Low).await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 3).await;
    assert_eq!(
        commands_sent(&telnet),
        ["PSMDAX MID", "PSMDAX MED", "PSMDAX LOW"]
    );
}

#[tokio::test]
async fn subwoofer_uses_the_reported_form() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let sound = avr.sound();
    sound.set_subwoofer(true).await.unwrap();
    sound.set_subwoofer_level_adjust(false).await.unwrap();
    telnet.send(b"CVSW ON\r");
    wait_until("the state", || {
        avr.snapshot().device().sound_settings.subwoofer_cv
    })
    .await;
    sound.set_subwoofer(false).await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 3).await;
    assert_eq!(
        commands_sent(&telnet),
        ["PSSWR ON", "PSSWL OFF", "CVSW OFF"]
    );
}

#[tokio::test]
async fn a_silent_subwoofer_query_asks_for_the_channel_levels() {
    let telnet = FakeTelnet::start().await;
    let config = start_order_config(telnet.port);
    let (avr, _http) = connected(config).await;
    // The fake answers nothing, so `PSSWR ?` counts as not answered.
    wait_sent(&telnet, &["CV?"]).await;
    telnet.send(b"CVSW ON\rCVFL 50\rCVSW 50\rCVEND\r");
    wait_until("the state", || {
        avr.snapshot().device().sound_settings.subwoofer_cv
    })
    .await;
    avr.sound().set_subwoofer(false).await.unwrap();
    wait_until("the command", || !commands_sent(&telnet).is_empty()).await;
    assert_eq!(commands_sent(&telnet), ["CVSW OFF"]);
    assert_eq!(telnet.count_sent("CV?"), 1);
}

#[tokio::test]
async fn an_absent_subwoofer_query_asks_for_the_channel_levels_at_each_refresh() {
    let telnet = FakeTelnet::start().await;
    let config = start_order_config(telnet.port);
    let absent = QuerySet::EMPTY.with(Query::Subwoofer);
    let (avr, _http) = connected_with(config, |builder| builder.absent(absent)).await;
    let asked = |text: &str| telnet.count_sent(text);
    wait_until("the channel levels query", || asked("CV?") == 1).await;
    avr.telnet_refresh().await.unwrap();
    wait_until("the second query", || asked("CV?") == 2).await;
    avr.telnet_refresh_group(QueryGroup::Toggles).await.unwrap();
    wait_until("the third query", || asked("CV?") == 3).await;
    avr.telnet_ask(&[Ask::Group(QueryGroup::Toggles)])
        .await
        .unwrap();
    wait_until("the fourth query", || asked("CV?") == 4).await;
    avr.telnet_refresh_group(QueryGroup::Core).await.unwrap();
    avr.telnet_sync().await.unwrap();
    assert_eq!(asked("CV?"), 4);
    assert_eq!(asked("PSSWR ?"), 0);
}

#[tokio::test]
async fn set_absent_changes_the_info_and_later_refreshes() {
    let telnet = FakeTelnet::start().await;
    let config = start_order_config(telnet.port);
    let (avr, _http) = connected(config).await;
    let asked = |text: &str| telnet.count_sent(text);
    avr.telnet_sync().await.unwrap();
    assert_eq!((asked("PSSWR ?"), asked("CV?")), (1, 1));
    let before = avr.info();
    let absent = QuerySet::EMPTY
        .with(Query::Subwoofer)
        .with(Query::Zone2Power);
    avr.set_absent(absent);
    assert_eq!(avr.info().absent, absent);
    assert!(!avr.info().offers(Query::Subwoofer));
    assert_eq!(
        avr.http_reads(Query::Subwoofer),
        denon_marantz::HttpReads::EMPTY
    );
    assert!(!avr.info().offers(Query::Zone2Bass));
    // A value read before keeps the old set.
    assert!(before.absent.is_empty());
    assert!(before.offers(Query::Subwoofer));
    avr.telnet_refresh().await.unwrap();
    avr.telnet_sync().await.unwrap();
    assert_eq!((asked("PSSWR ?"), asked("CV?")), (1, 2));
    assert_eq!(asked("Z2?"), 1);
    avr.set_absent(QuerySet::EMPTY);
    assert_eq!(*avr.info(), *before);
    avr.telnet_refresh().await.unwrap();
    avr.telnet_sync().await.unwrap();
    assert_eq!((asked("PSSWR ?"), asked("CV?")), (2, 3));
    assert_eq!(asked("Z2?"), 2);
}

#[tokio::test]
async fn a_lower_reported_quick_select_keeps_the_given_one() {
    let telnet = FakeTelnet::start().await;
    let config = start_order_config(telnet.port);
    let (avr, _http) = connected_with(config, |builder| builder.quick_selects(6)).await;
    telnet.send(b"SSQS2QSN Day\r");
    wait_until("the quick select name", || {
        avr.with_state(|state| state.device().quick_select_names.len() == 2)
    })
    .await;
    assert_eq!(avr.info().reported_quick_selects, 6);
    assert!(avr.has_quick_select(6));
}

#[tokio::test]
async fn set_absent_before_the_telnet_connect_and_for_group_queries() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(start_order_config(telnet.port))
        .connect()
        .await
        .unwrap();
    let absent = QuerySet::EMPTY.with(Query::Subwoofer);
    avr.set_absent(absent);
    let info = avr.info();
    // The same set again keeps the value.
    avr.set_absent(absent);
    assert!(Arc::ptr_eq(&info, &avr.info()));
    avr.telnet_connect().await.unwrap();
    avr.telnet_sync().await.unwrap();
    let asked = |text: &str| telnet.count_sent(text);
    assert_eq!((asked("PSSWR ?"), asked("CV?")), (0, 1));
    avr.telnet_ask(&[Ask::Group(QueryGroup::Toggles)])
        .await
        .unwrap();
    avr.telnet_sync().await.unwrap();
    assert_eq!((asked("PSSWR ?"), asked("CV?")), (0, 2));
    avr.set_absent(QuerySet::EMPTY);
    avr.telnet_refresh_group(QueryGroup::Toggles).await.unwrap();
    avr.telnet_sync().await.unwrap();
    assert_eq!(asked("PSSWR ?"), 1);
}

#[tokio::test]
async fn set_absent_holds_for_the_queries_after_a_reconnect() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(start_order_config(telnet.port)).await;
    avr.telnet_sync().await.unwrap();
    let asked = |text: &str| telnet.count_sent(text);
    assert_eq!((asked("PSSWR ?"), asked("CV?")), (1, 1));
    avr.set_absent(QuerySet::EMPTY.with(Query::Subwoofer));
    telnet.close();
    wait_until("the queries after the reconnect", || asked("CV?") == 2).await;
    avr.telnet_sync().await.unwrap();
    wait_until("the second connection", || telnet.connections() == 2).await;
    assert_eq!((asked("PSSWR ?"), asked("CV?")), (1, 2));
}

#[tokio::test]
async fn set_absent_ends_the_subwoofer_follow_up_of_a_running_connection() {
    let telnet = FakeTelnet::start().await;
    let config = start_order_config(telnet.port);
    let (avr, _http) = connected(config).await;
    avr.telnet_sync().await.unwrap();
    assert_eq!(telnet.count_sent("CV?"), 1);
    avr.set_absent(QuerySet::EMPTY.with(Query::ChannelVolume));
    avr.telnet_refresh().await.unwrap();
    avr.telnet_sync().await.unwrap();
    assert_eq!(telnet.count_sent("PSSWR ?"), 2);
    assert_eq!(telnet.count_sent("CV?"), 1);
}

#[tokio::test]
async fn fetched_channel_levels_are_not_asked_again_after_a_subwoofer_miss() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    wait_sent(&telnet, &["CV?"]).await;
    // `CV?` is answered before `PSSWR ?` counts as not answered.
    telnet.send(b"CVFL 50\rCVEND\r");
    avr.telnet_sync().await.unwrap();
    assert_eq!(telnet.count_sent("PSSWR ?"), 1);
    assert_eq!(telnet.count_sent("CV?"), 1);
}

#[tokio::test]
async fn channel_volumes_are_sent_and_read() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let sound = avr.sound();
    let level = ChannelLevel::from_half_db(-3).unwrap();
    sound
        .set_channel_volume(Channel::FrontLeft, level)
        .await
        .unwrap();
    sound.channel_volume_up(Channel::Center).await.unwrap();
    sound
        .channel_volume_down(Channel::TopFrontLeft)
        .await
        .unwrap();
    sound.reset_channel_volumes().await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 4).await;
    assert_eq!(
        commands_sent(&telnet),
        ["CVFL 485", "CVC UP", "CVTFL DOWN", "CVZRL"]
    );
    telnet.send(b"CVFL 485\rCVSW2 50\rCV END\r");
    wait_until("the state", || {
        avr.snapshot().device().channel_volumes.len() == 2
    })
    .await;
    let state = avr.snapshot();
    let levels = &state.device().channel_volumes;
    assert_eq!(levels[0], (Channel::FrontLeft, level));
    assert_eq!(levels[1].0, Channel::Subwoofer2);
}

#[tokio::test]
async fn a_channel_list_that_did_not_end_is_not_joined_after_a_reconnect() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    telnet.send(b"CVC 50\r");
    wait_until("the level of the first connection", || {
        avr.snapshot().device().channel_volumes.len() == 1
    })
    .await;
    telnet.close();
    wait_until("the second connection", || telnet.connections() == 2).await;
    telnet.send(b"CVFL 50\rCVEND\r");
    wait_until("the list", || {
        !avr.snapshot().device().active_channels.is_empty()
    })
    .await;
    assert_eq!(
        avr.snapshot().device().active_channels,
        [Channel::FrontLeft]
    );
}

#[tokio::test]
async fn audyssey_methods_refuse_what_cannot_work() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let audyssey = avr.audyssey();
    // The offset needs Dynamic EQ, and the state says that it is off.
    telnet.send(b"PSDYNEQ OFF\r");
    wait_until("the state", || avr.snapshot().device().dynamic_eq.is_some()).await;
    let error = audyssey
        .set_reference_level_offset(ReferenceLevelOffset::Db0)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::DynamicEqOff), "{error:?}");
    assert!(error.is_blocked());
    for level in [0, 8, u8::MAX] {
        let error = audyssey.set_containment_level(level).await.unwrap_err();
        assert!(
            matches!(error, Error::ContainmentOutOfRange(value) if value == level),
            "{error:?}"
        );
    }
}

#[tokio::test]
async fn containment_steps_are_sent_at_the_ends() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let audyssey = avr.audyssey();
    for (line, end) in [
        (&b"PSCNTAMT 07\r"[..], ContainmentAmount::MAX),
        (b"PSCNTAMT 01\r", ContainmentAmount::MIN),
    ] {
        telnet.send(line);
        wait_until("the amount", || {
            avr.snapshot().device().containment_amount == Some(end)
        })
        .await;
        audyssey.containment_amount_up().await.unwrap();
        audyssey.containment_amount_down().await.unwrap();
    }
    wait_until("the commands", || commands_sent(&telnet).len() >= 4).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "PSCNTAMT UP",
            "PSCNTAMT DOWN",
            "PSCNTAMT UP",
            "PSCNTAMT DOWN"
        ]
    );
}

#[tokio::test]
async fn tone_control_is_not_turned_on_when_the_receiver_would_ignore_it() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let tone = avr.tone();
    telnet.send(b"PSDIRAC 2\r");
    wait_until("the filter", || {
        avr.snapshot().device().dirac_filter.is_some()
    })
    .await;
    for error in [
        tone.set_enabled(true).await.unwrap_err(),
        tone.set_bass_db(3).await.unwrap_err(),
    ] {
        assert!(
            matches!(error, Error::ToneControlBlocked(ToneBlocker::DiracFilter)),
            "{error:?}"
        );
        assert!(error.is_blocked());
    }
    // Any Dirac filter blocks it, also one that is not Dirac ART.
    telnet.send(b"OPDLSSL1TYP BC\rPSDIRAC 1\r");
    wait_until("the other filter", || {
        avr.snapshot().device().dirac_art_active() == Some(false)
    })
    .await;
    let error = tone.set_enabled(true).await.unwrap_err();
    assert!(
        matches!(error, Error::ToneControlBlocked(ToneBlocker::DiracFilter)),
        "{error:?}"
    );
    // Dynamic EQ does not block it: that is not confirmed for a receiver.
    telnet.send(b"PSDIRAC OFF\rPSDYNEQ ON\r");
    wait_until("dynamic eq", || {
        avr.snapshot().device().dynamic_eq == Some(true)
    })
    .await;
    tone.set_enabled(true).await.unwrap();
    wait_until("the command", || !commands_sent(&telnet).is_empty()).await;
    assert_eq!(commands_sent(&telnet), ["PSTONE CTRL ON"]);
    // Turning it off is never blocked.
    tone.set_enabled(false).await.unwrap();
    wait_until("the command", || commands_sent(&telnet).len() >= 2).await;
    assert_eq!(commands_sent(&telnet)[1], "PSTONE CTRL OFF");
    // If the state says that tone control is on, the levels work.
    telnet.send(b"PSTONE CTRL ON\r");
    wait_until("tone control on", || {
        avr.snapshot().device().tone_control == Some(true)
    })
    .await;
    tone.set_bass_db(3).await.unwrap();
    wait_until("the level", || commands_sent(&telnet).len() >= 3).await;
    assert_eq!(commands_sent(&telnet)[2], "PSBAS 53");
}

#[tokio::test]
async fn audyssey_settings_are_not_sent_while_a_dirac_filter_is_selected() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let audyssey = avr.audyssey();
    // Without a Dirac filter the commands go out.
    audyssey.set_dynamic_eq(true).await.unwrap();
    wait_until("the command", || !commands_sent(&telnet).is_empty()).await;
    assert_eq!(commands_sent(&telnet), ["PSDYNEQ ON"]);

    telnet.send(b"PSDIRAC 1\r");
    wait_until("the filter", || {
        avr.snapshot().device().dirac_filter == Some(DiracFilter::Slot1)
    })
    .await;
    let blocked = [
        audyssey.set_dynamic_eq(false).await,
        audyssey
            .set_reference_level_offset(ReferenceLevelOffset::Db0)
            .await,
        audyssey.set_dynamic_volume(DynamicVolume::Light).await,
        audyssey.set_lfc(true).await,
        audyssey.set_containment_level(3).await,
        audyssey.containment_amount_up().await,
        audyssey.containment_amount_down().await,
    ];
    for result in blocked {
        let error = result.unwrap_err();
        assert!(matches!(error, Error::AudysseyBlockedByDirac), "{error:?}");
        assert!(error.is_blocked());
    }
    assert_eq!(commands_sent(&telnet), ["PSDYNEQ ON"]);
    // Selecting a MultEQ mode is the way back to Audyssey: it is sent.
    audyssey.set_multi_eq(MultiEq::Reference).await.unwrap();
    wait_until("the mode", || commands_sent(&telnet).len() >= 2).await;
    assert_eq!(commands_sent(&telnet)[1], "PSMULTEQ:AUDYSSEY");
    // With Dirac off again, the others go out.
    telnet.send(b"PSDIRAC OFF\r");
    wait_until("the filter is off", || {
        avr.snapshot().device().dirac_filter == Some(DiracFilter::Off)
    })
    .await;
    audyssey.set_lfc(true).await.unwrap();
    wait_until("the command", || commands_sent(&telnet).len() >= 3).await;
    assert_eq!(commands_sent(&telnet)[2], "PSLFC ON");
}

#[tokio::test]
async fn dynamic_eq_off_blocks_before_the_dirac_filter_is_known() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver_with_info(AVR_X_DIRAC_INFO).await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    // No Dirac filter known yet: Dynamic EQ off blocks the reference level
    // offset, and the rest stays unknown.
    telnet.send(b"PSDYNEQ OFF\r");
    wait_until("dynamic eq", || {
        avr.snapshot().device().dynamic_eq == Some(false)
    })
    .await;
    assert_eq!(
        avr.setting_status(Feature::ReferenceLevelOffset),
        SettingStatus::Blocked(Blocker::DynamicEqOff)
    );
    for feature in [Feature::ToneControl, Feature::Audyssey] {
        assert_eq!(avr.setting_status(feature), SettingStatus::Unknown);
    }
    telnet.send(b"PSDYNEQ ON\r");
    wait_until("dynamic eq", || {
        avr.snapshot().device().dynamic_eq == Some(true)
    })
    .await;
    assert_eq!(
        avr.setting_status(Feature::ReferenceLevelOffset),
        SettingStatus::Unknown
    );
}

#[tokio::test]
async fn setting_status_agrees_with_the_setters() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver_with_info(AVR_X_DIRAC_INFO).await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    let features = [
        Feature::ToneControl,
        Feature::Audyssey,
        Feature::ReferenceLevelOffset,
    ];
    // Nothing is known yet.
    for feature in features {
        assert_eq!(avr.setting_status(feature), SettingStatus::Unknown);
    }
    assert_eq!(avr.setting_status(Feature::Dirac), SettingStatus::Available);

    // Dirac off, Dynamic EQ off: only the reference level offset is blocked.
    telnet.send(b"PSDIRAC OFF\rPSDYNEQ OFF\r");
    wait_until("the state", || {
        avr.snapshot().device().dynamic_eq == Some(false)
            && avr.snapshot().device().dirac_filter == Some(DiracFilter::Off)
    })
    .await;
    assert_eq!(
        avr.setting_status(Feature::ToneControl),
        SettingStatus::Available
    );
    assert_eq!(
        avr.setting_status(Feature::Audyssey),
        SettingStatus::Available
    );
    assert_eq!(
        avr.setting_status(Feature::ReferenceLevelOffset),
        SettingStatus::Blocked(Blocker::DynamicEqOff)
    );
    // Tone control off does not block turning it on.
    telnet.send(b"PSTONE CTRL OFF\r");
    wait_until("tone control", || {
        avr.snapshot().device().tone_control == Some(false)
    })
    .await;
    assert_eq!(
        avr.setting_status(Feature::ToneControl),
        SettingStatus::Available
    );
    avr.tone().set_enabled(true).await.unwrap();
    avr.audyssey().set_dynamic_eq(true).await.unwrap();
    let error = avr
        .audyssey()
        .set_reference_level_offset(ReferenceLevelOffset::Db0)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::DynamicEqOff), "{error:?}");
    wait_until("the commands", || commands_sent(&telnet).len() >= 2).await;

    // Dynamic EQ on: the reference level offset is not blocked.
    telnet.send(b"PSDYNEQ ON\r");
    wait_until("dynamic eq", || {
        avr.snapshot().device().dynamic_eq == Some(true)
    })
    .await;
    assert_eq!(
        avr.setting_status(Feature::ReferenceLevelOffset),
        SettingStatus::Available
    );
    avr.audyssey()
        .set_reference_level_offset(ReferenceLevelOffset::Db0)
        .await
        .unwrap();
    wait_until("the command", || commands_sent(&telnet).len() >= 3).await;

    // A Dirac filter blocks all three, and the setters refuse.
    telnet.send(b"PSDIRAC 1\r");
    wait_until("the filter", || {
        avr.snapshot().device().dirac_filter == Some(DiracFilter::Slot1)
    })
    .await;
    for feature in features {
        let status = avr.setting_status(feature);
        assert_eq!(status, SettingStatus::Blocked(Blocker::DiracFilter));
        assert!(!status.can_send());
    }
    let error = avr.tone().set_enabled(true).await.unwrap_err();
    assert!(
        matches!(error, Error::ToneControlBlocked(ToneBlocker::DiracFilter)),
        "{error:?}"
    );
    let error = avr.audyssey().set_dynamic_eq(true).await.unwrap_err();
    assert!(matches!(error, Error::AudysseyBlockedByDirac), "{error:?}");
    let error = avr
        .audyssey()
        .set_reference_level_offset(ReferenceLevelOffset::Db0)
        .await
        .unwrap_err();
    assert!(matches!(error, Error::AudysseyBlockedByDirac), "{error:?}");
    // The toggle has the same check as the setter.
    let error = avr.toggle(Toggle::DynamicEq).await.unwrap_err();
    assert!(matches!(error, Error::AudysseyBlockedByDirac), "{error:?}");
    // The LFC value is not known, and the Dirac check still comes first.
    let error = avr.toggle(Toggle::Lfc).await.unwrap_err();
    assert!(matches!(error, Error::AudysseyBlockedByDirac), "{error:?}");
    assert_eq!(commands_sent(&telnet).len(), 3);
}

#[tokio::test]
async fn auro_setters_follow_the_sound_mode() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver_with_info(AVR_X_INFO).await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    let sound = avr.sound();
    let mode_is = |mode: &str| avr.snapshot().zone(Zone::Main).sound_mode.as_deref() == Some(mode);

    // The sound mode is not known: the setter sends.
    assert_eq!(avr.setting_status(Feature::Auro), SettingStatus::Unknown);
    sound
        .set_auro_matic_preset(AuroMatic3dPreset::Medium)
        .await
        .unwrap();
    wait_until("the first command", || !commands_sent(&telnet).is_empty()).await;

    // Stereo: every Auro setter is refused and sends nothing.
    telnet.send(b"MSSTEREO\r");
    wait_until("stereo", || mode_is("STEREO")).await;
    assert_eq!(
        avr.setting_status(Feature::Auro),
        SettingStatus::Blocked(Blocker::SoundMode)
    );
    for result in [
        sound.set_auro_3d_mode(Auro3dMode::Direct).await,
        sound.set_auro_matic_preset(AuroMatic3dPreset::Large).await,
        sound.set_auro_matic_strength(5).await,
        sound.auro_matic_strength_up().await,
        sound.auro_matic_strength_down().await,
    ] {
        assert!(
            matches!(result, Err(Error::AuroBlockedBySoundMode)),
            "{result:?}"
        );
    }

    // Auro 2D Surround: the setters send.
    telnet.send(b"MSAURO2DSURR\r");
    wait_until("auro 2d surround", || mode_is("AURO2DSURR")).await;
    assert_eq!(avr.setting_status(Feature::Auro), SettingStatus::Available);
    sound.set_auro_matic_strength(5).await.unwrap();
    wait_until("the second command", || commands_sent(&telnet).len() >= 2).await;
    assert_eq!(commands_sent(&telnet), ["PSAUROPR MED", "PSAUROST 05"]);
}

#[tokio::test]
async fn toggle_from_checks_the_dirac_filter_in_the_given_state() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    telnet.send(b"PSDIRAC 1\r");
    wait_until("the filter", || {
        avr.snapshot().device().dirac_filter == Some(DiracFilter::Slot1)
    })
    .await;
    let mut state = avr.snapshot();
    assert_eq!(state.device().dirac_filter, Some(DiracFilter::Slot1));
    let error = avr.toggle_from(&state, Toggle::Lfc).await.unwrap_err();
    assert!(matches!(error, Error::AudysseyBlockedByDirac), "{error:?}");
    let filter_off = Command::SetDiracFilter(DiracFilter::Off);
    state.apply_command(avr.info().brand, Zone::Main, &filter_off);
    let error = avr.toggle_from(&state, Toggle::Lfc).await.unwrap_err();
    assert!(
        matches!(error, Error::ToggleStateUnknown(Toggle::Lfc)),
        "{error:?}"
    );
    state.apply_command(avr.info().brand, Zone::Main, &Command::Lfc(true));
    let sent = avr.toggle_from(&state, Toggle::Lfc).await.unwrap();
    assert_eq!(sent, Command::Lfc(false));
    wait_until("the command", || !commands_sent(&telnet).is_empty()).await;
    assert_eq!(commands_sent(&telnet), ["PSLFC OFF"]);
}

#[tokio::test]
async fn a_toggle_sends_the_other_value_and_returns_it() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let error = avr.toggle(Toggle::GraphicEq).await.unwrap_err();
    assert!(
        matches!(error, Error::ToggleStateUnknown(Toggle::GraphicEq)),
        "{error:?}"
    );
    assert!(!avr.info().zones.contains(&Zone::Zone3));
    let error = avr.toggle(Toggle::Power(Zone::Zone3)).await.unwrap_err();
    assert!(matches!(error, Error::NoSuchZone(Zone::Zone3)), "{error:?}");
    telnet.send(b"PSGEQ ON\rZ2ON\r");
    wait_until("the values", || {
        let state = avr.snapshot();
        state.device().sound_settings.graphic_eq == Some(true)
            && state.zone(Zone::Zone2).power == Some(Power::On)
    })
    .await;
    let sent = avr.toggle(Toggle::GraphicEq).await.unwrap();
    assert_eq!(
        sent,
        Command::SetSoundSetting(SoundSettingValue::GraphicEq(false))
    );
    let sent = avr.toggle(Toggle::Power(Zone::Zone2)).await.unwrap();
    assert_eq!(sent, Command::PowerStandby);
    wait_until("the commands", || commands_sent(&telnet).len() >= 2).await;
    assert_eq!(commands_sent(&telnet), ["PSGEQ OFF", "Z2OFF"]);
    // A copy with the sent commands switches back before the receiver
    // answers.
    let mut state = avr.snapshot();
    for expected in [false, true, false] {
        let sent = avr.toggle_from(&state, Toggle::GraphicEq).await.unwrap();
        assert_eq!(
            sent,
            Command::SetSoundSetting(SoundSettingValue::GraphicEq(expected))
        );
        state.apply_command(avr.info().brand, Zone::Main, &sent);
    }
    wait_until("the commands", || commands_sent(&telnet).len() >= 5).await;
    assert_eq!(
        commands_sent(&telnet)[2..],
        ["PSGEQ OFF", "PSGEQ ON", "PSGEQ OFF"]
    );
    let error = avr
        .toggle_from(&state, Toggle::Power(Zone::Zone3))
        .await
        .unwrap_err();
    assert!(matches!(error, Error::NoSuchZone(Zone::Zone3)), "{error:?}");
}

#[tokio::test]
async fn setting_status_without_dirac_needs_no_filter_value() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    assert_eq!(
        avr.setting_status(Feature::Dirac),
        SettingStatus::Unsupported
    );
    // The receiver never reports a filter, so these are not left unknown.
    assert_eq!(
        avr.setting_status(Feature::ToneControl),
        SettingStatus::Available
    );
    assert_eq!(
        avr.setting_status(Feature::Audyssey),
        SettingStatus::Available
    );
    // The offset still depends on Dynamic EQ.
    assert_eq!(
        avr.setting_status(Feature::ReferenceLevelOffset),
        SettingStatus::Unknown
    );
}

#[tokio::test]
async fn the_channel_level_page_is_not_asked_for_while_dirac_art_is_active() {
    let receiver = avr_x_receiver().await;
    let web_interface = common::Fake::start(|seen| match seen.path.as_str() {
        "/ajax/speakers/get_config?type=4" => Reply::Body(DISTANCES_PAGE.to_vec()),
        "/ajax/option/get_config?type=3" => Reply::Body(CHANNEL_LEVELS_PAGE.to_vec()),
        _ => Reply::Status(404),
    })
    .await;
    let telnet = FakeTelnet::start().await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .web_interface_port(web_interface.port)
        .web_interface_config(common::test_http_config())
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    let asked = |web_interface: &common::Fake| {
        web_interface
            .requests()
            .iter()
            .filter(|seen| seen.path.ends_with("type=3"))
            .count()
    };
    // The kind of the filter is not known: the page is asked for.
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(result.channel_levels, PageStatus::Read);
    assert_eq!(asked(&web_interface), 1);
    // Dirac ART is active: it is not asked for, and the levels stay.
    telnet.send(b"OPDLSSL2TYP ART\rPSDIRAC 2\r");
    wait_until("the filter", || {
        avr.snapshot().device().dirac_art_active() == Some(true)
    })
    .await;
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(
        result.channel_levels,
        PageStatus::Skipped(SkipReason::DiracArt)
    );
    assert_eq!(result.distances, PageStatus::Read);
    assert_eq!(asked(&web_interface), 1);
    assert_eq!(avr.snapshot().device().active_channels.len(), 13);
    // A filter of another kind does not stop it.
    telnet.send(b"OPDLSSL1TYP BC\rPSDIRAC 1\r");
    wait_until("the other filter", || {
        avr.snapshot().device().dirac_art_active() == Some(false)
    })
    .await;
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(result.channel_levels, PageStatus::Read);
    assert_eq!(asked(&web_interface), 2);
}

#[tokio::test]
async fn dirac_needs_a_receiver_that_supports_it() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let error = avr.dirac().unwrap_err();
    assert!(matches!(error, Error::DiracNotSupported), "{error:?}");
    assert!(error.is_unsupported());

    let http = avr_x_receiver_with_info(AVR_X_DIRAC_INFO).await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    avr.dirac()
        .unwrap()
        .set_filter(DiracFilter::Slot2)
        .await
        .unwrap();
    wait_until("the command", || !commands_sent(&telnet).is_empty()).await;
    assert_eq!(commands_sent(&telnet), ["PSDIRAC 2"]);
}

#[tokio::test]
async fn the_other_tuner_methods_send_their_commands() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let tuner = avr.tuner();
    tuner.frequency_down().await.unwrap();
    tuner
        .set_frequency(TunerFrequency::from_hundredths(8750).unwrap())
        .await
        .unwrap();
    tuner.set_mode(TunerMode::Manual).await.unwrap();
    tuner.preset_up().await.unwrap();
    tuner.preset_down().await.unwrap();
    let error = tuner.store_preset(0, None).await.unwrap_err();
    assert!(error.is_invalid_input(), "{error:?}");
    wait_until("the commands", || commands_sent(&telnet).len() >= 5).await;
    assert_eq!(
        commands_sent(&telnet),
        ["TFANDOWN", "TFAN008750", "TMANMANUAL", "TPANUP", "TPANDOWN"]
    );
}

#[tokio::test]
async fn hd_tuner_methods_send_their_commands() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let tuner = avr.tuner();
    tuner.hd_frequency_up().await.unwrap();
    tuner.hd_frequency_down().await.unwrap();
    tuner.select_hd_multicast(2).await.unwrap();
    tuner.set_hd_band(HdRadioBand::Fm).await.unwrap();
    tuner.set_hd_mode(HdTuningMode::AutoHd).await.unwrap();
    tuner.hd_preset_up().await.unwrap();
    tuner.hd_preset_down().await.unwrap();
    tuner.select_hd_preset(3, None).await.unwrap();
    tuner.store_hd_preset(12, None).await.unwrap();
    let fm = TunerFrequency::from_hundredths(8750).unwrap();
    tuner.set_hd_frequency(fm).await.unwrap();
    tuner.set_hd_frequency_multicast(fm, 5).await.unwrap();
    for error in [
        tuner.set_hd_frequency_multicast(fm, 9).await.unwrap_err(),
        tuner.select_hd_multicast(9).await.unwrap_err(),
        tuner.select_hd_preset(57, None).await.unwrap_err(),
        tuner.store_hd_preset(0, None).await.unwrap_err(),
    ] {
        assert!(error.is_invalid_input(), "{error:?}");
    }
    wait_until("the commands", || commands_sent(&telnet).len() >= 11).await;
    assert_eq!(
        commands_sent(&telnet),
        [
            "TFHDUP",
            "TFHDDOWN",
            "TFHDMC2",
            "TMHDFM",
            "TMHDAUTOHD",
            "TPHDUP",
            "TPHDDOWN",
            "TPHD03",
            "TPHDMEM12",
            "TFHD008750",
            "TFHD008750MC5",
        ]
    );
}

#[tokio::test]
async fn dirac_slots_are_chosen_by_number_and_by_name() {
    let http = avr_x_receiver_with_info(AVR_X_DIRAC_INFO).await;
    let telnet = FakeTelnet::start().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    let dirac = avr.dirac().unwrap();
    dirac.select_slot(1).await.unwrap();
    dirac.set_filter(DiracFilter::Off).await.unwrap();
    for number in [0, 4] {
        let error = dirac.select_slot(number).await.unwrap_err();
        assert!(matches!(error, Error::DiracSlotOutOfRange(n) if n == number));
        assert!(error.is_invalid_input());
    }
    // Names come from the state.
    let error = dirac.select_slot_by_name("Dirac ART").await.unwrap_err();
    assert!(matches!(error, Error::UnknownDiracSlot(_)), "{error:?}");
    telnet.send(b"OPDLSSL3NAME Dirac ART      \rOPDLSSL3IMP ON\rOPDLSSL3TYP ART\rOPDLS END\r");
    wait_until("the slot", || {
        avr.snapshot()
            .device()
            .dirac_filter_named("dirac art")
            .is_some()
    })
    .await;
    dirac.select_slot_by_name("dirac art").await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 3).await;
    assert_eq!(
        commands_sent(&telnet),
        ["PSDIRAC 1", "PSDIRAC OFF", "PSDIRAC 3"]
    );
}

#[tokio::test]
async fn dirac_slot_events_fill_the_slots() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let mut changes = avr.changes();
    telnet.send(b"OPDLSSL2NAME Dirac ART      \rOPDLSSL2IMP ON\rOPDLSSL2TYP ART\rOPDLS END\r");
    wait_until("the slot", || {
        avr.snapshot().device().dirac_slots[1].kind.is_some()
    })
    .await;
    let slot = avr.snapshot().device().dirac_slots[1].clone();
    assert_eq!(slot.name.as_deref(), Some("Dirac ART"));
    assert_eq!(slot.imported, Some(true));
    assert_eq!(slot.kind.as_deref(), Some("ART"));
    let change = changes.recv().await.unwrap();
    assert_eq!(change.setting, Setting::DiracSlot(2));
}

#[tokio::test]
async fn source_events_fill_the_source_list() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let mut changes = avr.changes();
    telnet.send(
        b"SSFUNMPLAY Apple TV   \rSSFUNTV TV Audio\rSSFUN END\rSSSODMPLAY USE\rSSSODTV DEL\rSSSOD END\r",
    );
    wait_until("the sources", || {
        avr.snapshot()
            .device()
            .sources
            .get(&src("TV"))
            .is_some_and(|source| source.in_use.is_some())
    })
    .await;
    let state = avr.snapshot();
    let sources = &state.device().sources;
    assert_eq!(sources.name(&src("MPLAY")), Some("Apple TV"));
    assert_eq!(sources.name(&src("TV")), Some("TV Audio"));
    assert_eq!(sources.get(&src("MPLAY")).unwrap().in_use, Some(true));
    assert_eq!(sources.get(&src("TV")).unwrap().in_use, Some(false));
    let change = changes.recv().await.unwrap();
    assert_eq!(change.setting, Setting::Sources);
}

const NET_AUDIO_PAGE: &[u8] =
    include_bytes!("../../denon-marantz-proto/tests/data/xml/AVR-3312-formNetAudio_StatusXml.xml");
const HD_RADIO_PAGE: &[u8] =
    include_bytes!("../../denon-marantz-proto/tests/data/xml/Own-formTuner_HdXml-playing.xml");

#[tokio::test]
async fn now_playing_is_read_for_the_source_that_plays() {
    static PAGES: [(&str, &[u8]); 3] = [
        ("/goform/formNetAudio_StatusXml.xml", NET_AUDIO_PAGE),
        ("/goform/formTuner_HdXml.xml", HD_RADIO_PAGE),
        ("/goform/formTuner_TunerXml.xml", TUNER_PAGE),
    ];
    let http = avr_x_receiver_with_pages(AVR_X_INFO, &PAGES).await;
    let telnet = FakeTelnet::start().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    let source = |name: &'static str| {
        wait_until("the source", || {
            avr.snapshot().zone(Zone::Main).source == Some(src(name))
        })
    };

    // A source that does not play anything: no page, no picture.
    telnet.send(b"SICD\r");
    source("CD").await;
    assert_eq!(
        avr.update_now_playing().await.unwrap(),
        PageStatus::Skipped(SkipReason::NoPlayingSource)
    );
    assert_eq!(avr.artwork_url(), None);

    // Network audio.
    telnet.send(b"SINET\r");
    source("NET").await;
    assert_eq!(avr.update_now_playing().await.unwrap(), PageStatus::Read);
    let state = avr.snapshot();
    let now = &state.device().now_playing;
    assert_eq!(
        now.title.as_deref(),
        Some("Moetley Crüe - Girls, girls, girls")
    );
    assert_eq!(now.is_playing(), Some(true));
    let cover = avr.artwork_url().unwrap();
    assert!(cover.contains("/NetAudio/art.asp-jpg?"), "{cover}");
    // The address changes with the title.
    telnet.send(b"NSE1Another song\r");
    wait_until("the title", || {
        avr.snapshot().device().now_playing.title.as_deref() == Some("Another song")
    })
    .await;
    assert_ne!(avr.artwork_url().unwrap(), cover);

    // HD radio.
    telnet.send(b"SIHDRADIO\r");
    source("HDRADIO").await;
    assert_eq!(avr.update_now_playing().await.unwrap(), PageStatus::Read);
    assert_eq!(
        avr.snapshot().device().now_playing.station.as_deref(),
        Some("WXYZ-HD2")
    );
    assert!(
        avr.artwork_url()
            .unwrap()
            .ends_with("/img/album%20art_S.png")
    );

    // The tuner: the band and the frequency, and no title.
    telnet.send(b"SITUNER\r");
    source("TUNER").await;
    assert_eq!(avr.update_now_playing().await.unwrap(), PageStatus::Read);
    let state = avr.snapshot();
    assert!(state.device().now_playing.is_empty());
    assert_eq!(state.device().tuner.band, Some(TunerBand::Fm));
    assert_eq!(state.device().tuner.frequency.unwrap().hundredths(), 8750);

    // Back to a source that plays nothing: what was known is cleared.
    telnet.send(b"SICD\r");
    source("CD").await;
    avr.update_now_playing().await.unwrap();
    assert!(avr.snapshot().device().now_playing.is_empty());
}

#[tokio::test]
async fn an_ipv6_host_works_with_and_without_brackets() {
    let http = avr_x_receiver_on(LOOPBACK_V6).await;
    for host in ["[::1]", "::1"] {
        let telnet = FakeTelnet::start_on(LOOPBACK_V6).await;
        let avr = Avr::builder(host)
            .http_config(common::test_http_config())
            .background_pause(Duration::ZERO)
            .probes(&[(ReceiverType::AvrX, http.port)])
            .description_port(http.port)
            .telnet_config(telnet_config(telnet.port))
            .connect()
            .await
            .unwrap();
        assert_eq!(avr.info().host, "::1");
        avr.telnet_connect().await.unwrap();
        telnet.send(b"SINET\r");
        wait_until("the source", || {
            avr.snapshot().zone(Zone::Main).source == Some(src("NET"))
        })
        .await;
        let cover = avr.artwork_url().unwrap();
        let start = format!("http://[::1]:{}/", http.port);
        assert!(cover.starts_with(&start), "{cover}");
    }
}

#[tokio::test]
async fn now_playing_is_requested_for_the_source_that_plays() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    // Nothing plays: nothing is sent.
    telnet.send(b"SICD\r");
    wait_until("the source", || {
        avr.snapshot().zone(Zone::Main).source == Some(src("CD"))
    })
    .await;
    avr.telnet_refresh_now_playing().await.unwrap();
    assert_eq!(telnet.count_sent("NSE"), 0);
    telnet.send(b"SINET\r");
    wait_until("the source", || {
        avr.snapshot().zone(Zone::Main).source == Some(src("NET"))
    })
    .await;
    avr.telnet_refresh_now_playing().await.unwrap();
    wait_until("the request", || telnet.was_sent("NSE")).await;
    telnet.send(b"SITUNER\r");
    wait_until("the source", || {
        avr.snapshot().zone(Zone::Main).source == Some(src("TUNER"))
    })
    .await;
    avr.telnet_refresh_now_playing().await.unwrap();
    wait_until("the tuner request", || telnet.was_sent("TFANNAME?")).await;
    // The receiver has no DAB tuner.
    assert!(!telnet.was_sent("DAODR ?"));
}

#[tokio::test]
async fn refresh_uses_telnet_when_it_is_open_and_the_page_when_it_is_not() {
    static PAGES: [(&str, &[u8]); 1] = [("/goform/formNetAudio_StatusXml.xml", NET_AUDIO_PAGE)];
    let http = avr_x_receiver_with_pages(AVR_X_INFO, &PAGES).await;
    let telnet = FakeTelnet::start().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    // The state needs a source that plays, for both ways.
    avr.telnet_connect().await.unwrap();
    telnet.send(b"SINET\r");
    wait_until("the source", || {
        avr.snapshot().zone(Zone::Main).source == Some(src("NET"))
    })
    .await;
    avr.refresh_now_playing().await.unwrap();
    wait_until("the request", || telnet.was_sent("NSE")).await;
    assert!(avr.snapshot().device().now_playing.is_empty());
    // The answer of the receiver fills the state.
    telnet.send(b"NSE0Now Playing\rNSE1Song\r");
    wait_until("the title", || {
        avr.snapshot().device().now_playing.title.as_deref() == Some("Song")
    })
    .await;

    avr.telnet_disconnect().await;
    avr.refresh_now_playing().await.unwrap();
    assert_eq!(
        avr.snapshot().device().now_playing.title.as_deref(),
        Some("Moetley Crüe - Girls, girls, girls")
    );
}

#[tokio::test]
async fn refresh_reads_http_and_asks_on_telnet_when_it_is_open() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    let appcommand = || http.count_path("/goform/AppCommand.xml");
    // Without telnet only HTTP is read, and the zone names come with it.
    let before = appcommand();
    avr.refresh().await.unwrap();
    assert!(appcommand() > before);
    assert!(avr.snapshot().zone(Zone::Main).name.is_some());
    assert_eq!(telnet.received(), "");

    // With telnet the queries are sent again too.
    avr.telnet_connect().await.unwrap();
    wait_until("the first query", || telnet.was_sent("SI?")).await;
    let asked = telnet.count_sent("SI?");
    let before = appcommand();
    avr.refresh().await.unwrap();
    assert_eq!(appcommand(), before + 1);
    // Only the zone names are read over HTTP, the rest comes from telnet.
    let last = http.requests().pop().unwrap();
    let body = String::from_utf8_lossy(&last.body);
    assert!(body.contains("GetZoneName"), "{body}");
    assert!(!body.contains("GetAllZoneVolume"), "{body}");
    // The default groups of this test have the device settings.
    assert!(!body.contains("GetDimmer"), "{body}");
    assert_eq!(
        avr.snapshot().zone(Zone::Zone2).name.as_deref(),
        Some("Kitchen")
    );
    wait_until("the queries again", || telnet.count_sent("SI?") > asked).await;
}

#[tokio::test]
async fn refresh_reads_the_device_settings_that_telnet_does_not_fetch() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let config = start_order_config(telnet.port);
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(config)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    status_is(&avr, TelnetStatus::Connected).await;
    assert_eq!(avr.snapshot().device().dimmer, None);

    avr.refresh().await.unwrap();
    let last = http.requests().pop().unwrap();
    let body = String::from_utf8_lossy(&last.body);
    for command in ["GetZoneName", "GetAutoStandby", "GetDimmer", "GetECO"] {
        assert!(body.contains(command), "{command}: {body}");
    }
    let state = avr.snapshot();
    assert_eq!(state.device().dimmer, Some(DimmerMode::Dim));
    assert_eq!(state.device().eco_mode, Some(EcoMode::On));
    assert_eq!(
        state.zone(Zone::Main).auto_standby,
        Some(AutoStandby::Minutes60)
    );
    assert_eq!(state.zone(Zone::Zone2).name.as_deref(), Some("Kitchen"));
}

#[tokio::test]
async fn the_status_is_reset_when_the_avr_is_dropped_before_the_task_runs() {
    // This test runs on one thread, so the task does not run before the drop.
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    let status = avr.telnet_status();
    avr.telnet_connect().await.unwrap();
    assert_eq!(*status.borrow(), TelnetStatus::Connected);
    drop(avr);
    wait_until("the status", || {
        *status.borrow() == TelnetStatus::Disconnected
    })
    .await;
    telnet.assert_closes(1).await;
}

#[tokio::test]
#[cfg_attr(
    windows,
    ignore = "a Windows loopback socket takes 16 MiB without blocking"
)]
async fn a_stop_does_not_wait_for_a_write_that_is_blocked() {
    // A port that takes the connection and never reads, so the writes block
    // when the buffers are full.
    let socket = common::free_socket(LOOPBACK);
    // Accepted sockets keep the small buffer.
    socket.set_recv_buffer_size(4096).unwrap();
    let listener = socket.listen(1).unwrap();
    let port = listener.local_addr().unwrap().port();
    let (written, first_bytes) = tokio::sync::oneshot::channel();
    let holder = tokio::spawn(async move {
        let (socket, _) = listener.accept().await.unwrap();
        // The first bytes show that the write has started.
        socket.readable().await.unwrap();
        let _ = written.send(());
        std::future::pending::<()>().await;
    });
    let http = avr_x_receiver().await;
    let mut config = telnet_config(port);
    // Above `WAIT_LIMIT`, so that the write stays blocked during the waits.
    config.write_timeout = WAIT_LIMIT * 2;
    config.query_groups = &[];
    let avr = Arc::new(
        fake_builder(&http, ReceiverType::AvrX)
            .telnet_config(config)
            .connect()
            .await
            .unwrap(),
    );
    avr.telnet_connect().await.unwrap();
    // Lines of the longest size, until the buffers of both sockets are full.
    let line = "A".repeat(MAX_LINE_LEN - 1);
    let sent = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let sender = tokio::spawn({
        let (avr, sent) = (avr.clone(), sent.clone());
        async move {
            loop {
                if let Err(error) = avr.telnet_send(Zone::Main, Command::Raw(&line)).await {
                    return error;
                }
                sent.fetch_add(1, Ordering::Relaxed);
            }
        }
    });
    timeout(WAIT_LIMIT, first_bytes)
        .await
        .expect("the write did not start")
        .unwrap();
    // The write is blocked when no more lines are sent. Two checks in a
    // row, so that one pause of the test process does not count.
    let count = || sent.load(Ordering::Relaxed);
    timeout(WAIT_LIMIT, async {
        let (mut before, mut same) = (count(), 0);
        while same < 2 {
            tokio::time::sleep(Duration::from_millis(200)).await;
            let now = count();
            same = if now == before { same + 1 } else { 0 };
            before = now;
        }
    })
    .await
    .expect("the write did not block");
    assert!(!sender.is_finished());

    let stopped = std::time::Instant::now();
    avr.telnet_disconnect().await;
    assert!(stopped.elapsed() < Duration::from_secs(2));
    // The line that was blocked may be written in part.
    let error = sender.await.unwrap();
    assert!(error.is_network() && !error.is_not_sent(), "{error:?}");
    holder.abort();
}

#[tokio::test]
async fn repeated_group_requests_do_not_grow_the_queue() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let mut config = telnet_config(telnet.port);
    config.query_groups = &[];
    config.query_interval = Duration::from_millis(60);
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(config)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    // The queue is slower than the requests, so these would pile up.
    for _ in 0..5 {
        avr.telnet_refresh_group(QueryGroup::Signal).await.unwrap();
    }
    wait_sent(&telnet, &["SSINFSIGECI ?"]).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let received = telnet.received();
    let written = common::lines(&received);
    let count = |query: &str| count_lines(&written, query);
    assert_eq!(count("SYSDA ?"), 1, "{written:?}");
    assert_eq!(count("SSINFSIGRES ?"), 1, "{written:?}");
}

#[tokio::test]
async fn a_signal_change_asks_for_the_colorimetry_again() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let mut config = telnet_config(telnet.port);
    config.query_groups = &[];
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(config)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    let bt2020 = || avr.snapshot().device().signal.bt2020.input;
    let asked = || telnet.count_sent("SSINFSIGECI ?");
    telnet.send(b"SSINFSIGCOS 11\rSSINFSIGECI 55\r");
    wait_until("BT.2020", || bt2020() == Some(true)).await;
    assert_eq!(asked(), 0);

    // A new resolution makes BT.2020 not known, so it is asked once.
    telnet.send(b"SSINFSIGRES I1080p50\r");
    wait_until("the colorimetry query", || asked() == 1).await;
    assert_eq!(bt2020(), None);
    // The answer repeats the last value, and must still count.
    telnet.send(b"SSINFSIGECI 55\r");
    wait_until("BT.2020 again", || bt2020() == Some(true)).await;
    tokio::time::sleep(Duration::from_millis(200)).await;
    assert_eq!(asked(), 1);
}

/// An `Avr` with telnet that asks nothing after the connect, and the given
/// wait after a signal hint.
async fn connected_with_signal_wait(telnet: &FakeTelnet, wait: Duration) -> Avr {
    let http = avr_x_receiver().await;
    let mut config = telnet_config(telnet.port);
    config.query_groups = &[];
    config.signal_wait_min = wait;
    config.signal_wait_max = wait;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(config)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    avr
}

/// Waits until each of `queries` was sent at least once.
async fn wait_sent(telnet: &FakeTelnet, queries: &[&str]) {
    wait_until("the asked queries", || {
        queries.iter().all(|query| telnet.was_sent(query))
    })
    .await;
}

#[tokio::test]
async fn a_signal_hint_asks_for_the_video_signal_and_the_channels_once() {
    let telnet = FakeTelnet::start().await;
    let _avr = connected_with_signal_wait(&telnet, Duration::from_millis(100)).await;
    // The burst of a signal change, with values that did not change.
    telnet.send(b"MSDOLBY ATMOS\rPSLFE 00\rSSINFAISSIG 25\rSYSDA Dolby Atmos\r");
    telnet.send(b"MSDOLBY ATMOS\rSSINFAISSIG 25\r");
    wait_until("the video and channel queries", || {
        telnet.count_sent("SSINFSIGRES ?") == 1
            && telnet.count_sent("SSINFSIGHDR ?") == 1
            && telnet.count_sent("OPINFINS ?") == 1
            && telnet.count_sent("OPINFASP ?") == 1
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(telnet.count_sent("SSINFSIGRES ?"), 1);
    assert_eq!(telnet.count_sent("OPINFINS ?"), 1);
}

#[tokio::test]
async fn an_unanswered_hint_read_is_not_reported() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_signal_wait(&telnet, Duration::from_millis(100)).await;
    // The answer to the power query of the connect.
    wait_until("the power query", || telnet.count_sent("ZM?") == 1).await;
    telnet.send(b"ZMON\rMSDOLBY ATMOS\r");
    wait_until("the hint read", || telnet.count_sent("OPINFASP ?") == 1).await;
    // The read gets no answers. The caller did not ask for it.
    let missed = avr.telnet_sync().await.unwrap();
    assert!(missed.is_empty(), "{missed:?}");
}

#[tokio::test]
async fn a_new_sample_rate_is_a_signal_hint() {
    let telnet = FakeTelnet::start().await;
    let _avr = connected_with_signal_wait(&telnet, Duration::from_millis(100)).await;
    telnet.send(b"SSINFAISFSV 48K\r");
    telnet.send(b"SSINFAISFSV 48K\r");
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(telnet.count_sent("SSINFSIGRES ?"), 0);
    telnet.send(b"SSINFAISFSV 441\r");
    wait_until("the video queries", || {
        telnet.count_sent("SSINFSIGRES ?") == 1
    })
    .await;
}

#[tokio::test]
async fn a_signal_read_without_values_asks_once_more() {
    let telnet = FakeTelnet::start().await;
    let _avr = connected_with_signal_wait(&telnet, Duration::from_millis(100)).await;
    telnet.send(b"MSDOLBY ATMOS\r");
    wait_until("the video queries", || {
        telnet.count_sent("SSINFSIGRES ?") == 1
    })
    .await;
    // Not ready yet.
    telnet.send(b"SSINFSIGRES I--- \rSSINFSIGRES O--- \r");
    wait_until("the second read", || {
        telnet.count_sent("SSINFSIGRES ?") == 2
    })
    .await;
    telnet.send(b"SSINFSIGRES I--- \rSSINFSIGRES O--- \r");
    tokio::time::sleep(Duration::from_millis(1500)).await;
    assert_eq!(telnet.count_sent("SSINFSIGRES ?"), 2);
    // The second read asks only the video signal.
    assert_eq!(telnet.count_sent("OPINFINS ?"), 1);
}

#[tokio::test]
async fn a_video_signal_line_cancels_only_the_video_part_of_the_hint() {
    let telnet = FakeTelnet::start().await;
    let _avr = connected_with_signal_wait(&telnet, Duration::from_millis(300)).await;
    telnet.send(b"MSSTEREO\r");
    tokio::time::sleep(Duration::from_millis(50)).await;
    // Another client asked.
    telnet.send(b"SSINFSIGRES I4K24\r");
    wait_until("the channel queries", || {
        telnet.count_sent("OPINFINS ?") == 1
    })
    .await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    assert_eq!(
        telnet.count_sent("SSINFSIGRES ?"),
        0,
        "{:?}",
        sent_lines(&telnet)
    );
}

/// An `Avr` with telnet that asks nothing after the connect and checks the
/// signal every second.
async fn connected_with_signal_check(telnet: &FakeTelnet) -> Avr {
    connected_with_signal_check_info(telnet, AVR_X_INFO).await
}

/// Like [`connected_with_signal_check`], with this device information.
async fn connected_with_signal_check_info(telnet: &FakeTelnet, info: &'static [u8]) -> Avr {
    let http = avr_x_receiver_with_info(info).await;
    let mut config = telnet_config(telnet.port);
    config.query_groups = &[];
    config.signal_check = Some(Duration::from_secs(1));
    config.signal_wait_min = Duration::from_millis(100);
    config.signal_wait_max = Duration::from_millis(100);
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(config)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    avr
}

/// Answers to the audio and channel queries of a signal check.
const AUDIO_CHECK_ANSWERS: &[u8] =
    b"SSINFAISFSV 441\rSYSDA PCM\rSYSMI Stereo\rOPINFINS 22111111111111000000\rOPINFASP 22121111011000000000000001100000\r";

#[tokio::test]
async fn a_silent_receiver_gets_a_signal_check() {
    let telnet = FakeTelnet::start().await;
    let _avr = connected_with_signal_check(&telnet).await;
    // Sent by itself: the first check leaves these queries out.
    telnet.send(b"ZMON\rSSINFSIGRES I4K50\rSSINFSIGHDR I---\r");
    // The last query of the check.
    wait_until("the first check", || telnet.count_sent("OPINFASP ?") == 1).await;
    assert_eq!(telnet.count_sent("SSINFSIGRES ?"), 0);
    telnet.send(AUDIO_CHECK_ANSWERS);
    wait_until("the second check", || {
        [
            "SSINFSIGRES ?",
            "SSINFSIGHDR ?",
            "SSINFAISFSV ?",
            "SYSDA ?",
            "SYSMI ?",
            "OPINFINS ?",
            "OPINFASP ?",
        ]
        .iter()
        .all(|query| telnet.count_sent(query) == usize::from(!query.starts_with("SSINFSIG")) + 1)
    })
    .await;
    // The same values ask nothing more.
    telnet.send(b"SSINFSIGRES I4K50\rSSINFSIGRES O4K50\rSSINFSIGHDR I---\rSSINFSIGHDR O---\r");
    telnet.send(AUDIO_CHECK_ANSWERS);
    wait_until("the third check", || {
        telnet.count_sent("SSINFSIGRES ?") == 2
    })
    .await;
    assert_eq!(telnet.count_sent("SSINFSIGPIX ?"), 0);
    // A changed value asks for the whole video signal.
    telnet.send(
        b"SSINFSIGRES I4K24\rSSINFSIGRES O4K24\rSSINFSIGHDR IDolby Vision\rSSINFSIGHDR ODolby Vision\r",
    );
    wait_until("the video queries", || {
        telnet.count_sent("SSINFSIGPIX ?") == 1
    })
    .await;
}

#[tokio::test]
async fn a_line_from_another_client_skips_its_check() {
    let telnet = FakeTelnet::start().await;
    let _avr = connected_with_signal_check(&telnet).await;
    telnet.send(b"ZMON\r");
    // The last query of the check.
    wait_until("the first check", || telnet.count_sent("OPINFASP ?") == 1).await;
    telnet.send(b"SSINFSIGRES I4K50\rSSINFSIGRES O4K50\rSSINFSIGHDR I---\rSSINFSIGHDR O---\r");
    telnet.send(AUDIO_CHECK_ANSWERS);
    // After the answers are done, the lines answer another client.
    tokio::time::sleep(Duration::from_millis(500)).await;
    telnet.send(b"SYSDA PCM\rOPINFINS 22111111111111000000\r");
    wait_until("the second check", || telnet.count_sent("SYSMI ?") == 2).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(telnet.count_sent("SYSDA ?"), 1, "{:?}", sent_lines(&telnet));
    assert_eq!(telnet.count_sent("OPINFINS ?"), 1);
}

#[tokio::test]
async fn a_check_query_without_answers_is_left_out_after_three_misses() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_signal_check(&telnet).await;
    telnet.send(b"ZMON\r");
    // All answers but SYSMI.
    let answers: &[u8] = b"SSINFSIGRES I4K50\rSSINFSIGRES O4K50\rSSINFSIGHDR I---\rSSINFSIGHDR O---\r\
        SSINFAISFSV 441\rSYSDA PCM\rOPINFINS 22111111111111000000\rOPINFASP 22121111011000000000000001100000\r";
    for check in 1..=4 {
        wait_until("a check", || telnet.count_sent("OPINFASP ?") == check).await;
        telnet.send(answers);
    }
    assert_eq!(telnet.count_sent("SYSMI ?"), 3, "{:?}", sent_lines(&telnet));
    // An answer brings it back.
    avr.telnet_ask(&[Ask::Raw("SYSMI ?")]).await.unwrap();
    wait_until("the own query", || telnet.count_sent("SYSMI ?") == 4).await;
    telnet.send(b"SYSMI Stereo\r");
    wait_until("the next check", || telnet.count_sent("OPINFASP ?") == 5).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(telnet.count_sent("SYSMI ?"), 5, "{:?}", sent_lines(&telnet));
    // Three misses again, then a line that the receiver sends by itself
    // brings it back too.
    for check in 5..=7 {
        wait_until("a check", || telnet.count_sent("OPINFASP ?") == check).await;
        telnet.send(answers);
    }
    wait_until("a check", || telnet.count_sent("OPINFASP ?") == 8).await;
    telnet.send(answers);
    assert_eq!(telnet.count_sent("SYSMI ?"), 7, "{:?}", sent_lines(&telnet));
    tokio::time::sleep(Duration::from_millis(400)).await;
    telnet.send(b"SYSMI Stereo\r");
    // The next check leaves it out, because the line came since the last one.
    wait_until("the next check", || telnet.count_sent("OPINFASP ?") == 9).await;
    telnet.send(answers);
    assert_eq!(telnet.count_sent("SYSMI ?"), 7, "{:?}", sent_lines(&telnet));
    wait_until("the check after", || telnet.count_sent("OPINFASP ?") == 10).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(telnet.count_sent("SYSMI ?"), 8, "{:?}", sent_lines(&telnet));
}

#[tokio::test]
async fn a_check_does_not_ask_video_while_a_video_read_waits() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let mut config = telnet_config(telnet.port);
    config.query_groups = &[];
    config.signal_check = Some(Duration::from_secs(1));
    config.signal_wait_min = Duration::from_millis(900);
    config.signal_wait_max = Duration::from_millis(900);
    // The hint read stays open until after the second check.
    config.answer_quiet = Duration::from_millis(600);
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(config)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    // Sent by itself: the first check leaves the video queries out.
    telnet.send(b"ZMON\rSSINFSIGRES I4K50\rSSINFSIGHDR I---\r");
    wait_until("the first check", || telnet.count_sent("OPINFASP ?") == 1).await;
    telnet.send(AUDIO_CHECK_ANSWERS);
    tokio::time::sleep(Duration::from_millis(400)).await;
    // The video read of the hint is due or waits for its answers when the
    // next check comes, 1 to 1.5 s after the first one.
    telnet.send(b"MSDOLBY ATMOS\r");
    wait_until("the second check", || telnet.count_sent("SYSDA ?") == 2).await;
    wait_until("the hint read", || telnet.count_sent("SSINFSIGPIX ?") == 1).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    // Only the hint read.
    assert_eq!(
        telnet.count_sent("SSINFSIGRES ?"),
        1,
        "{:?}",
        sent_lines(&telnet)
    );
}

#[tokio::test]
async fn a_receiver_before_the_current_specs_gets_no_signal_check() {
    let telnet = FakeTelnet::start().await;
    let _avr = connected_with_signal_check_info(&telnet, common::OLDER_SETTINGS_INFO).await;
    telnet.send(b"ZMON\r");
    // More than one check time with its random wait.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(telnet.count_sent("SYSDA ?"), 0, "{:?}", sent_lines(&telnet));
}

#[tokio::test]
async fn a_missed_check_query_is_reported_only_if_somebody_else_asked() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_signal_check(&telnet).await;
    telnet.send(b"ZMON\r");
    wait_until("the check", || telnet.count_sent("OPINFASP ?") == 1).await;
    // All answers but SYSMI.
    telnet.send(
        b"SSINFSIGRES I4K50\rSSINFSIGRES O4K50\rSSINFSIGHDR I---\rSSINFSIGHDR O---\r\
        SSINFAISFSV 441\rSYSDA PCM\rOPINFINS 22111111111111000000\rOPINFASP 22121111011000000000000001100000\r",
    );
    let missed = avr.telnet_sync().await.unwrap();
    assert!(missed.is_empty(), "{missed:?}");
    // The caller asks it: then a miss is reported.
    avr.telnet_ask(&[Ask::Raw("SYSMI ?")]).await.unwrap();
    let missed = avr.telnet_sync().await.unwrap();
    assert_eq!(missed, ["SYSMI ?"]);
}

#[tokio::test]
async fn there_is_no_signal_check_while_the_main_zone_is_off() {
    let telnet = FakeTelnet::start().await;
    let _avr = connected_with_signal_check(&telnet).await;
    telnet.send(b"ZMOFF\rSSINFSIGRES I---\r");
    // More than one check time with its random wait.
    tokio::time::sleep(Duration::from_millis(2500)).await;
    assert_eq!(telnet.count_sent("SYSDA ?"), 0, "{:?}", sent_lines(&telnet));
    telnet.send(b"ZMON\r");
    wait_until("the check", || telnet.count_sent("SYSDA ?") == 1).await;
}

#[tokio::test]
async fn the_answer_to_an_own_sound_mode_query_is_not_a_signal_hint() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_signal_wait(&telnet, Duration::from_millis(100)).await;
    avr.telnet_ask(&[Ask::Raw("MS?")]).await.unwrap();
    wait_until("the query", || telnet.count_sent("MS?") == 1).await;
    telnet.send(b"MSSTEREO\r");
    tokio::time::sleep(Duration::from_millis(400)).await;
    assert_eq!(
        telnet.count_sent("SSINFSIGRES ?"),
        0,
        "{:?}",
        sent_lines(&telnet)
    );
}

#[tokio::test]
async fn a_page_does_not_hide_the_next_telnet_event_with_the_old_value() {
    let telnet = FakeTelnet::start().await;
    let web = common::Fake::start(|seen| match seen.path.as_str() {
        VIDEO_SIGNAL_PATH => Reply::Body(
            b"<Video><Resolution><Input>1080p60</Input><Output>1080p60</Output></Resolution></Video>"
                .to_vec(),
        ),
        AUDIO_CHANNELS_PATH => Reply::Body(AUDIO_PAGE.to_vec()),
        _ => Reply::Status(404),
    })
    .await;
    let http = avr_x_receiver().await;
    let avr = Arc::new(
        fake_builder(&http, ReceiverType::AvrX)
            .web_interface_port(web.port)
            .web_interface_config(common::test_http_config())
            .telnet_config(telnet_config(telnet.port))
            .connect()
            .await
            .unwrap(),
    );
    let video = |avr: &Avr| avr.snapshot().device().signal.video.input.clone();
    avr.telnet_connect().await.unwrap();
    telnet.send(b"SSINFSIGRES I4K50\r");
    wait_until("the telnet value", || {
        video(&avr).as_deref() == Some("4K50")
    })
    .await;

    // The start reads the page, and telnet is already open, so telnet is not asked.
    let mut started = avr.start().await.unwrap();
    let report = started.basic_synced().await;
    assert!(matches!(
        report.telnet,
        denon_marantz::TelnetStart::AlreadyRunning
    ));
    assert_eq!(video(&avr).as_deref(), Some("1080p60"));

    // The old value is a real change now.
    telnet.send(b"SSINFSIGRES I4K50\r");
    wait_until("the old value again", || {
        video(&avr).as_deref() == Some("4K50")
    })
    .await;
}

#[tokio::test]
async fn a_sound_mode_of_the_list_is_selected_with_its_code() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    telnet.send(
        b"OPSMLALL MOV020Dolby Surround\rOPSMLALL MOV030Something New\r\
          OPSMLALL MOV041Dolby Atmos\rOPSMLALL END\r",
    );
    wait_until("the list", || {
        avr.snapshot().device().sound_modes.as_slice().len() == 3
    })
    .await;
    let state = avr.snapshot();
    let modes = state.device().sound_modes.as_slice();
    let main = avr.zone(Zone::Main).unwrap();
    main.select_sound_mode_entry(&modes[0]).await.unwrap();
    // Dolby Atmos has the code of the Dolby Digital group.
    main.select_sound_mode_entry(&modes[2]).await.unwrap();
    // A mode without a known code sends nothing.
    let error = main.select_sound_mode_entry(&modes[1]).await.unwrap_err();
    assert!(matches!(error, Error::UnknownSoundMode(_)), "{error:?}");
    assert!(error.is_invalid_input());
    // Only the main zone has a sound mode.
    let error = avr
        .zone(Zone::Zone2)
        .unwrap()
        .select_sound_mode_entry(&modes[0])
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::NoSoundMode(Zone::Zone2)),
        "{error:?}"
    );
    wait_until("the commands", || commands_sent(&telnet).len() == 2).await;
    assert_eq!(
        commands_sent(&telnet),
        ["MSDOLBY DIGITAL", "MSDOLBY DIGITAL"]
    );
}

#[tokio::test]
async fn a_sound_mode_group_sends_the_same_line_as_its_code() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let main = avr.zone(Zone::Main).unwrap();
    let mut expected = Vec::new();
    for &group in SoundModeGroup::ALL {
        let Some(code) = group.select_code() else {
            // A group without a code sends nothing.
            assert_eq!(group, SoundModeGroup::AllZoneStereo);
            let error = main.select_sound_mode_group(group).await.unwrap_err();
            assert!(
                matches!(&error, Error::UnknownSoundMode(name) if name == group.code()),
                "{error:?}"
            );
            assert!(error.is_invalid_input());
            continue;
        };
        main.select_sound_mode_group(group).await.unwrap();
        main.select_sound_mode(code).await.unwrap();
        let line = format!("MS{code}");
        expected.extend([line.clone(), line]);
    }
    assert_eq!(expected.len(), 2 * (SoundModeGroup::ALL.len() - 1));
    // Only the main zone has a sound mode.
    let error = avr
        .zone(Zone::Zone2)
        .unwrap()
        .select_sound_mode_group(SoundModeGroup::Movie)
        .await
        .unwrap_err();
    assert!(
        matches!(error, Error::NoSoundMode(Zone::Zone2)),
        "{error:?}"
    );
    wait_until("the commands", || {
        commands_sent(&telnet).len() >= expected.len()
    })
    .await;
    assert_eq!(commands_sent(&telnet), expected);
}

#[tokio::test]
async fn the_tactile_transducer_blocks_the_tactile_channel_but_the_setter_sends() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected_known(&telnet, |_| {}).await;
    telnet.send(b"SSTTR OFF\r");
    wait_until("transducer off", || {
        avr.snapshot().device().sound_settings.tactile_transducer == Some(false)
    })
    .await;
    assert_eq!(
        avr.setting_status(Feature::TactileChannel),
        SettingStatus::Blocked(Blocker::TactileTransducerOff)
    );
    avr.sound().set_tactile_channel(true).await.unwrap();
    wait_until("the command", || !commands_sent(&telnet).is_empty()).await;
    assert_eq!(commands_sent(&telnet), ["CVTTR ON"]);
}

#[tokio::test]
async fn the_tactile_channel_is_unsupported_when_the_device_information_lacks_it() {
    for absent in [Query::TactileChannel, Query::TactileTransducer] {
        let telnet = FakeTelnet::start().await;
        let (avr, _http) = connected_known(&telnet, |info| {
            info.absent = QuerySet::EMPTY.with(absent);
        })
        .await;
        assert_eq!(
            avr.setting_status(Feature::TactileChannel),
            SettingStatus::Unsupported,
            "{absent:?}"
        );
    }
}

#[tokio::test]
async fn auro_is_unsupported_when_the_device_information_lacks_it() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected_known(&telnet, |info| {
        info.features = Some(DeviceFeatures::default().with(DeviceFeature::Imax));
    })
    .await;
    telnet.send(b"MSSTEREO\r");
    wait_until("stereo", || {
        avr.snapshot().zone(Zone::Main).sound_mode.as_deref() == Some("STEREO")
    })
    .await;
    assert_eq!(
        avr.setting_status(Feature::Auro),
        SettingStatus::Unsupported
    );
    // No sound mode check: the setter sends.
    avr.sound()
        .set_auro_matic_preset(AuroMatic3dPreset::Medium)
        .await
        .unwrap();
    wait_until("the command", || !commands_sent(&telnet).is_empty()).await;
    assert_eq!(commands_sent(&telnet), ["PSAUROPR MED"]);
}

/// An `Avr` with telnet that uses the stored values `info`, changed by `edit`.
async fn connected_known(
    telnet: &FakeTelnet,
    edit: impl FnOnce(&mut denon_marantz::Info),
) -> (Avr, common::Fake) {
    let http = avr_x_receiver().await;
    let mut info = fake_builder(&http, ReceiverType::AvrX)
        .connect()
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    edit(&mut info);
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .known(info)
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    (avr, http)
}

#[tokio::test]
async fn setters_refuse_values_outside_the_ranges_of_the_receiver() {
    let telnet = FakeTelnet::start().await;
    let range = |min_tenths, max_tenths| {
        Some(ValueRange {
            min_tenths,
            max_tenths,
            step_tenths: Some(10),
        })
    };
    let (avr, _http) = connected_known(&telnet, |info| {
        info.ranges.auro_matic_strength = range(0, 150);
        info.ranges.lfe = range(-50, 0);
        info.ranges.zones[1].bass = range(-60, 60);
        info.ranges.zones[1].treble = Some(ValueRange {
            min_tenths: -140,
            max_tenths: 140,
            step_tenths: Some(20),
        });
    })
    .await;
    let sound = avr.sound();
    let zone2 = avr.zone(Zone::Zone2).unwrap();
    let errors = [
        (
            sound.set_auro_matic_strength(16).await.unwrap_err(),
            Argument::AuroMaticStrength,
        ),
        (
            sound.set_lfe_level(6).await.unwrap_err(),
            Argument::LfeLevel,
        ),
        (
            zone2
                .set_bass(ToneLevel::from_db(7).unwrap())
                .await
                .unwrap_err(),
            Argument::Bass,
        ),
        // Between two steps.
        (
            zone2
                .set_treble(ToneLevel::from_db(13).unwrap())
                .await
                .unwrap_err(),
            Argument::Treble,
        ),
    ];
    for (error, what) in errors {
        assert_out_of_range(&error, what);
    }
    sound.set_auro_matic_strength(15).await.unwrap();
    sound.set_lfe_level(5).await.unwrap();
    zone2
        .set_bass(ToneLevel::from_db(-6).unwrap())
        .await
        .unwrap();
    zone2
        .set_treble(ToneLevel::from_db(14).unwrap())
        .await
        .unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 4).await;
    assert_eq!(
        commands_sent(&telnet),
        ["PSAUROST 15", "PSLFE 05", "Z2PSBAS 44", "Z2PSTRE 64"]
    );
}

#[tokio::test]
async fn queries_of_features_that_the_receiver_does_not_list_are_not_sent() {
    let telnet = FakeTelnet::start().await;
    let (_avr, _http) = connected_known(&telnet, |info| {
        info.features = Some(DeviceFeatures::default().with(DeviceFeature::Imax));
    })
    .await;
    let last = last_current_query(DeviceFeatures::default().with(DeviceFeature::Imax));
    wait_until("the queries", || telnet.was_sent(last)).await;
    let written = sent_lines(&telnet);
    for asked in ["MV?", "PSIMAX ?", "CV?", "SSQS ?"] {
        assert!(telnet.was_sent(asked), "{asked:?} in {written:?}");
    }
    for skipped in ["PSIMAXSWM ?", "PSAUROST ?", "PV?", "Z3?", "SSVCTZ3S ?"] {
        assert!(!telnet.was_sent(skipped), "{skipped:?} in {written:?}");
    }
}

#[tokio::test]
async fn balance_lfe_input_tactile_bluetooth_and_dab_setters_send_their_text() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    let sound = avr.sound();
    sound.set_balance(-2).await.unwrap();
    sound.set_balance(0).await.unwrap();
    sound.balance_right().await.unwrap();
    sound.request_balance().await.unwrap();
    sound.request_lfe_external_input().await.unwrap();
    sound.set_lfe_external_input(5).await.unwrap();
    sound
        .set_tactile_channel_level(ChannelLevel::from_half_db(-24).unwrap())
        .await
        .unwrap();
    sound.set_tactile_channel(false).await.unwrap();
    avr.device().set_bluetooth_level(85).await.unwrap();
    let tuner = avr.tuner();
    tuner.preset_off().await.unwrap();
    tuner.set_dab_drc(DabDrc::Off).await.unwrap();
    tuner
        .set_dab_station_order(DabStationOrder::Alphanumeric)
        .await
        .unwrap();
    for (error, what) in [
        (sound.set_balance(13).await.unwrap_err(), Argument::Balance),
        (
            sound.set_lfe_external_input(4).await.unwrap_err(),
            Argument::LfeExternalInput,
        ),
        (
            avr.device().set_bluetooth_level(91).await.unwrap_err(),
            Argument::BluetoothLevel,
        ),
    ] {
        assert_out_of_range(&error, what);
    }
    wait_until("the commands", || commands_sent(&telnet).len() >= 10).await;
    // The state queries do not ask for these.
    assert!(telnet.was_sent("BL?"));
    assert!(telnet.was_sent("PSLFL ?"));
    assert_eq!(
        commands_sent(&telnet),
        [
            "BLL02",
            "BL0",
            "BLRIGHT",
            "PSLFL 05",
            "CVTTR 38",
            "CVTTR OFF",
            "BTLEV 85",
            "TPANOFF",
            "DADRC OFF",
            "DAODR ALP"
        ]
    );
}

#[tokio::test]
async fn a_dab_tuner_is_asked_for_its_status_with_the_tuner() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected_known(&telnet, |info| {
        info.tuner = TunerInfo::Present(TunerBands::default().with(TunerBand::Dab));
    })
    .await;
    telnet.send(b"SITUNER\r");
    wait_until("the DAB queries", || telnet.was_sent("DAODR ?")).await;
    // Checks the whole line: `SYSDA ?` ends with the same text.
    assert!(telnet.was_sent("DA ?"));
    wait_until("the source", || {
        avr.snapshot().zone(Zone::Main).source == Some(src("TUNER"))
    })
    .await;
    avr.telnet_refresh_now_playing().await.unwrap();
    wait_until("the DAB queries again", || {
        telnet.count_sent("DAODR ?") == 2
    })
    .await;
}

#[tokio::test]
async fn a_group_refresh_skips_the_queries_of_features_that_are_not_listed() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected_known(&telnet, |info| {
        info.features = Some(DeviceFeatures::default().with(DeviceFeature::Imax));
    })
    .await;
    let last = last_current_query(DeviceFeatures::default().with(DeviceFeature::Imax));
    wait_until("the start queries", || telnet.was_sent(last)).await;
    avr.telnet_refresh_group(QueryGroup::Sound).await.unwrap();
    wait_until("the group", || telnet.count_sent("PSIMAX ?") == 2).await;
    assert!(!telnet.was_sent("PSIMAXSWM ?"));
}

#[tokio::test]
async fn zone_levels_refuse_values_outside_the_ranges_of_the_receiver() {
    let telnet = FakeTelnet::start().await;
    let range = Some(ValueRange {
        min_tenths: -60,
        max_tenths: 60,
        step_tenths: Some(10),
    });
    let (avr, _http) = connected_known(&telnet, |info| {
        info.ranges.zones[1].left_level = range;
        info.ranges.zones[1].right_level = range;
    })
    .await;
    let zone2 = avr.zone(Zone::Zone2).unwrap();
    for (error, what) in [
        (
            zone2.set_left_level(7).await.unwrap_err(),
            Argument::LeftLevel,
        ),
        (
            zone2.set_right_level(-7).await.unwrap_err(),
            Argument::RightLevel,
        ),
    ] {
        assert_out_of_range(&error, what);
    }
    zone2.set_left_level(6).await.unwrap();
    zone2.set_right_level(-6).await.unwrap();
    wait_until("the commands", || commands_sent(&telnet).len() >= 2).await;
    assert_eq!(commands_sent(&telnet), ["Z2CVFL 56", "Z2CVFR 44"]);
}

#[tokio::test]
async fn telnet_task_and_http_requests_log_in_the_avr_span() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz=trace");
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    wait_until("the telnet log", || {
        logs.text().contains("telnet connected")
    })
    .await;
    let telnet_span = logs.span_of("telnet connected", 0, "avr");
    assert!(telnet_span.contains("host=127.0.0.1"), "{telnet_span}");
    // The HTTP requests of `update` log in the same span as the telnet task.
    let before = logs.line_count();
    avr.update().await.unwrap();
    assert_eq!(logs.span_of("request", before, "avr"), telnet_span);
    let before = logs.line_count();
    telnet.close();
    wait_until("the lost log", || {
        logs.text().contains("telnet connection lost")
    })
    .await;
    assert_eq!(
        logs.span_of("telnet connection lost", before, "avr"),
        telnet_span
    );
    logs.assert_all_in(0, &[&telnet_span]);
}

#[cfg(not(feature = "sensitive-logs"))]
#[tokio::test]
async fn telnet_logs_hide_titles() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz=trace");
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .telnet_config(telnet_config(telnet.port))
        .connect()
        .await
        .unwrap();
    avr.telnet_connect().await.unwrap();
    telnet.send(b"SINET\rNSE1Private song title\r");
    wait_until("the title", || {
        avr.snapshot().device().now_playing.title.as_deref() == Some("Private song title")
    })
    .await;
    avr.telnet_disconnect().await;
    let text = logs.text();
    assert!(text.contains("telnet event"), "{text}");
    assert!(
        !text.contains("Private song title"),
        "title in logs:\n{text}"
    );
}

/// Answers each query that the client sends after `from`, except `silent`,
/// until it is aborted. Power and sound mode queries get fixed answers, list
/// queries get their end line, and other queries a line with their answer
/// prefix.
fn answer_queries(
    telnet: &FakeTelnet,
    from: usize,
    silent: &'static [&'static str],
) -> tokio::task::JoinHandle<()> {
    use denon_marantz_proto::telnet::{answer_prefix, is_list_query};
    let telnet = telnet.clone();
    tokio::spawn(async move {
        let mut done = from;
        loop {
            let lines = sent_lines(&telnet);
            for query in &lines[done.min(lines.len())..] {
                if silent.contains(&query.as_str()) {
                    continue;
                }
                let answer = match query.as_str() {
                    "ZM?" => "ZMON".to_owned(),
                    "PW?" => "PWON".to_owned(),
                    "Z2?" => "Z2ON".to_owned(),
                    "Z3?" => "Z3OFF".to_owned(),
                    "MS?" => "MSSTEREO".to_owned(),
                    text if is_list_query(text) => format!("{} END", answer_prefix(text)),
                    text => format!("{}X", answer_prefix(text)),
                };
                telnet.send(format!("{answer}\r").as_bytes());
            }
            done = lines.len();
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    })
}

/// Sends the power of the main zone and zone 2 (on) and zone 3 (off) and the
/// sound mode, and waits until the state has all but zone 3.
async fn main_zone_on_in_stereo(telnet: &FakeTelnet, avr: &Avr) {
    telnet.send(b"ZMON\rZ2ON\rZ3OFF\rMSSTEREO\r");
    wait_until("the power and the sound mode", || {
        let state = avr.snapshot();
        state.zone(Zone::Main).power == Some(Power::On)
            && state.zone(Zone::Zone2).power == Some(Power::On)
            && state.zone(Zone::Main).sound_mode.as_deref() == Some("STEREO")
    })
    .await;
}

/// The answer quiet time of the probe tests.
const PROBE_QUIET: Duration = Duration::from_millis(300);

/// Connects `builder` to `telnet` for a probe test, see [`without_queries`].
async fn probe_avr(telnet: &FakeTelnet, builder: AvrBuilder) -> Avr {
    let mut config = telnet_config(telnet.port);
    config.answer_quiet = PROBE_QUIET;
    without_queries(telnet, builder, config).await
}

/// A receiver for a probe test with the main zone and zone 2 on in stereo.
async fn stereo_probe_avr(telnet: &FakeTelnet) -> Avr {
    let avr = connected_with_quiet(telnet, PROBE_QUIET).await;
    main_zone_on_in_stereo(telnet, &avr).await;
    avr
}

/// Checks that `power` comes after the first write of each value that
/// [`Info::offers`] gives. The connection can send its own signal queries
/// after it.
fn assert_power_last(lines: &[String], avr: &Avr, power: &str) {
    let info = avr.info();
    let power = lines.iter().position(|line| line == power).unwrap();
    for query in Query::ALL.iter().filter(|&&query| info.offers(query)) {
        let text = query.text(info.brand).unwrap();
        let first = lines.iter().position(|line| line == text);
        assert!(first.is_some_and(|first| first < power), "{text}");
    }
}

/// Waits until the state has this power of the main zone.
async fn wait_for_main_power(avr: &Avr, power: Power) {
    wait_until("the power", || {
        avr.snapshot().zone(Zone::Main).power == Some(power)
    })
    .await;
}

/// Runs a probe while `telnet` answers each query but the `silent` ones.
/// Gives the probe and the number of lines sent before it.
async fn run_probe(
    telnet: &FakeTelnet,
    avr: &Avr,
    silent: &'static [&'static str],
) -> (Probe, usize) {
    let before = sent_lines(telnet).len();
    let answers = answer_queries(telnet, before, silent);
    let probe = avr.telnet_probe(Duration::from_secs(30)).await.unwrap();
    answers.abort();
    (probe, before)
}

#[tokio::test]
async fn probe_needs_the_main_zone_on() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let before = sent_lines(&telnet).len();
    // The power is not known.
    let error = avr.telnet_probe(Duration::from_secs(5)).await.unwrap_err();
    assert!(matches!(error, Error::MainZoneOff), "{error}");
    assert!(error.is_blocked());
    // The main zone is off.
    telnet.send(b"ZMOFF\r");
    wait_for_main_power(&avr, Power::Off).await;
    let error = avr.telnet_probe(Duration::from_secs(5)).await.unwrap_err();
    assert!(matches!(error, Error::MainZoneOff), "{error}");
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(sent_lines(&telnet).len(), before);
}

#[tokio::test]
async fn probe_needs_an_open_connection() {
    let http = avr_x_receiver().await;
    let avr = fake_builder(&http, ReceiverType::AvrX)
        .connect()
        .await
        .unwrap();
    let error = avr.telnet_probe(Duration::from_secs(5)).await.unwrap_err();
    assert!(matches!(error, Error::NotConnected), "{error}");
}

#[tokio::test]
async fn probe_sorts_the_silent_queries_by_their_conditions() {
    static SILENT: [&str; 7] = [
        "PSDELAY ?",
        "Z2PSBAS ?",
        "SSINFSIGRES ?",
        // Not in the video reads of a signal hint, so it is not written again
        // after the power query.
        "SSINFSIGECI ?",
        "PSRSZ ?",
        "CV?",
        // Other waits do not get a miss of it. The probe does.
        "DC?",
    ];
    let telnet = FakeTelnet::start().await;
    let avr = stereo_probe_avr(&telnet).await;
    let (probe, before) = run_probe(&telnet, &avr, &SILENT).await;
    assert_eq!(probe.firmware, avr.firmware());
    assert!(probe.complete);
    let asked: Vec<Query> = Query::ALL
        .iter()
        .copied()
        .filter(|&query| avr.info().offers(query))
        .collect();
    for query in [
        Query::AudioDelay,
        Query::Zone2Bass,
        Query::VideoResolution,
        Query::ExtendedColorimetry,
        Query::RoomSize,
        Query::ChannelVolume,
        Query::DigitalCodec,
        Query::Mute,
    ] {
        assert!(asked.contains(&query), "{query:?}");
    }
    assert_eq!(
        probe.absent,
        [
            Query::AudioDelay,
            Query::Zone2Bass,
            Query::ExtendedColorimetry,
        ]
        .into_iter()
        .collect()
    );
    assert_eq!(
        probe.unknown,
        [
            Query::VideoResolution,
            Query::RoomSize,
            Query::ChannelVolume,
            Query::DigitalCodec,
        ]
        .into_iter()
        .collect()
    );
    // Each asked value is in exactly one set.
    for &query in &asked {
        let sets = [probe.answered, probe.absent, probe.unknown];
        assert_eq!(
            sets.iter().filter(|set| set.contains(query)).count(),
            1,
            "{query:?}"
        );
    }
    assert_eq!(
        probe.answered.len() + probe.absent.len() + probe.unknown.len(),
        asked.len()
    );
    assert_power_last(&sent_lines(&telnet)[before..], &avr, "ZM?");
}

#[tokio::test]
async fn probe_without_an_answer_to_the_power_query_finds_nothing_absent() {
    static SILENT: [&str; 2] = ["PSDELAY ?", "ZM?"];
    let telnet = FakeTelnet::start().await;
    let avr = stereo_probe_avr(&telnet).await;
    let (probe, _) = run_probe(&telnet, &avr, &SILENT).await;
    assert!(!probe.complete);
    assert!(probe.absent.is_empty());
    assert_eq!(probe.unknown, QuerySet::EMPTY.with(Query::AudioDelay));
}

#[tokio::test]
async fn absent_values_are_not_offered_and_not_asked_but_probed() {
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let absent: QuerySet = QuerySet::EMPTY.with(Query::AudioDelay);
    let avr = probe_avr(
        &telnet,
        fake_builder(&http, ReceiverType::AvrX).absent(absent),
    )
    .await;
    assert_eq!(avr.info().absent, absent);
    assert!(!avr.info().offers(Query::AudioDelay));
    assert!(!avr.info().offers_line("PSDELAY 100"));
    let delay = Command::SetSoundSetting(SoundSettingValue::AudioDelay(100));
    assert!(!avr.info().offers_command(Zone::Main, &delay));
    assert_eq!(
        avr.info().http_reads(Query::AudioDelay),
        denon_marantz::HttpReads::EMPTY
    );
    // A group does not ask it.
    let before = sent_lines(&telnet).len();
    avr.telnet_ask(&[QueryGroup::Sound.into()]).await.unwrap();
    wait_until("the sound queries", || {
        sent_lines(&telnet).len() > before + 5
    })
    .await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(telnet.count_sent("PSDELAY ?"), 0);
    // The probe asks it again.
    main_zone_on_in_stereo(&telnet, &avr).await;
    let (probe, _) = run_probe(&telnet, &avr, &[]).await;
    assert!(probe.answered.contains(Query::AudioDelay));
    assert!(probe.absent.is_empty());
}

#[tokio::test]
async fn probe_gives_the_highest_reported_quick_select() {
    let telnet = FakeTelnet::start().await;
    let avr = stereo_probe_avr(&telnet).await;
    let slot_6 = Command::SetZoneSetting(denon_marantz_proto::ZoneSettingValue::QuickSelect(6));
    assert!(!avr.info().offers_command(Zone::Main, &slot_6));
    let mut changes = avr.changes();
    telnet.send(b"SSQS6QSN Night\r");
    // The info has the reported quick select when the change comes.
    loop {
        let change = timeout(WAIT_LIMIT, changes.recv()).await.unwrap().unwrap();
        if change.setting == Setting::QuickSelectNames {
            break;
        }
    }
    assert_eq!(avr.info().reported_quick_selects, 6);
    assert!(avr.info().offers_command(Zone::Main, &slot_6));
    assert!(avr.has_quick_select(6));
    let (probe, _) = run_probe(&telnet, &avr, &[]).await;
    assert!(probe.answered.contains(Query::QuickSelectNames));
    assert_eq!(probe.quick_selects, Some(6));
    // Without an answer to the names, the value is not known.
    let (probe, _) = run_probe(&telnet, &avr, &["SSQS ?"]).await;
    assert!(!probe.answered.contains(Query::QuickSelectNames));
    assert_eq!(probe.quick_selects, None);
}

#[tokio::test]
async fn probe_with_a_zero_limit_is_not_complete() {
    let telnet = FakeTelnet::start().await;
    let avr = stereo_probe_avr(&telnet).await;
    let probe = avr.telnet_probe(Duration::ZERO).await.unwrap();
    assert!(!probe.complete);
    assert!(probe.absent.is_empty());
    assert!(probe.answered.is_empty());
    assert!(probe.unknown.contains(Query::AudioDelay));
}

#[tokio::test]
async fn probe_of_a_single_zone_receiver_ends_with_the_device_power_query() {
    static SINGLE_ZONE: &[u8] =
        b"<Device_Info><CommApiVers>0301</CommApiVers><ModelName>AVR-S760H</ModelName>\
        <DeviceZones>1</DeviceZones></Device_Info>";
    static SILENT: [&str; 1] = ["PSDELAY ?"];
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver_with_info(SINGLE_ZONE).await;
    let avr = probe_avr(&telnet, fake_builder(&http, ReceiverType::AvrX)).await;
    telnet.send(b"PWON\rMSSTEREO\r");
    wait_for_main_power(&avr, Power::On).await;
    let (probe, before) = run_probe(&telnet, &avr, &SILENT).await;
    assert!(probe.complete);
    assert_eq!(probe.absent, QuerySet::EMPTY.with(Query::AudioDelay));
    assert!(!probe.answered.contains(Query::Zone2Power));
    let lines = &sent_lines(&telnet)[before..];
    assert_power_last(lines, &avr, "PW?");
    assert!(!lines.iter().any(|line| line == "ZM?"));
}

#[tokio::test]
async fn probe_of_a_marantz_receiver_uses_its_texts() {
    static SILENT: [&str; 1] = ["PSMDAX ?"];
    let telnet = FakeTelnet::start().await;
    let http = avr_x_receiver().await;
    let mut info = fake_builder(&http, ReceiverType::AvrX)
        .connect()
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    info.brand = Brand::Marantz;
    let avr = probe_avr(&telnet, local_builder().known(info)).await;
    main_zone_on_in_stereo(&telnet, &avr).await;
    let (probe, before) = run_probe(&telnet, &avr, &SILENT).await;
    assert!(probe.complete);
    assert_eq!(probe.absent, QuerySet::EMPTY.with(Query::Mdax));
    assert!(probe.answered.contains(Query::QuickSelect));
    let lines = &sent_lines(&telnet)[before..];
    assert!(lines.iter().any(|line| line == "MSSMART ?"));
    assert!(!lines.iter().any(|line| line == "MSQUICK ?"));
}

#[tokio::test]
async fn is_telnet_connected_follows_the_connection() {
    let telnet = FakeTelnet::start().await;
    let (avr, _http) = connected(telnet_config(telnet.port)).await;
    assert!(avr.is_telnet_connected());
    avr.telnet_disconnect().await;
    assert!(!avr.is_telnet_connected());
}

/// [`TelnetConfig::answer_quiet`] for the tests that use
/// [`optional_signal_round`]. The answer to `ZM?` must come in this time, else
/// the other queries count as not answered without the proof.
const ROUND_QUIET: Duration = Duration::from_secs(1);

/// Asks the values of [`Query::is_optional_signal`] and two values that can
/// never be marked absent, then `ZM?`, and answers only `ZM?`: the receiver
/// handled the other queries without an answer.
async fn optional_signal_round(avr: &Avr, telnet: &FakeTelnet) {
    let before = telnet.count_sent("ZM?");
    avr.telnet_ask(&[
        Query::HdrFormat.into(),
        Query::MaxFrl.into(),
        Query::ExtendedColorimetry.into(),
        Query::PixelDepth.into(),
        Query::DigitalCodec.into(),
        Ask::Raw("ZM?"),
    ])
    .await
    .unwrap();
    wait_until("the round", || telnet.count_sent("ZM?") > before).await;
    telnet.send(b"ZMON\r");
    avr.telnet_sync().await.unwrap();
}

/// The values of [`Query::is_optional_signal`].
const fn optional_signal() -> QuerySet {
    QuerySet::EMPTY
        .with(Query::HdrFormat)
        .with(Query::MaxFrl)
        .with(Query::ExtendedColorimetry)
}

#[tokio::test]
async fn optional_signal_values_are_absent_after_misses_in_a_row() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, ROUND_QUIET).await;
    avr.telnet_sync().await.unwrap();
    let watch = avr.watch_absent();
    for _ in 1..SignalMisses::LIMIT {
        optional_signal_round(&avr, &telnet).await;
    }
    assert!(avr.info().absent.is_empty());
    optional_signal_round(&avr, &telnet).await;
    assert_eq!(avr.info().absent, optional_signal());
    assert_eq!(*watch.borrow(), optional_signal());
    assert!(!avr.info().offers(Query::HdrFormat));
    // A value that is absent is not asked with its group.
    let hdr = telnet.count_sent("SSINFSIGHDR ?");
    avr.telnet_refresh_group(QueryGroup::Signal).await.unwrap();
    avr.telnet_sync().await.unwrap();
    assert_eq!(telnet.count_sent("SSINFSIGHDR ?"), hdr);
    assert!(telnet.count_sent("SSINFSIGPIX ?") > SignalMisses::LIMIT.into());
    // A line of the value shows that the receiver has it.
    telnet.send(b"SSINFSIGHDR I---\r");
    wait_until("the HDR line", || {
        !avr.info().absent.contains(Query::HdrFormat)
    })
    .await;
    assert_eq!(
        *watch.borrow(),
        QuerySet::EMPTY
            .with(Query::MaxFrl)
            .with(Query::ExtendedColorimetry)
    );
}

#[tokio::test]
async fn a_value_that_set_absent_removes_comes_back_with_the_next_miss() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, ROUND_QUIET).await;
    avr.telnet_sync().await.unwrap();
    for _ in 0..SignalMisses::LIMIT {
        optional_signal_round(&avr, &telnet).await;
    }
    assert_eq!(avr.info().absent, optional_signal());
    avr.set_absent(QuerySet::EMPTY);
    optional_signal_round(&avr, &telnet).await;
    assert_eq!(avr.info().absent, optional_signal());
}

#[tokio::test]
async fn a_line_starts_the_count_of_misses_again() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, ROUND_QUIET).await;
    avr.telnet_sync().await.unwrap();
    for _ in 1..SignalMisses::LIMIT {
        optional_signal_round(&avr, &telnet).await;
    }
    // The answer to `ZM?` comes after the line, so the line is read before
    // the next round.
    let power = telnet.count_sent("ZM?");
    avr.telnet_ask(&[Ask::Raw("ZM?")]).await.unwrap();
    wait_until("the power query", || telnet.count_sent("ZM?") > power).await;
    telnet.send(b"SSINFSIGHDR I---\rSSINFSIGHDR O---\rZMON\r");
    avr.telnet_sync().await.unwrap();
    optional_signal_round(&avr, &telnet).await;
    let without_hdr = QuerySet::EMPTY
        .with(Query::MaxFrl)
        .with(Query::ExtendedColorimetry);
    wait_until("the other values", || avr.info().absent == without_hdr).await;
    for _ in 1..SignalMisses::LIMIT {
        optional_signal_round(&avr, &telnet).await;
    }
    assert_eq!(avr.info().absent, optional_signal());
}

#[tokio::test]
async fn misses_count_over_a_reconnect() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, ROUND_QUIET).await;
    avr.telnet_sync().await.unwrap();
    for _ in 1..SignalMisses::LIMIT {
        optional_signal_round(&avr, &telnet).await;
    }
    telnet.close();
    wait_until("the second connection", || telnet.connections() == 2).await;
    wait_until("the connection", || avr.is_telnet_connected()).await;
    avr.telnet_sync().await.unwrap();
    optional_signal_round(&avr, &telnet).await;
    assert_eq!(avr.info().absent, optional_signal());
}

#[tokio::test]
async fn misses_without_a_later_answer_do_not_count() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_with_quiet(&telnet, ROUND_QUIET).await;
    avr.telnet_sync().await.unwrap();
    // The main zone is on, so only the missing proof stops the count.
    telnet.send(b"ZMON\r");
    wait_for_main_power(&avr, Power::On).await;
    for round in 1..=SignalMisses::LIMIT + 1 {
        avr.telnet_ask(&[Query::HdrFormat.into()]).await.unwrap();
        wait_until("the query", || {
            telnet.count_sent("SSINFSIGHDR ?") == usize::from(round)
        })
        .await;
        avr.telnet_sync().await.unwrap();
    }
    assert!(avr.info().absent.is_empty());
}

#[tokio::test]
async fn set_absent_is_seen_by_watch_absent() {
    let telnet = FakeTelnet::start().await;
    let avr = connected_without_queries(&telnet).await;
    let mut watch = avr.watch_absent();
    let absent = QuerySet::EMPTY.with(Query::Subwoofer);
    avr.set_absent(absent);
    assert!(watch.has_changed().unwrap());
    assert_eq!(*watch.borrow_and_update(), absent);
    avr.set_absent(absent);
    assert!(!watch.has_changed().unwrap());
}
