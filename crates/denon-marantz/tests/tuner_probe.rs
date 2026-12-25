//! The tuner probe against a fake telnet port.

#![cfg(feature = "telnet")]

mod common;
#[path = "../../denon-marantz-heos/tests/common/local.rs"]
mod local;

use std::time::Duration;

use common::{CLOSED_PORT, FakeTelnet, LOOPBACK_V6, WAIT_LIMIT, wait_until};
use denon_marantz::{TunerBands, TunerInfo, probe_tuner_on};
use denon_marantz_proto::TunerBand;

const WAIT: Duration = Duration::from_millis(300);

/// Probes a fake that sends `lines` as soon as the probe connects.
async fn probe_with(lines: &[u8]) -> (TunerInfo, String) {
    let fake = FakeTelnet::start().await;
    fake.send(lines);
    let found = probe_tuner_on("127.0.0.1", fake.port, WAIT).await;
    (found, fake.received())
}

#[tokio::test]
async fn the_tuner_source_gives_present_with_the_band() {
    let (found, sent) = probe_with(b"PWON\rSITUNER\r").await;
    // The fake does not answer the tuner queries.
    assert_eq!(found, TunerInfo::Present(TunerBands::default()));
    assert_eq!(sent, "PW?\rSI?\rTMAN?\rTFAN?\r");
    let (found, _) = probe_with(b"PWON\rSITUNER\rTMANAUTO\rTMANFM\r").await;
    assert_eq!(
        found,
        TunerInfo::Present(TunerBands::default().with(TunerBand::Fm))
    );
    let (found, _) = probe_with(b"SITUNER\rTFAN010570\rPWON\r").await;
    assert_eq!(
        found,
        TunerInfo::Present(TunerBands::default().with(TunerBand::Fm))
    );
}

#[tokio::test]
async fn the_hd_radio_source_asks_the_hd_radio_tuner() {
    let (found, sent) = probe_with(b"PWON\rSIHDRADIO\r").await;
    assert_eq!(found, TunerInfo::Present(TunerBands::default()));
    assert_eq!(sent, "PW?\rSI?\rTMHD?\rTFHD?\r");
    let (found, _) = probe_with(b"PWON\rSIHDRADIO\rTFHD008750MC1\r").await;
    assert_eq!(
        found,
        TunerInfo::Present(TunerBands::default().with(TunerBand::Fm))
    );
}

#[tokio::test]
async fn another_source_standby_and_no_answer_are_unknown() {
    // Tuner queries are answered only on the tuner source, so none is sent.
    // The probe can end before the fake reads the queries, so only the
    // tuner queries are checked.
    for lines in [&b"PWON\rSICD\r"[..], b"PWSTANDBY\rSITUNER\r"] {
        let (found, sent) = probe_with(lines).await;
        assert_eq!(found, TunerInfo::Unknown);
        assert!(!sent.contains("TM"), "{sent:?}");
    }
    // The power answer alone does not decide.
    let (found, _) = probe_with(b"PWON\r").await;
    assert_eq!(found, TunerInfo::Unknown);
    let (found, _) = probe_with(b"").await;
    assert_eq!(found, TunerInfo::Unknown);
    let found = probe_tuner_on("127.0.0.1", CLOSED_PORT, WAIT).await;
    assert_eq!(found, TunerInfo::Unknown);
}

#[tokio::test]
async fn a_closed_connection_is_unknown_until_the_source_answers() {
    let fake = FakeTelnet::start().await;
    fake.send(b"PWON\r");
    fake.close();
    let found = probe_tuner_on("127.0.0.1", fake.port, WAIT).await;
    assert_eq!(found, TunerInfo::Unknown);
    // The tuner source proves the tuner.
    let fake = FakeTelnet::start().await;
    fake.send(b"PWON\rSITUNER\r");
    fake.close();
    let found = probe_tuner_on("127.0.0.1", fake.port, WAIT).await;
    assert_eq!(found, TunerInfo::Present(TunerBands::default()));
}

#[tokio::test]
async fn the_probe_closes_the_connection_gracefully() {
    let fake = FakeTelnet::start().await;
    fake.send(b"PWON\rSICD\r");
    assert_eq!(
        probe_tuner_on("127.0.0.1", fake.port, WAIT).await,
        TunerInfo::Unknown
    );
    fake.assert_closes(1).await;
}

#[tokio::test]
async fn an_ipv6_host_works_with_and_without_brackets() {
    for host in ["[::1]", "::1"] {
        let fake = FakeTelnet::start_on(LOOPBACK_V6).await;
        fake.send(b"PWON\rSITUNER\rTMANFM\r");
        let found = probe_tuner_on(host, fake.port, WAIT).await;
        assert_eq!(
            found,
            TunerInfo::Present(TunerBands::default().with(TunerBand::Fm)),
            "{host}"
        );
    }
}

#[tokio::test]
async fn a_tuning_mode_before_the_band_does_not_end_the_wait() {
    let fake = FakeTelnet::start().await;
    fake.send(b"PWON\rSITUNER\r");
    // Above `WAIT_LIMIT`, so that only the band answer ends the probe.
    let probe = tokio::spawn(probe_tuner_on("127.0.0.1", fake.port, WAIT_LIMIT * 2));
    wait_until("the tuner queries", || fake.was_sent("TFAN?")).await;
    fake.send(b"TMANAUTO\r");
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!probe.is_finished());
    fake.send(b"TMANFM\r");
    let info = tokio::time::timeout(WAIT_LIMIT, probe)
        .await
        .expect("the band did not end the probe")
        .unwrap();
    assert_eq!(
        info,
        TunerInfo::Present(TunerBands::default().with(TunerBand::Fm))
    );
}

#[tokio::test]
async fn a_tuner_answer_after_the_queries_shows_the_band() {
    let fake = FakeTelnet::start().await;
    fake.send(b"PWON\rSITUNER\r");
    // Above `WAIT_LIMIT`, so that only the band answer ends the probe.
    let probe = tokio::spawn(probe_tuner_on("127.0.0.1", fake.port, WAIT_LIMIT * 2));
    wait_until("the tuner queries", || fake.was_sent("TFAN?")).await;
    fake.send(b"TMANAM\r");
    let info = tokio::time::timeout(WAIT_LIMIT, probe)
        .await
        .expect("the band did not end the probe")
        .unwrap();
    assert_eq!(
        info,
        TunerInfo::Present(TunerBands::default().with(TunerBand::Am))
    );
}

#[tokio::test]
async fn the_longest_timeout_is_accepted() {
    let fake = FakeTelnet::start().await;
    fake.send(b"PWON\rSICD\r");
    let probe = probe_tuner_on("127.0.0.1", fake.port, Duration::MAX);
    let found = tokio::time::timeout(WAIT_LIMIT, probe)
        .await
        .expect("the source answer did not end the probe");
    assert_eq!(found, TunerInfo::Unknown);
}
