//! `Avr` against fake receivers.

#![cfg(feature = "http")]
#![allow(clippy::unwrap_used, reason = "test code")]

mod common;
#[path = "../../denon-marantz-heos/tests/common/local.rs"]
mod local;

use common::{
    AUDIO_INFO_ONLY_INFO, AVR_X_INFO, AVR_X_OUTPUT_SETTINGS_INFO, CHANNEL_LEVELS_PAGE,
    DISTANCES_PAGE, Fake, LogBuffer, OLD_STATUS, OLD_ZONE_PAGE, Reply, UPDATE_ANSWER,
    appcommand0300_answer, appcommand0300_item, appcommand0300_requests, avr_x_receiver,
    avr_x_receiver_with_info, avr_x_receiver_without_appcommand, fake_builder,
    friendly_name_answer, is_friendly_name_request, is_refused, local_builder,
    output_settings_item, receiver_with_audyssey, receiver_with_blank_ids,
    receiver_with_info_and_signal_answers, receiver_with_info_that_refuses_tone_control,
    receiver_with_signal_answers, src, test_http_config, web_interface_with_pages,
};
use denon_marantz::{
    Avr, Error, Info, ListedQueries, PageStatus, Query, QuerySet, TypeProof, UpdateMethod, WebPages,
};
use denon_marantz_proto::{
    AutoStandby, Availability, BASS_PATH, Brand, CHANNEL_LEVELS_PATH, CROSSOVERS_PATH,
    DISTANCES_PATH, DimmerMode, EcoMode, HdmiOutput, NetworkControl, Power, ReceiverType,
    SettingsGroup, Source, ToneLevel, Volume, Zone, setting_names,
};

const OLD_ZONE2_STATUS: &[u8] = include_bytes!(
    "../../denon-marantz-proto/tests/data/xml/AVR-3313-formZone2_Zone2XmlStatus.xml"
);

/// Made up: no capture has readable XML without the AVR-X marks.
const OLD_INFO: &[u8] =
    b"<Device_Info><CommApiVers>0100</CommApiVers><ModelName>AVR-FAKE</ModelName>\
    <DeviceZones>2</DeviceZones></Device_Info>";

/// An older receiver that has status pages and an error page for the rest.
async fn old_receiver() -> Fake {
    Fake::start(|seen| {
        let path = seen.path.split('?').next().unwrap_or_default();
        match path {
            "/goform/Deviceinfo.xml" => Reply::Body(OLD_INFO.to_vec()),
            "/goform/formMainZone_MainZoneXmlStatus.xml" => Reply::Body(OLD_STATUS.to_vec()),
            "/goform/formMainZone_MainZoneXml.xml" => Reply::Body(OLD_ZONE_PAGE.to_vec()),
            "/goform/formZone2_Zone2XmlStatus.xml" => Reply::Body(OLD_ZONE2_STATUS.to_vec()),
            "/goform/AppCommand.xml" => {
                Reply::Body(b"<html><body>Form is not defined</body></html>".to_vec())
            }
            _ => Reply::Status(404),
        }
    })
    .await
}

async fn connect(fake: &Fake, receiver_type: ReceiverType) -> Result<Avr, Error> {
    fake_builder(fake, receiver_type).connect().await
}

#[tokio::test]
async fn connects_to_an_avr_x_receiver() {
    let fake = avr_x_receiver().await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    let info = avr.info();
    assert_eq!(info.receiver_type, ReceiverType::AvrX);
    assert_eq!(info.port, fake.port);
    assert_eq!(info.update_method, UpdateMethod::AppCommand);
    assert_eq!(info.friendly_name, "Living room");
    assert_eq!(info.brand, Brand::Denon);
    assert_eq!(info.manufacturer.as_deref(), Some("Denon"));
    assert_eq!(info.model_name.as_deref(), Some("Denon AVR-X1600H"));
    assert_eq!(info.serial_number.as_deref(), Some("XXX"));
    assert_eq!(info.comm_api_version.as_deref(), Some("0301"));
    assert_eq!(info.mac_address.as_deref(), Some("0123456789AB"));
    assert_eq!(info.type_proof, TypeProof::Read);
    assert_eq!(info.zones, [Zone::Main, Zone::Zone2]);
    assert_eq!(info.zone_count, Some(2));
    // Nothing is read until update.
    assert_eq!(avr.snapshot().zone(Zone::Main).power, None);
}

#[tokio::test]
async fn update_reads_all_zones_with_one_request() {
    let fake = avr_x_receiver().await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    let before = fake.requests().len();
    avr.update().await.unwrap();
    let requests = fake.requests();
    assert_eq!(requests.len() - before, 1, "{requests:?}");
    let last = requests.last().unwrap();
    assert_eq!(
        (last.method.as_str(), last.path.as_str()),
        ("POST", "/goform/AppCommand.xml")
    );
    assert_eq!(
        String::from_utf8_lossy(&last.body)
            .matches("<cmd id=\"1\">")
            .count(),
        13
    );

    let state = avr.snapshot();
    let main = state.zone(Zone::Main);
    assert_eq!(main.power, Some(Power::On));
    assert_eq!(main.auto_standby, Some(AutoStandby::Minutes60));
    assert_eq!(main.source, Some(src("MPLAY")));
    assert_eq!(main.volume.map(Volume::db), Some(-36.5));
    assert_eq!(main.max_volume.map(Volume::db), Some(-10.0));
    assert_eq!(main.muted, Some(false));
    assert_eq!(main.sound_mode.as_deref(), Some("DOLBY ATMOS"));
    let zone2 = state.zone(Zone::Zone2);
    assert_eq!(zone2.power, Some(Power::Off));
    assert_eq!(zone2.auto_standby, Some(AutoStandby::Off));
    assert_eq!(zone2.source, Some(src("CD")));
    assert_eq!(zone2.volume, Some(Volume::MIN));
    assert_eq!(zone2.max_volume, None);
    assert_eq!(zone2.muted, Some(true));
    // Only the main zone has a sound mode.
    assert_eq!(zone2.sound_mode, None);
    assert_eq!(state.device().dimmer, Some(DimmerMode::Dim));
    assert_eq!(state.device().eco_mode, Some(EcoMode::On));
    // Zone 3 is not read: the receiver has two zones.
    assert_eq!(state.zone(Zone::Zone3).power, None);
}

#[tokio::test]
async fn watchers_are_told_only_about_changes() {
    let fake = avr_x_receiver().await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    let mut watcher = avr.state();
    assert!(!watcher.has_changed().unwrap());

    avr.update().await.unwrap();
    assert!(watcher.has_changed().unwrap());
    assert_eq!(
        watcher.borrow_and_update().zone(Zone::Main).power,
        Some(Power::On)
    );

    avr.update().await.unwrap();
    assert!(
        !watcher.has_changed().unwrap(),
        "same answer, no notification"
    );
}

#[tokio::test]
async fn a_connect_uses_the_given_reported_quick_selects() {
    let fake = avr_x_receiver().await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert_eq!(avr.info().reported_quick_selects, 0);
    assert!(!avr.has_quick_select(6));
    let avr = fake_builder(&fake, ReceiverType::AvrX)
        .quick_selects(6)
        .connect()
        .await
        .unwrap();
    assert_eq!(avr.info().reported_quick_selects, 6);
    assert!(avr.has_quick_select(6));
}

#[tokio::test]
async fn connects_to_an_older_receiver_with_status_pages() {
    let fake = old_receiver().await;
    let avr = connect(&fake, ReceiverType::Avr).await.unwrap();
    let info = avr.info();
    assert_eq!(info.receiver_type, ReceiverType::Avr);
    assert_eq!(info.port, fake.port);
    assert_eq!(info.update_method, UpdateMethod::StatusPages);
    assert_eq!(info.friendly_name, "DENON AVR-3313");
    // There is no device description.
    assert_eq!(info.brand, Brand::Denon);
    assert_eq!(info.model_name, None);
    assert_eq!(info.zones, [Zone::Main, Zone::Zone2]);

    let before = fake.requests().len();
    avr.update().await.unwrap();
    // Two pages for each of the two zones.
    assert_eq!(fake.requests().len() - before, 4);
    let state = avr.snapshot();
    let main = state.zone(Zone::Main);
    assert_eq!(main.power, Some(Power::On));
    assert_eq!(main.volume.map(Volume::db), Some(-70.0));
    assert_eq!(main.muted, Some(false));
    assert_eq!(main.source, Some(src("SAT/CBL")));
    assert_eq!(main.sound_mode.as_deref(), Some("PLII CINEMA"));
    assert_eq!(state.zone(Zone::Zone2).power, Some(Power::Off));
    assert_eq!(state.zone(Zone::Zone2).volume.map(Volume::db), Some(-58.0));
    // The source lists of the status page.
    let sources = &state.device().sources;
    assert_eq!(sources.name(&src("SAT/CBL")), Some("CBL/SAT"));
    assert_eq!(sources.name(&src("MPLAY")), Some("MEDIA PLAYER"));
    assert_eq!(
        sources.get(&src("BD")).and_then(|source| source.in_use),
        Some(true)
    );
    assert_eq!(sources.as_slice().len(), 13);
}

#[tokio::test]
async fn zone_pages_use_the_zone_name() {
    let fake = old_receiver().await;
    let avr = connect(&fake, ReceiverType::Avr).await.unwrap();
    avr.update().await.unwrap();
    let paths: Vec<String> = fake.requests().into_iter().map(|seen| seen.path).collect();
    assert!(
        fake.was_requested("/goform/formMainZone_MainZoneXml.xml?ZoneName=Zone2"),
        "{paths:?}"
    );
    assert!(
        fake.was_requested("/goform/formZone2_Zone2XmlStatus.xml"),
        "{paths:?}"
    );
}

#[tokio::test]
async fn avr_x_without_appcommand_uses_status_pages() {
    let fake = avr_x_receiver_without_appcommand().await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert_eq!(avr.info().receiver_type, ReceiverType::AvrX);
    assert_eq!(avr.info().update_method, UpdateMethod::StatusPages);
    avr.update().await.unwrap();
    // The status page of zone 2 is missing, so its power comes from the other page.
    assert_eq!(avr.snapshot().zone(Zone::Main).power, Some(Power::On));
    assert_eq!(avr.snapshot().zone(Zone::Zone2).power, Some(Power::On));
}

#[tokio::test]
async fn single_zone_receiver_has_one_zone_and_a_default_name() {
    let fake = Fake::start(|seen| match seen.path.as_str() {
        "/goform/Deviceinfo.xml" => Reply::Body(
            b"<Device_Info><CommApiVers>0301</CommApiVers><DeviceZones>1</DeviceZones></Device_Info>".to_vec(),
        ),
        _ => Reply::Status(404),
    })
    .await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert_eq!(avr.info().zones, [Zone::Main]);
    assert_eq!(avr.info().zone_count, Some(1));
    // The default name has the brand.
    assert_eq!(avr.info().friendly_name, "Denon AVR");
}

#[tokio::test]
async fn unusable_description_is_not_an_error() {
    for description in [
        &b"<html><body>no</body></html>"[..],
        b"<root><device><manufacturer>Sonos</manufacturer></device></root>",
    ] {
        let fake = Fake::start(move |seen| match seen.path.as_str() {
            "/goform/Deviceinfo.xml" => Reply::Body(AVR_X_INFO.to_vec()),
            "/description.xml" => Reply::Body(description.to_vec()),
            "/goform/AppCommand.xml" => Reply::Body(friendly_name_answer("Den")),
            _ => Reply::Status(404),
        })
        .await;
        let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
        assert_eq!(avr.info().brand, Brand::Denon);
        assert_eq!(avr.info().model_name, None);
        assert_eq!(avr.info().friendly_name, "Den");
    }
}

#[tokio::test]
async fn marantz_description_gives_the_brand() {
    let marantz = b"<root xmlns=\"urn:schemas-upnp-org:device-1-0\"><device>\
        <deviceType>urn:schemas-upnp-org:device:MediaRenderer:1</deviceType>\
        <manufacturer>Marantz</manufacturer><modelName>Marantz NR1711</modelName>\
        <friendlyName>Marantz Kitchen</friendlyName><serialNumber>S1</serialNumber></device></root>";
    let fake = Fake::start(|seen| match seen.path.as_str() {
        "/goform/Deviceinfo.xml" => Reply::Body(AVR_X_INFO.to_vec()),
        "/description.xml" => Reply::Body(marantz.to_vec()),
        "/goform/AppCommand.xml" => Reply::Body(b"<rx><cmd/></rx>".to_vec()),
        _ => Reply::Status(404),
    })
    .await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert_eq!(avr.info().brand, Brand::Marantz);
    assert_eq!(avr.info().model_name.as_deref(), Some("Marantz NR1711"));
    // The answer had no name, so the one from the description is used.
    assert_eq!(avr.info().friendly_name, "Marantz Kitchen");
}

#[tokio::test]
async fn blank_ids_are_none() {
    let fake = receiver_with_blank_ids().await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert_eq!(avr.info().serial_number, None);
    assert_eq!(avr.info().mac_address, None);
}

#[tokio::test]
async fn given_brand_is_used_without_a_description() {
    let fake = Fake::start(|seen| match seen.path.as_str() {
        "/goform/Deviceinfo.xml" => Reply::Body(AVR_X_INFO.to_vec()),
        "/goform/AppCommand.xml" => Reply::Body(b"<rx><cmd/></rx>".to_vec()),
        _ => Reply::Status(404),
    })
    .await;
    let avr = fake_builder(&fake, ReceiverType::AvrX)
        .brand(Brand::Marantz)
        .connect()
        .await
        .unwrap();
    assert_eq!(avr.info().brand, Brand::Marantz);
    assert_eq!(avr.info().friendly_name, "Marantz AVR");
}

/// A receiver without a device description whose device information has
/// this `BrandCode`.
async fn receiver_with_brand_code(code: &str) -> Fake {
    let info = format!(
        "<Device_Info><CommApiVers>0301</CommApiVers><ModelName>AVR-X1600H</ModelName>\
         <BrandCode>{code}</BrandCode></Device_Info>"
    )
    .into_bytes();
    Fake::start(move |seen| match seen.path.as_str() {
        "/goform/Deviceinfo.xml" => Reply::Body(info.clone()),
        "/goform/AppCommand.xml" => Reply::Body(b"<rx><cmd/></rx>".to_vec()),
        _ => Reply::Status(404),
    })
    .await
}

#[tokio::test]
async fn brand_code_is_used_without_a_description() {
    let fake = receiver_with_brand_code("1").await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert_eq!(avr.info().brand, Brand::Marantz);
    assert_eq!(avr.info().friendly_name, "Marantz AVR");
}

#[tokio::test]
async fn brand_code_wins_over_the_given_brand() {
    let fake = receiver_with_brand_code("0").await;
    let avr = fake_builder(&fake, ReceiverType::AvrX)
        .brand(Brand::Marantz)
        .connect()
        .await
        .unwrap();
    assert_eq!(avr.info().brand, Brand::Denon);
}

#[tokio::test]
async fn description_brand_wins_over_the_brand_code() {
    let fake = avr_x_receiver_with_info(
        b"<Device_Info><CommApiVers>0301</CommApiVers><BrandCode>1</BrandCode></Device_Info>",
    )
    .await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert_eq!(avr.info().brand, Brand::Denon);
}

#[tokio::test]
async fn unknown_brand_code_is_ignored() {
    let fake = receiver_with_brand_code("7").await;
    let avr = fake_builder(&fake, ReceiverType::AvrX)
        .brand(Brand::Marantz)
        .connect()
        .await
        .unwrap();
    assert_eq!(avr.info().brand, Brand::Marantz);
}

#[tokio::test]
async fn description_brand_wins_over_the_given_one() {
    let fake = avr_x_receiver().await;
    let avr = fake_builder(&fake, ReceiverType::AvrX)
        .brand(Brand::Marantz)
        .connect()
        .await
        .unwrap();
    assert_eq!(avr.info().brand, Brand::Denon);
}

#[tokio::test]
async fn description_is_tried_again_unless_it_timed_out() {
    for (hang, tries) in [(false, 2), (true, 1)] {
        let fake = Fake::start(move |seen| match seen.path.as_str() {
            "/goform/Deviceinfo.xml" => Reply::Body(AVR_X_INFO.to_vec()),
            "/description.xml" if hang => Reply::Hang,
            "/description.xml" => Reply::Close,
            _ => Reply::Status(404),
        })
        .await;
        connect(&fake, ReceiverType::AvrX).await.unwrap();
        assert_eq!(fake.count_path("/description.xml"), tries);
    }
}

#[tokio::test]
async fn nothing_answering_is_an_error() {
    let port = common::CLOSED_PORT;
    let error = local_builder()
        .probes(&[(ReceiverType::AvrX, port)])
        .description_port(port)
        .connect()
        .await
        .unwrap_err();
    assert!(error.is_unreachable(), "{error:?}");
}

#[tokio::test]
async fn silence_from_the_description_is_not_an_error() {
    let fake = Fake::start(|seen| match seen.path.as_str() {
        "/goform/Deviceinfo.xml" => Reply::Body(AVR_X_INFO.to_vec()),
        "/description.xml" => Reply::Hang,
        _ => Reply::Status(404),
    })
    .await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert_eq!(avr.info().model_name, None);
}

#[tokio::test]
async fn bad_answers_to_update_are_errors() {
    let answers: [&[u8]; 4] = [
        b"<rx><cmd/></rx>",
        b"<html><body>Error</body></html>",
        b"<rx><cmd></rx>",
        b"nothing",
    ];
    for answer in answers {
        let fake = Fake::start(
            move |seen| match (seen.method.as_str(), seen.path.as_str()) {
                ("GET", "/goform/Deviceinfo.xml") => Reply::Body(AVR_X_INFO.to_vec()),
                ("POST", "/goform/AppCommand.xml") if is_friendly_name_request(&seen.body) => {
                    Reply::Body(friendly_name_answer("X"))
                }
                ("POST", _) => Reply::Body(answer.to_vec()),
                _ => Reply::Status(404),
            },
        )
        .await;
        let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
        let error = avr.update().await.unwrap_err();
        assert!(matches!(error, Error::Protocol { .. }), "{error:?}");
        assert!(error.is_invalid_response());
        assert_eq!(avr.snapshot().zone(Zone::Main).power, None);
    }
}

#[tokio::test]
async fn update_reports_a_receiver_that_stops_answering() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};

    let silent = Arc::new(AtomicBool::new(false));
    let flag = silent.clone();
    let fake = Fake::start(
        move |seen| match (seen.method.as_str(), seen.path.as_str()) {
            ("GET", "/goform/Deviceinfo.xml") => Reply::Body(AVR_X_INFO.to_vec()),
            ("POST", _) if is_friendly_name_request(&seen.body) => {
                Reply::Body(friendly_name_answer("X"))
            }
            ("POST", _) if flag.load(Ordering::SeqCst) => Reply::Hang,
            ("POST", _) => Reply::Body(UPDATE_ANSWER.to_vec()),
            _ => Reply::Status(404),
        },
    )
    .await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    avr.update().await.unwrap();
    silent.store(true, Ordering::SeqCst);
    let error = avr.update().await.unwrap_err();
    assert!(error.is_timeout(), "{error:?}");
    // The values from the first update stay.
    assert_eq!(avr.snapshot().zone(Zone::Main).power, Some(Power::On));
}

#[tokio::test]
async fn update_reads_the_source_names_and_the_hidden_sources() {
    let fake = avr_x_receiver().await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    avr.update().await.unwrap();
    let state = avr.snapshot();
    let sources = &state.device().sources;
    // The XML names give the sources of the list.
    assert_eq!(sources.name(&src("MPLAY")), Some("Apple TV"));
    assert_eq!(sources.get(&src("MPLAY")).unwrap().in_use, Some(true));
    assert_eq!(sources.name(&src("CD")), None);
    assert_eq!(sources.get(&src("CD")).unwrap().in_use, Some(false));
}

#[tokio::test]
async fn update_reads_the_zone_names_and_the_friendly_name() {
    let fake = avr_x_receiver().await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    avr.update().await.unwrap();
    let state = avr.snapshot();
    assert_eq!(state.zone(Zone::Main).name.as_deref(), Some("MAIN ZONE"));
    assert_eq!(state.zone(Zone::Zone2).name.as_deref(), Some("Kitchen"));
    assert_eq!(state.device().friendly_name.as_deref(), Some("Denon AVR"));
}

#[tokio::test]
async fn update_with_appcommand_reads_tone_control() {
    for receiver_type in [ReceiverType::AvrX, ReceiverType::AvrX2016] {
        update_reads_tone_control(receiver_type).await;
    }
}

async fn update_reads_tone_control(receiver_type: ReceiverType) {
    let fake = avr_x_receiver().await;
    let avr = connect(&fake, receiver_type).await.unwrap();
    avr.update().await.unwrap();
    let request = fake
        .requests()
        .into_iter()
        .rev()
        .find(|seen| seen.path == "/goform/AppCommand.xml")
        .unwrap();
    assert_eq!(
        String::from_utf8_lossy(&request.body)
            .matches("<cmd id=\"1\">")
            .count(),
        13
    );
    let state = avr.snapshot();
    assert_eq!(state.device().tone_control, Some(true));
    assert_eq!(state.zone(Zone::Main).bass, ToneLevel::from_db(3));
    assert_eq!(state.zone(Zone::Main).treble, Some(ToneLevel::MAIN_MIN));
    // The other values are still read.
    assert_eq!(state.zone(Zone::Main).power, Some(Power::On));
}

const BASS_PAGE: &[u8] =
    include_bytes!("../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-speakers-bass.xml");
const CROSSOVERS_PAGE: &[u8] =
    include_bytes!("../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-speakers-crossovers.xml");

#[tokio::test]
async fn speaker_details_are_read_from_the_web_control_pages() {
    let receiver = avr_x_receiver().await;
    let web_interface = Fake::start(|seen| match seen.path.as_str() {
        "/ajax/speakers/get_config?type=4" => Reply::Body(DISTANCES_PAGE.to_vec()),
        "/ajax/speakers/get_config?type=6" => Reply::Body(CROSSOVERS_PAGE.to_vec()),
        "/ajax/option/get_config?type=3" => Reply::Body(CHANNEL_LEVELS_PAGE.to_vec()),
        "/ajax/speakers/get_config?type=7" => Reply::Body(BASS_PAGE.to_vec()),
        _ => Reply::Status(404),
    })
    .await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    assert!(avr.snapshot().device().speaker_setup.distances.is_none());
    let result = avr.update_speaker_details().await.unwrap();
    assert!(result.any_read());
    assert_eq!(result.distances, PageStatus::Read);
    assert_eq!(result.channel_levels, PageStatus::Read);
    let state = avr.snapshot();
    let setup = &state.device().speaker_setup;
    assert_eq!(setup.distances.as_ref().unwrap().entries.len(), 13);
    assert_eq!(setup.subwoofer_count, Some(2));
    assert_eq!(setup.crossovers.len(), 6);
    assert_eq!(setup.crossover_choices.len(), 13);
    assert_eq!(setup.bass.as_ref().unwrap().lpf_for_lfe, Some(120));
    // The 13 channels of the speaker setup are shown on the dial page.
    assert_eq!(state.device().channel_volumes.len(), 13);
    assert_eq!(state.device().active_channels.len(), 13);
    // The same pages again change nothing.
    let mut changes = avr.changes();
    assert!(avr.update_speaker_details().await.unwrap().any_read());
    assert!(changes.try_recv().is_err());
}

#[cfg(feature = "https")]
#[tokio::test]
async fn web_interface_pages_are_read_over_https_on_ports_that_end_in_443() {
    use tokio_rustls::rustls::version::{TLS12, TLS13};

    let receiver = avr_x_receiver().await;
    for version in [&TLS12, &TLS13] {
        let web_interface = Fake::start_https(version, |seen| match seen.path.as_str() {
            "/ajax/speakers/get_config?type=4" => Reply::Body(DISTANCES_PAGE.to_vec()),
            _ => Reply::Status(404),
        })
        .await;
        assert_eq!(web_interface.port % 1000, 443);
        let avr = fake_builder(&receiver, ReceiverType::AvrX)
            .web_interface_port(web_interface.port)
            .web_interface_config(test_http_config())
            .connect()
            .await
            .unwrap();
        let result = avr.update_speaker_details().await.unwrap();
        assert_eq!(result.distances, PageStatus::Read, "{version:?}");
        assert_eq!(result.crossovers, PageStatus::NotFound, "{version:?}");
        assert!(avr.snapshot().device().speaker_setup.distances.is_some());
    }
}

#[cfg(feature = "https")]
#[tokio::test]
async fn a_failed_tls_handshake_makes_the_pages_unreadable() {
    use denon_marantz::SpeakerDetails;

    let receiver = avr_x_receiver().await;
    let web_interface = Fake::start_without_tls().await;
    let mut config = test_http_config();
    config.connect_retry = std::time::Duration::from_millis(500);
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(config)
        .connect()
        .await
        .unwrap();
    let result = avr.update_speaker_details().await.unwrap();
    let unreadable = PageStatus::Unreadable;
    assert_eq!(
        result,
        SpeakerDetails {
            distances: unreadable,
            crossovers: unreadable,
            channel_levels: unreadable,
            bass: unreadable,
            playback_2ch: unreadable,
            xlr_assign: unreadable,
        }
    );
    // One connection per request: a TLS error is not tried again within
    // `connect_retry`. Five pages are asked for a second time after an
    // unreadable answer, and the channel level page only once: 5 x 2 + 1.
    assert_eq!(web_interface.connection_count(), 11);
}

#[cfg(not(feature = "https"))]
#[tokio::test]
async fn an_https_web_interface_port_needs_the_https_feature() {
    let receiver = avr_x_receiver().await;
    let error = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(10443)
        .connect()
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        Error::InvalidConfig(denon_marantz::ConfigRule::HttpsFeatureOff)
    ));
    common::assert_no_requests(&receiver);
}

#[tokio::test]
async fn a_missing_speaker_page_is_not_an_error() {
    let receiver = avr_x_receiver().await;
    let web_interface = Fake::start(|seen| match seen.path.as_str() {
        "/ajax/speakers/get_config?type=6" => Reply::Body(CROSSOVERS_PAGE.to_vec()),
        _ => Reply::Status(404),
    })
    .await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    let result = avr.update_speaker_details().await.unwrap();
    assert!(result.any_read());
    assert_eq!(result.distances, PageStatus::NotFound);
    assert_eq!(result.crossovers, PageStatus::Read);
    let state = avr.snapshot();
    let setup = &state.device().speaker_setup;
    assert!(setup.distances.is_none());
    assert_eq!(setup.crossovers.len(), 6);
}

#[tokio::test]
async fn a_receiver_without_the_port_is_an_error_that_the_client_can_see() {
    let receiver = avr_x_receiver().await;
    // A port that nothing listens on.
    let port = common::CLOSED_PORT;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    for _ in 0..2 {
        let error = avr.update_speaker_details().await.unwrap_err();
        assert!(error.is_unreachable(), "{error}");
    }
    assert!(avr.snapshot().device().speaker_setup.distances.is_none());
}

/// The page that the probe of the web interface port asks.
const PROBE_PATH: &str = SettingsGroup::General.path();

/// The reply of a web interface that has the distances page only.
fn distances_only(seen: &common::Seen) -> Reply {
    match seen.path.as_str() {
        DISTANCES_PATH => Reply::Body(DISTANCES_PAGE.to_vec()),
        _ => Reply::Status(404),
    }
}

/// A web interface that has the distances page only.
async fn web_interface_with_distances() -> Fake {
    Fake::start(distances_only).await
}

#[tokio::test]
async fn the_first_read_finds_the_web_interface_port_and_keeps_it() {
    let receiver = avr_x_receiver().await;
    let web_interface = web_interface_with_distances().await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[common::CLOSED_PORT, web_interface.port])
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    assert_eq!(avr.info().web_interface_port, None);
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(result.distances, PageStatus::Read);
    assert_eq!(avr.info().web_interface_port, Some(web_interface.port));
    assert_eq!(web_interface.count_path(PROBE_PATH), 1);
    avr.update_speaker_details().await.unwrap();
    assert_eq!(web_interface.count_path(PROBE_PATH), 1);
    // A known port is used without a probe.
    let info = avr.info().as_ref().clone();
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[common::CLOSED_PORT])
        .web_interface_config(test_http_config())
        .known(info.clone())
        .connect()
        .await
        .unwrap();
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(result.distances, PageStatus::Read);
    assert_eq!(web_interface.count_path(PROBE_PATH), 1);
    // The port of the builder wins over the known port.
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(common::CLOSED_PORT)
        .web_interface_config(test_http_config())
        .known(info)
        .connect()
        .await
        .unwrap();
    assert_eq!(avr.info().web_interface_port, Some(common::CLOSED_PORT));
    assert!(
        avr.update_speaker_details()
            .await
            .unwrap_err()
            .is_unreachable()
    );
}

#[tokio::test]
async fn the_probe_asks_all_ports_at_the_same_time() {
    let receiver = avr_x_receiver().await;
    let hanging = Fake::start(|_| Reply::Hang).await;
    let web_interface = web_interface_with_distances().await;
    // A serial probe would wait for this time on the hanging port.
    let mut config = test_http_config();
    config.request_timeout = std::time::Duration::from_secs(30);
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[hanging.port, web_interface.port])
        .web_interface_config(config)
        .connect()
        .await
        .unwrap();
    let result = tokio::time::timeout(
        std::time::Duration::from_secs(5),
        avr.update_speaker_details(),
    )
    .await
    .unwrap()
    .unwrap();
    assert_eq!(result.distances, PageStatus::Read);
    assert_eq!(avr.info().web_interface_port, Some(web_interface.port));
    assert_eq!(hanging.count_path(PROBE_PATH), 1);
}

#[test]
fn missing_sources_combine_their_web_pages() {
    use denon_marantz::MissingSources;

    let video = WebPages::of(denon_marantz_proto::VIDEO_SIGNAL_PATH);
    let bass = WebPages::of(BASS_PATH);
    let one = MissingSources {
        web_pages: video,
        ..MissingSources::default()
    };
    let other = MissingSources {
        tone_control: true,
        web_interface_refused: true,
        web_pages: bass,
        web_pages_failed: WebPages::of(CROSSOVERS_PATH),
        ..MissingSources::default()
    };
    let both = one | other;
    assert!(both.tone_control);
    assert!(both.web_interface_refused);
    assert!(!both.web_interface);
    assert!(
        (both
            | MissingSources {
                web_interface: true,
                ..MissingSources::default()
            })
        .web_interface
    );
    assert_eq!(both.web_pages, video | bass);
    assert_eq!(both.web_pages_failed, WebPages::of(CROSSOVERS_PATH));
    assert_eq!(
        both.all_web_pages(),
        video | bass | WebPages::of(CROSSOVERS_PATH)
    );
    assert!(both.web_pages.intersects(bass));
    assert!(!video.intersects(bass));
}

#[tokio::test]
async fn a_probe_without_an_answer_gives_the_error_and_no_port() {
    let receiver = avr_x_receiver().await;
    let closing = Fake::start(|_| Reply::Close).await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[common::CLOSED_PORT, closing.port])
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    for _ in 0..2 {
        let error = avr.update_speaker_details().await.unwrap_err();
        assert!(error.is_unreachable(), "{error}");
        assert_eq!(avr.info().web_interface_port, None);
    }
    // Each read probes again.
    assert_eq!(closing.count_path(PROBE_PATH), 2);
    // A closed connection is not a refused one.
    assert!(!avr.missing_sources().web_interface_refused);
}

/// An `Avr` with stored values and `missing`, whose probe ports all refuse
/// the connection.
async fn avr_with_refused_ports(missing: denon_marantz::MissingSources) -> (Fake, Avr) {
    let receiver = avr_x_receiver().await;
    let avr = common::refused_ports_builder(&receiver, missing)
        .await
        .connect()
        .await
        .unwrap();
    (receiver, avr)
}

#[tokio::test]
async fn a_probe_timeout_keeps_the_stored_mark_and_sets_nothing_more() {
    use denon_marantz::MissingSources;

    let receiver = avr_x_receiver().await;
    let info = common::stored_info(&receiver, ReceiverType::AvrX).await;
    let hanging = Fake::start(|_| Reply::Hang).await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[hanging.port])
        .web_interface_config(test_http_config())
        .known(info)
        .missing(MissingSources {
            web_interface_refused: true,
            ..MissingSources::default()
        })
        .connect()
        .await
        .unwrap();
    let error = avr.update_system_settings().await.unwrap_err();
    assert!(error.is_timeout(), "{error}");
    let missing = avr.missing_sources();
    assert!(missing.web_interface_refused);
    assert!(!missing.web_interface);
}

#[tokio::test]
async fn refused_ports_on_two_connects_mark_the_web_interface_missing() {
    use denon_marantz::{MissingSources, SkipReason};

    // First connect: the reads fail, and only the mark is set.
    let (_receiver, avr) = avr_with_refused_ports(MissingSources::default()).await;
    for _ in 0..2 {
        let error = avr.update_speaker_details().await.unwrap_err();
        assert!(error.is_unreachable(), "{error}");
    }
    let first = avr.missing_sources();
    assert!(first.web_interface_refused);
    assert!(!first.web_interface);
    assert_eq!(first.all_web_pages(), WebPages::EMPTY);
    // Second connect with the stored mark: the read is skipped.
    let (_receiver, avr) = avr_with_refused_ports(first).await;
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(result.distances, PageStatus::Skipped(SkipReason::Missing));
    assert_eq!(
        result.channel_levels,
        PageStatus::Skipped(SkipReason::Missing)
    );
    let second = avr.missing_sources();
    assert!(second.web_interface);
    assert_eq!(second.all_web_pages(), WebPages::ALL);
    assert_eq!(
        avr.update_system_settings().await.unwrap(),
        PageStatus::Skipped(SkipReason::Missing)
    );
    assert_eq!(avr.info().web_interface_port, None);
}

#[tokio::test]
async fn a_stored_missing_web_interface_is_not_asked() {
    use denon_marantz::{MissingSources, SkipReason};

    let (_receiver, web_interface, avr) = avr_with_stored_missing(MissingSources {
        web_interface: true,
        ..MissingSources::default()
    })
    .await;
    let result = avr.update_speaker_details().await.unwrap();
    assert!(!result.any_read());
    assert_eq!(
        result.channel_levels,
        PageStatus::Skipped(SkipReason::Missing)
    );
    assert!(matches!(
        avr.refresh_signal_pages().await,
        Err(Error::NothingRead)
    ));
    assert_eq!(web_interface.requests().len(), 0);
}

/// An `Avr` with a stored web interface port and `missing`, for a web
/// interface that gives `reply`.
async fn avr_with_known_port(
    missing: denon_marantz::MissingSources,
    reply: Reply,
) -> (Fake, Fake, Avr) {
    let receiver = avr_x_receiver().await;
    let web_interface = Fake::start(move |_| reply.clone()).await;
    let mut info = common::stored_info(&receiver, ReceiverType::AvrX).await;
    info.web_interface_port = Some(web_interface.port);
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_config(test_http_config())
        .known(info)
        .missing(missing)
        .connect()
        .await
        .unwrap();
    (receiver, web_interface, avr)
}

#[tokio::test]
async fn an_answer_on_a_known_port_clears_the_refused_mark() {
    use denon_marantz::MissingSources;

    let marked = MissingSources {
        web_interface_refused: true,
        ..MissingSources::default()
    };
    let (_receiver, _web, avr) = avr_with_known_port(marked, Reply::Hang).await;
    avr.update_system_settings().await.unwrap_err();
    assert!(avr.missing_sources().web_interface_refused);
    let (_receiver, _web, avr) = avr_with_known_port(marked, Reply::Status(404)).await;
    avr.update_system_settings().await.unwrap();
    assert!(!avr.missing_sources().web_interface_refused);
}

#[tokio::test]
async fn a_known_port_wins_over_a_stored_missing_web_interface() {
    use denon_marantz::MissingSources;

    let missing = MissingSources {
        web_interface: true,
        ..MissingSources::default()
    };
    let (_receiver, web, avr) = avr_with_known_port(missing, Reply::Status(404)).await;
    assert_eq!(
        avr.update_system_settings().await.unwrap(),
        PageStatus::NotFound
    );
    assert!(!avr.missing_sources().web_interface);
    assert_eq!(web.requests().len(), 1);
}

#[tokio::test]
async fn a_found_port_clears_the_refused_mark() {
    use denon_marantz::MissingSources;

    let (_receiver, web_interface, avr) = avr_with_stored_missing(MissingSources {
        web_interface_refused: true,
        ..MissingSources::default()
    })
    .await;
    avr.update_speaker_details().await.unwrap();
    assert_eq!(avr.info().web_interface_port, Some(web_interface.port));
    assert!(!avr.missing_sources().web_interface_refused);
}

#[tokio::test]
async fn an_empty_list_of_web_interface_ports_is_refused() {
    let receiver = avr_x_receiver().await;
    let error = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[])
        .connect()
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        Error::InvalidConfig(denon_marantz::ConfigRule::NoWebInterfacePorts)
    ));
    common::assert_no_requests(&receiver);
}

#[cfg(feature = "https")]
#[tokio::test]
async fn the_probe_finds_an_https_web_interface() {
    use tokio_rustls::rustls::version::TLS13;

    let receiver = avr_x_receiver().await;
    let web_interface = Fake::start_https(&TLS13, distances_only).await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[common::CLOSED_PORT, web_interface.port])
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(result.distances, PageStatus::Read);
    assert_eq!(avr.info().web_interface_port, Some(web_interface.port));
}

#[cfg(not(feature = "https"))]
#[tokio::test]
async fn a_known_https_port_is_not_used_without_the_https_feature() {
    let receiver = avr_x_receiver().await;
    let web_interface = web_interface_with_distances().await;
    let mut info = common::stored_info(&receiver, ReceiverType::AvrX).await;
    info.web_interface_port = Some(denon_marantz_proto::WEB_INTERFACE_HTTPS_PORT);
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[
            denon_marantz_proto::WEB_INTERFACE_HTTPS_PORT,
            web_interface.port,
        ])
        .web_interface_config(test_http_config())
        .known(info)
        .connect()
        .await
        .unwrap();
    assert_eq!(avr.info().web_interface_port, None);
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(result.distances, PageStatus::Read);
    assert_eq!(avr.info().web_interface_port, Some(web_interface.port));
}

#[tokio::test]
async fn a_page_with_a_server_error_on_both_tries_is_not_asked_again() {
    use denon_marantz::SkipReason;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let receiver = avr_x_receiver().await;
    let distances = std::sync::Arc::new(AtomicUsize::new(0));
    let asked = distances.clone();
    let web_interface = Fake::start(move |seen| match seen.path.as_str() {
        // A server error once: the second try reads the page.
        DISTANCES_PATH => {
            if asked.fetch_add(1, Ordering::Relaxed) == 0 {
                Reply::Status(500)
            } else {
                Reply::Body(DISTANCES_PAGE.to_vec())
            }
        }
        CROSSOVERS_PATH => Reply::Status(500),
        _ => Reply::Status(404),
    })
    .await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(result.distances, PageStatus::Read);
    assert_eq!(result.crossovers, PageStatus::Refused(500));
    assert_eq!(result.bass, PageStatus::NotFound);
    let missing = avr.missing_sources();
    assert!(!missing.all_web_pages().contains(DISTANCES_PATH));
    assert_eq!(missing.web_pages_failed, WebPages::of(CROSSOVERS_PATH));
    assert!(missing.web_pages.contains(BASS_PATH));
    assert!(!missing.web_pages.contains(CROSSOVERS_PATH));
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(result.distances, PageStatus::Read);
    assert_eq!(result.crossovers, PageStatus::Skipped(SkipReason::Missing));
    assert_eq!(result.bass, PageStatus::Skipped(SkipReason::Missing));
    assert_eq!(web_interface.count_path(CROSSOVERS_PATH), 2);
    // The channel level page is never marked: a Dirac ART filter makes it
    // fail while the filter is active.
    assert_eq!(result.channel_levels, PageStatus::NotFound);
}

/// An `Avr` for a web interface whose distances page gives the replies of
/// `replies` in turn, and the last one after that. The other pages answer
/// 404, the channel level page 500.
async fn avr_with_distances_replies(replies: Vec<Reply>) -> (Fake, Fake, Avr) {
    use std::sync::atomic::{AtomicUsize, Ordering};

    let receiver = avr_x_receiver().await;
    let asked = AtomicUsize::new(0);
    let web_interface = Fake::start(move |seen| match seen.path.as_str() {
        DISTANCES_PATH => {
            let index = asked.fetch_add(1, Ordering::Relaxed).min(replies.len() - 1);
            replies[index].clone()
        }
        CHANNEL_LEVELS_PATH => Reply::Status(500),
        _ => Reply::Status(404),
    })
    .await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    (receiver, web_interface, avr)
}

#[tokio::test]
async fn which_answers_of_two_tries_mark_a_page_missing() {
    let unreadable = || Reply::Body(b"x".to_vec());
    // The second value is true if the page is in `web_pages` (404).
    for (replies, missing) in [
        (vec![Reply::Status(500), Reply::Status(404)], true),
        (vec![Reply::Status(500), unreadable()], false),
        (vec![unreadable(), Reply::Status(500)], false),
        (vec![Reply::Status(503), Reply::Status(503)], false),
    ] {
        let label = format!("{replies:?}");
        let (_receiver, web, avr) = avr_with_distances_replies(replies).await;
        avr.update_speaker_details().await.unwrap();
        let found = avr.missing_sources();
        assert_eq!(found.web_pages.contains(DISTANCES_PATH), missing, "{label}");
        assert_eq!(found.web_pages_failed, WebPages::EMPTY, "{label}");
        // The channel level page gives 500 and is asked again.
        let again = avr.update_speaker_details().await.unwrap();
        assert_eq!(again.channel_levels, PageStatus::Refused(500));
        assert_eq!(web.count_path(CHANNEL_LEVELS_PATH), 2);
    }
}

#[tokio::test]
async fn a_page_that_was_read_is_not_marked_after_a_server_error_on_both_tries() {
    let replies = vec![
        Reply::Body(DISTANCES_PAGE.to_vec()),
        Reply::Status(500),
        Reply::Status(500),
        Reply::Body(DISTANCES_PAGE.to_vec()),
    ];
    let (_receiver, web, avr) = avr_with_distances_replies(replies).await;
    assert_eq!(
        avr.update_speaker_details().await.unwrap().distances,
        PageStatus::Read
    );
    assert_eq!(
        avr.update_speaker_details().await.unwrap().distances,
        PageStatus::Refused(500)
    );
    assert!(
        !avr.missing_sources()
            .all_web_pages()
            .contains(DISTANCES_PATH)
    );
    assert_eq!(
        avr.update_speaker_details().await.unwrap().distances,
        PageStatus::Read
    );
    assert_eq!(web.count_path(DISTANCES_PATH), 4);
}

/// An `Avr` with stored values and these stored missing pages, for a web
/// interface that answers 404 and that the probe finds.
async fn avr_with_stored_missing(missing: denon_marantz::MissingSources) -> (Fake, Fake, Avr) {
    let receiver = avr_x_receiver().await;
    let info = common::stored_info(&receiver, ReceiverType::AvrX).await;
    let web_interface = Fake::start(|_| Reply::Status(404)).await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[web_interface.port])
        .web_interface_config(test_http_config())
        .known(info)
        .missing(missing)
        .connect()
        .await
        .unwrap();
    (receiver, web_interface, avr)
}

#[tokio::test]
async fn stored_missing_pages_are_not_asked() {
    use denon_marantz::{MissingSources, SkipReason};

    let (_receiver, web_interface, avr) = avr_with_stored_missing(MissingSources {
        web_pages: WebPages::of(SettingsGroup::Audio.path()),
        ..MissingSources::default()
    })
    .await;
    let result = avr.update_settings_availability().await.unwrap();
    let audio = result
        .pages
        .iter()
        .find(|(group, _)| *group == SettingsGroup::Audio);
    assert_eq!(
        audio.map(|(_, status)| *status),
        Some(PageStatus::Skipped(SkipReason::Missing))
    );
    // The probe asks the page of the general group, and the read asks it
    // again.
    assert_eq!(web_interface.count_path(PROBE_PATH), 2);
    assert_eq!(web_interface.count_path(SettingsGroup::Audio.path()), 0);
}

#[tokio::test]
async fn a_read_of_missing_pages_only_sends_no_request() {
    use denon_marantz::{MissingSources, SkipReason};
    use denon_marantz_proto::SYSTEM_SETTINGS_PATH;

    // Pages that failed with 500 are not asked either.
    let (_receiver, web_interface, avr) = avr_with_stored_missing(MissingSources {
        web_pages_failed: WebPages::of(SYSTEM_SETTINGS_PATH),
        ..MissingSources::default()
    })
    .await;
    assert_eq!(
        avr.update_system_settings().await.unwrap(),
        PageStatus::Skipped(SkipReason::Missing)
    );
    assert_eq!(web_interface.requests().len(), 0);
    assert_eq!(avr.info().web_interface_port, None);
}

#[tokio::test]
async fn reads_at_the_same_time_share_one_probe() {
    let receiver = avr_x_receiver().await;
    let web_interface = web_interface_with_distances().await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[common::CLOSED_PORT, web_interface.port])
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    let (speakers, sources) =
        tokio::join!(avr.update_speaker_details(), avr.update_source_details());
    assert_eq!(speakers.unwrap().distances, PageStatus::Read);
    assert!(sources.is_ok());
    assert_eq!(web_interface.count_path(PROBE_PATH), 1);
}

#[tokio::test]
async fn verify_keeps_the_found_web_interface_port() {
    let receiver = avr_x_receiver().await;
    let web_interface = web_interface_with_distances().await;
    let info = common::stored_info(&receiver, ReceiverType::AvrX).await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[web_interface.port])
        .web_interface_config(test_http_config())
        .known(info)
        .connect()
        .await
        .unwrap();
    avr.update_speaker_details().await.unwrap();
    assert_eq!(avr.verify().await.unwrap(), None);
    assert_eq!(avr.info().web_interface_port, Some(web_interface.port));
}

#[cfg(not(feature = "https"))]
#[tokio::test]
async fn https_probe_ports_need_the_https_feature() {
    let receiver = avr_x_receiver().await;
    let error = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_probe_ports(&[denon_marantz_proto::WEB_INTERFACE_HTTPS_PORT])
        .connect()
        .await
        .unwrap_err();
    assert!(matches!(
        error,
        Error::InvalidConfig(denon_marantz::ConfigRule::HttpsFeatureOff)
    ));
    common::assert_no_requests(&receiver);
}

const INPUT_ASSIGN_PAGE: &[u8] =
    include_bytes!("../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-inputs-assign.xml");
const SOURCE_NAMES_PAGE: &[u8] =
    include_bytes!("../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-inputs-names.xml");

#[tokio::test]
async fn source_details_are_read_from_the_web_control_pages() {
    let receiver = avr_x_receiver().await;
    let web_interface = Fake::start(|seen| match seen.path.as_str() {
        "/ajax/inputs/get_config?type=2" => Reply::Body(INPUT_ASSIGN_PAGE.to_vec()),
        "/ajax/inputs/get_config?type=3" => Reply::Body(SOURCE_NAMES_PAGE.to_vec()),
        _ => Reply::Status(404),
    })
    .await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    let result = avr.update_source_details().await.unwrap();
    assert!(result.assignments.is_read() && result.names.is_read());
    let state = avr.snapshot();
    let apple = state.device().sources.get(&src("MPLAY")).unwrap();
    assert_eq!(apple.hdmi_input.as_deref(), Some("2"));
    let bluray = state.device().sources.get(&src("BD")).unwrap();
    assert_eq!(bluray.default_name.as_deref(), Some("Blu-ray"));
    assert_eq!(bluray.auto_name.as_deref(), Some("UDP-203"));
    assert_eq!(state.device().sources.max_name_length(), Some(16));
    // Reading the same pages again changes nothing.
    let mut changes = avr.changes();
    assert!(avr.update_source_details().await.unwrap().any_read());
    assert!(changes.try_recv().is_err());
}

#[tokio::test]
async fn missing_source_pages_are_skipped_and_a_closed_port_is_an_error() {
    let receiver = avr_x_receiver().await;
    let web_interface = Fake::start(|_| Reply::Status(404)).await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    let result = avr.update_source_details().await.unwrap();
    assert!(!result.any_read());
    assert_eq!(result.assignments, PageStatus::NotFound);
    assert!(avr.snapshot().device().sources.get(&src("MPLAY")).is_none());

    let port = common::CLOSED_PORT;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    assert!(
        avr.update_source_details()
            .await
            .unwrap_err()
            .is_unreachable()
    );
}

#[tokio::test]
async fn refused_and_unreadable_pages_are_reported_per_page() {
    let receiver = avr_x_receiver().await;
    let web_interface = Fake::start(|seen| match seen.path.as_str() {
        "/ajax/speakers/get_config?type=4" => Reply::Status(500),
        "/ajax/speakers/get_config?type=6" => Reply::Body(b"<html>sorry</html>".to_vec()),
        "/ajax/option/get_config?type=3" => Reply::Status(403),
        "/ajax/speakers/get_config?type=7" => Reply::Body(BASS_PAGE.to_vec()),
        _ => Reply::Status(404),
    })
    .await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    let result = avr.update_speaker_details().await.unwrap();
    assert_eq!(result.distances, PageStatus::Refused(500));
    assert_eq!(result.crossovers, PageStatus::Unreadable);
    assert_eq!(result.channel_levels, PageStatus::Refused(403));
    assert_eq!(result.bass, PageStatus::Read);
    assert!(result.any_read());
}

#[tokio::test]
async fn settings_availability_are_read_from_the_web_control_pages() {
    const GROUPS: [(&str, &[u8]); 7] = [
        (
            "/ajax/audio/get_config?type=1",
            include_bytes!(
                "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-availability-audio.xml"
            ),
        ),
        (
            "/ajax/video/get_config?type=1",
            include_bytes!(
                "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-availability-video.xml"
            ),
        ),
        (
            "/ajax/inputs/get_config?type=1",
            include_bytes!(
                "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-availability-inputs.xml"
            ),
        ),
        (
            "/ajax/speakers/get_config?type=1",
            include_bytes!(
                "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-availability-speakers.xml"
            ),
        ),
        (
            "/ajax/network/get_config?type=1",
            include_bytes!(
                "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-availability-network.xml"
            ),
        ),
        (
            "/ajax/general/get_config?type=1",
            include_bytes!(
                "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-availability-general.xml"
            ),
        ),
        (
            "/ajax/option/get_config?type=1",
            include_bytes!(
                "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-availability-option.xml"
            ),
        ),
    ];
    let receiver = avr_x_receiver().await;
    // The video group is missing on this fake receiver.
    let web_interface = Fake::start(|seen| {
        GROUPS
            .iter()
            .filter(|(path, _)| !path.contains("/video/"))
            .find(|(path, _)| *path == seen.path)
            .map_or(Reply::Status(404), |(_, body)| Reply::Body(body.to_vec()))
    })
    .await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    let result = avr.update_settings_availability().await.unwrap();
    assert!(result.any_read());
    assert_eq!(
        result.status(SettingsGroup::Speakers),
        Some(PageStatus::Read)
    );
    assert_eq!(
        result.status(SettingsGroup::Video),
        Some(PageStatus::NotFound)
    );
    let state = avr.snapshot();
    let crossovers = state
        .device()
        .settings_availability
        .setting(setting_names::speakers::CROSSOVERS)
        .unwrap();
    assert_eq!(crossovers.availability, Availability::Blocked);
    assert_eq!(crossovers.reason_code, Some(3));
    assert!(
        state
            .device()
            .settings_availability
            .group(SettingsGroup::Video)
            .is_none()
    );
    // The same pages again change nothing.
    let mut changes = avr.changes();
    assert!(avr.update_settings_availability().await.unwrap().any_read());
    assert!(changes.try_recv().is_err());
}

#[tokio::test]
async fn setting_details_are_read_from_the_detail_pages() {
    let receiver = avr_x_receiver().await;
    // The HDMI setup page is missing on this fake receiver.
    let web_interface = Fake::start(|seen| match seen.path.as_str() {
        "/ajax/audio/get_config?type=4" => Reply::Body(
            include_bytes!(
                "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-details-surround.xml"
            )
            .to_vec(),
        ),
        "/ajax/video/get_config?type=4" => Reply::Body(
            include_bytes!(
                "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-details-output.xml"
            )
            .to_vec(),
        ),
        _ => Reply::Status(404),
    })
    .await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    let result = avr.update_detailed_availability().await.unwrap();
    assert_eq!(
        result.status(SettingsGroup::SurroundParameters),
        Some(PageStatus::Read)
    );
    assert_eq!(
        result.status(SettingsGroup::HdmiSetup),
        Some(PageStatus::NotFound)
    );
    let state = avr.snapshot();
    let settings = &state.device().settings_availability;
    assert_eq!(
        settings
            .setting(setting_names::surround_parameters::DIALOG_CONTROL)
            .unwrap()
            .availability,
        Availability::NotOffered
    );
    assert_eq!(
        settings
            .setting(setting_names::output_settings::HDMI_UPSCALER)
            .unwrap()
            .availability,
        Availability::Blocked
    );
    // Only the pages of the details were asked for.
    assert!(
        web_interface
            .requests()
            .iter()
            .all(|seen| seen.path.contains("type=4") || seen.path.contains("type=3"))
    );
}

#[tokio::test]
async fn system_settings_are_read_from_the_web_control_page() {
    let receiver = avr_x_receiver().await;
    let web_interface = Fake::start(|seen| match seen.path.as_str() {
        "/ajax/advanced/get_config?type=3" => Reply::Body(
            include_bytes!(
                "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-system-settings.xml"
            )
            .to_vec(),
        ),
        _ => Reply::Status(404),
    })
    .await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    assert_eq!(
        avr.update_system_settings().await.unwrap(),
        PageStatus::Read
    );
    let settings = avr.snapshot().device().system_settings;
    assert_eq!(settings.network_control, Some(NetworkControl::Always));
    assert_eq!(settings.allow_update, Some(true));
    assert_eq!(settings.hdmi_control, Some(false));
    // The same page again changes nothing.
    let mut changes = avr.changes();
    avr.update_system_settings().await.unwrap();
    assert!(changes.try_recv().is_err());
}

macro_rules! fixture {
    ($name:literal) => {
        include_bytes!(concat!(
            "../../denon-marantz-proto/tests/data/xml/AVC-A10H-web-",
            $name,
            ".xml"
        ))
    };
}

async fn avr_with_web_interface(pages: &'static [(&'static str, &'static [u8])]) -> (Avr, Fake) {
    let receiver = avr_x_receiver().await;
    let web = web_interface_with_pages(pages).await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    (avr, web)
}

#[tokio::test]
async fn the_video_menu_is_read_from_its_pages() {
    use denon_marantz_proto::{HdcpMode, OsdVolume, SignalFormat, TvFormat, VideoMenuPage};
    // The TV format page is missing on this fake receiver.
    static PAGES: [(&str, &[u8]); 5] = [
        ("/ajax/video/get_config?type=7", fixture!("video-osd")),
        ("/ajax/video/get_config?type=11", fixture!("video-hdcp")),
        (
            "/ajax/video/get_config?type=12",
            fixture!("video-screen-saver"),
        ),
        (
            "/ajax/video/get_config?type=13",
            fixture!("video-hdmi-scaler"),
        ),
        (
            "/ajax/video/get_config?type=14",
            fixture!("video-4k8k-per-input"),
        ),
    ];
    let (avr, _web) = avr_with_web_interface(&PAGES).await;
    let result = avr.update_video_details().await.unwrap();
    assert!(result.any_read());
    assert_eq!(
        result.status(VideoMenuPage::TvFormat),
        Some(PageStatus::NotFound)
    );
    assert_eq!(result.status(VideoMenuPage::Hdcp), Some(PageStatus::Read));
    let state = avr.snapshot();
    let menu = &state.device().video_menu;
    assert_eq!(menu.on_screen_display.unwrap().volume, Some(OsdVolume::Off));
    assert_eq!(menu.tv_format, None::<TvFormat>);
    assert_eq!(menu.screen_saver, Some(false));
    assert_eq!(menu.hdmi_upscaler, Some(false));
    assert_eq!(menu.hdcp[0].value, Some(HdcpMode::Auto));
    assert_eq!(menu.signal_format[0].value, Some(SignalFormat::Enhanced8k));
    // The same pages again change nothing.
    let mut changes = avr.changes();
    avr.update_video_details().await.unwrap();
    assert!(changes.try_recv().is_err());
}

#[tokio::test]
async fn the_general_settings_are_read_from_their_pages() {
    use denon_marantz_proto::{GeneralPage, Language, Trigger, TriggerItemKind};
    static PAGES: [(&str, &[u8]); 6] = [
        (
            "/ajax/general/get_config?type=2",
            fixture!("general-language"),
        ),
        (
            "/ajax/general/get_config?type=11",
            fixture!("general-firmware"),
        ),
        (
            "/ajax/general/get_config?type=14",
            fixture!("general-usage-data"),
        ),
        (
            "/ajax/general/get_config?type=8",
            fixture!("general-trigger-a"),
        ),
        (
            "/ajax/general/get_config?type=9",
            fixture!("general-trigger-b"),
        ),
        (
            "/ajax/general/get_config?type=20",
            fixture!("general-trigger-c"),
        ),
    ];
    let (avr, _web) = avr_with_web_interface(&PAGES).await;
    let result = avr.update_general_settings().await.unwrap();
    assert_eq!(result.pages.len(), GeneralPage::ALL.len());
    assert!(result.pages.iter().all(|(_, status)| status.is_read()));
    let state = avr.snapshot();
    let general = &state.device().general_settings;
    assert_eq!(general.language, Some(Language::English));
    assert_eq!(general.auto_update, Some(false));
    assert_eq!(general.time_zone, Some(28));
    assert_eq!(general.usage_data, Some(false));
    assert_eq!(general.triggers.len(), 3);
    let first = general.trigger(Trigger::One).unwrap();
    let source = first
        .enabled()
        .find(|item| item.kind == TriggerItemKind::Source);
    assert_eq!(source.unwrap().source, Some(Source::Bluray));
}

#[tokio::test]
async fn speaker_details_and_source_details_have_the_new_pages() {
    use denon_marantz_proto::XlrTarget;
    static PAGES: [(&str, &[u8]); 3] = [
        (
            "/ajax/speakers/get_config?type=9",
            fixture!("speakers-playback-2ch"),
        ),
        (
            "/ajax/speakers/get_config?type=12",
            fixture!("speakers-xlr-assign"),
        ),
        (
            "/ajax/inputs/get_config?type=5",
            fixture!("inputs-source-levels"),
        ),
    ];
    let (avr, _web) = avr_with_web_interface(&PAGES).await;
    let speakers = avr.update_speaker_details().await.unwrap();
    assert_eq!(speakers.playback_2ch, PageStatus::Read);
    assert_eq!(speakers.xlr_assign, PageStatus::Read);
    assert!(speakers.any_read());
    let sources = avr.update_source_details().await.unwrap();
    assert_eq!(sources.levels, PageStatus::Read);
    assert_eq!(sources.assignments, PageStatus::NotFound);
    let state = avr.snapshot();
    let device = state.device();
    assert_eq!(device.playback_2ch.as_ref().unwrap().distances.len(), 2);
    assert_eq!(
        device.xlr_assign.as_ref().unwrap().outputs[0].choices[0],
        XlrTarget::Subwoofer
    );
    assert_eq!(device.source_levels.analog_db, Some(0));
}

fn audyssey_requests(fake: &Fake) -> usize {
    fake.count_path("/goform/AppCommand0300.xml")
}

#[tokio::test]
async fn update_of_a_2016_receiver_reads_the_audyssey_settings() {
    let answer = appcommand0300_answer(
        "<param name=\"dynamiceq\" control=\"1\">1</param>\
        <param name=\"reflevoffset\" control=\"1\">5</param>\
        <param name=\"dynamicvol\" control=\"1\">2</param>\
        <param name=\"multeq\" control=\"1\">2</param>",
    );
    let answer: &'static str = Box::leak(answer.into_boxed_str());
    let fake = receiver_with_audyssey(Some(answer), true).await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    let state = avr.snapshot();
    let device = state.device();
    assert_eq!(device.dynamic_eq, Some(true));
    assert!(device.multi_eq.is_some());
    assert!(device.reference_level_offset.is_some());
    assert!(device.dynamic_volume.is_some());
}

#[tokio::test]
async fn update_of_a_2016_receiver_reads_the_signal() {
    let answer = appcommand0300_answer("");
    let answer: &'static str = Box::leak(answer.into_boxed_str());
    let fake = receiver_with_audyssey(Some(answer), true).await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    let state = avr.snapshot();
    let signal = &state.device().signal;
    assert_eq!(signal.video.input.as_deref(), Some("4K50"));
    // `---` is no signal.
    assert_eq!(signal.video.output, None);
    // The text of the receiver is trimmed, and the rate is read as a number.
    assert_eq!(signal.audio_signal.as_deref(), Some("Dolby Atmos"));
    assert_eq!(signal.audio_sound.as_deref(), Some("Stereo"));
    assert_eq!(
        signal.sampling_rate.map(denon_marantz::SamplingRate::hz),
        Some(44_100)
    );
    assert_eq!(signal.channels.input.unwrap().to_string(), "2.0");
    assert_eq!(signal.channels.output.unwrap().to_string(), "2.1.1");
    // Audyssey values that are blank are unknown.
    assert_eq!(state.device().dynamic_eq, None);
}

#[tokio::test]
async fn blank_audyssey_values_are_unknown() {
    // A receiver that is calibrated with Dirac answers with blank values.
    let answer = appcommand0300_answer(
        "<param name=\"dynamiceq\" control=\"0\"></param>\
        <param name=\"reflevoffset\" control=\"0\"></param>\
        <param name=\"dynamicvol\" control=\"0\"></param>\
        <param name=\"multeq\" control=\"0\"></param>",
    );
    let answer: &'static str = Box::leak(answer.into_boxed_str());
    let fake = receiver_with_audyssey(Some(answer), true).await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    let state = avr.snapshot();
    assert_eq!(state.device().dynamic_eq, None);
    assert_eq!(state.device().multi_eq, None);
}

#[tokio::test]
async fn a_refused_web_interface_page_logs_in_the_avr_span() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz=trace");
    let receiver = avr_x_receiver().await;
    let web_interface = Fake::start(|_| Reply::Status(500)).await;
    let avr = fake_builder(&receiver, ReceiverType::AvrX)
        .web_interface_port(web_interface.port)
        .web_interface_config(test_http_config())
        .connect()
        .await
        .unwrap();
    let span = logs.span_of("request", 0, "avr");
    // The refused page is only logged, outside an HTTP request.
    avr.update_speaker_details().await.unwrap();
    assert_eq!(logs.span_of("web interface page not read", 0, "avr"), span);
    logs.assert_all_in(0, &[&span]);
}

#[tokio::test]
async fn a_missing_appcommand0300_query_logs_in_the_avr_span() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz=trace");
    let fake = receiver_with_audyssey(None, true).await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    let span = logs.span_of("request", 0, "avr");
    // The missing query is only logged, outside an HTTP request.
    avr.update_signal_and_settings().await.unwrap();
    assert_eq!(logs.span_of("AppCommand0300 not read", 0, "avr"), span);
    logs.assert_all_in(0, &[&span]);
}

#[tokio::test]
async fn a_receiver_without_the_audyssey_query_is_asked_once() {
    let fake = receiver_with_audyssey(None, true).await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    // The missing query is not an error, and it is not asked again.
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::NotFound
    );
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::NotFound
    );
    assert_eq!(audyssey_requests(&fake), 1);
}

#[tokio::test]
async fn an_error_item_keeps_the_channels_that_the_state_has() {
    let good = appcommand0300_answer("");
    let bad = good.replace(&appcommand0300_item("GetInputSignal"), "<error>2</error>");
    let fake = receiver_with_signal_answers(true, move |asked| {
        Reply::Body(if asked == 0 { &good } else { &bad }.clone().into_bytes())
    })
    .await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    let state = avr.snapshot();
    let signal = &state.device().signal;
    assert_eq!(signal.channels.input.unwrap().to_string(), "2.0");
    assert_eq!(signal.channels.output.unwrap().to_string(), "2.1.1");
}

#[tokio::test]
async fn a_receiver_without_the_output_settings_is_not_asked_for_them() {
    let answer: &'static str = Box::leak(appcommand0300_answer("").into_boxed_str());
    let fake = receiver_with_audyssey(Some(answer), true).await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    assert!(!avr.info().hdmi_output_over_http());
    assert_eq!(avr.info().queries, None);
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    let bodies = appcommand0300_requests(&fake);
    assert!(
        bodies
            .iter()
            .all(|body| !body.contains("GetOutputSettings")),
        "{bodies:?}"
    );
}

#[tokio::test]
async fn update_of_a_receiver_with_the_output_settings_reads_the_hdmi_output() {
    let answer = appcommand0300_answer("").replace("</rx>", &(output_settings_item("2") + "</rx>"));
    let fake = receiver_with_info_and_signal_answers(AVR_X_OUTPUT_SETTINGS_INFO, true, move |_| {
        Reply::Body(answer.clone().into_bytes())
    })
    .await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    assert!(avr.info().hdmi_output_over_http());
    assert!(
        avr.info()
            .queries
            .is_some_and(|queries| queries.output_settings)
    );
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    let state = avr.snapshot();
    assert_eq!(
        state.device().video_settings.hdmi_output,
        Some(HdmiOutput::Hdmi2)
    );
    assert_eq!(state.device().signal.video.input.as_deref(), Some("4K50"));
}

#[tokio::test]
async fn an_error_item_for_the_output_settings_keeps_the_signal() {
    let answer = appcommand0300_answer("").replace("</rx>", "<error>2</error></rx>");
    let fake = receiver_with_info_and_signal_answers(AVR_X_OUTPUT_SETTINGS_INFO, true, move |_| {
        Reply::Body(answer.clone().into_bytes())
    })
    .await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    let state = avr.snapshot();
    assert_eq!(state.device().video_settings.hdmi_output, None);
    assert_eq!(state.device().signal.video.input.as_deref(), Some("4K50"));
}

#[tokio::test]
async fn a_short_answer_gives_the_items_that_it_has() {
    let good = appcommand0300_answer("");
    // A busy receiver answers only the video item, with another resolution.
    let short =
        format!("<rx>{}</rx>", appcommand0300_item("GetVideoInfo")).replace("4K50", "1080p60");
    let fake = receiver_with_signal_answers(true, move |asked| {
        Reply::Body(if asked == 0 { &good } else { &short }.clone().into_bytes())
    })
    .await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    for _ in 0..2 {
        assert_eq!(
            avr.update_signal_and_settings().await.unwrap(),
            PageStatus::Read
        );
    }
    let state = avr.snapshot();
    let signal = &state.device().signal;
    assert_eq!(signal.video.input.as_deref(), Some("1080p60"));
    assert_eq!(signal.audio_sound.as_deref(), Some("Stereo"));
    assert_eq!(signal.channels.input.unwrap().to_string(), "2.0");
}

#[tokio::test]
async fn a_refusal_that_is_not_a_404_does_not_stop_the_asking() {
    let good = appcommand0300_answer("");
    let fake = receiver_with_signal_answers(true, move |asked| {
        if asked == 0 {
            Reply::Status(503)
        } else {
            Reply::Body(good.clone().into_bytes())
        }
    })
    .await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Refused(503)
    );
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    assert_eq!(audyssey_requests(&fake), 2);
}

#[tokio::test]
async fn a_receiver_with_status_pages_is_not_asked_for_audyssey() {
    let fake = old_receiver().await;
    let avr = connect(&fake, ReceiverType::Avr).await.unwrap();
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::NotFound
    );
    assert_eq!(audyssey_requests(&fake), 0);
}

#[tokio::test]
async fn an_older_receiver_with_appcommand_is_asked_for_audyssey() {
    let answer: &'static str = Box::leak(
        appcommand0300_answer("<param name=\"dynamiceq\" control=\"1\">1</param>").into_boxed_str(),
    );
    let fake = receiver_with_audyssey(Some(answer), true).await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    assert_eq!(avr.snapshot().device().dynamic_eq, Some(true));
}

/// The `AppCommand` requests for the update, and the number of commands in each.
fn update_sizes(fake: &Fake) -> Vec<usize> {
    fake.requests()
        .iter()
        .filter(|seen| seen.path == "/goform/AppCommand.xml")
        .map(|seen| {
            String::from_utf8_lossy(&seen.body)
                .matches("<cmd id=")
                .count()
        })
        .filter(|&count| count > 1)
        .collect()
}

#[tokio::test]
async fn an_update_without_the_tone_item_drops_tone_control() {
    // The receiver answers the update without an item for tone control.
    let fake = receiver_with_audyssey(None, false).await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    avr.update().await.unwrap();
    assert_eq!(update_sizes(&fake), [13, 12]);
    // It is not asked again.
    avr.update().await.unwrap();
    assert_eq!(update_sizes(&fake), [13, 12, 12]);
    assert_eq!(avr.snapshot().zone(Zone::Main).power, Some(Power::On));
}

/// A receiver that refuses a request with tone control.
async fn receiver_that_refuses_tone_control() -> Fake {
    receiver_with_info_that_refuses_tone_control(AVR_X_INFO).await
}

#[tokio::test]
async fn an_update_that_is_refused_with_tone_control_drops_it() {
    let fake = receiver_that_refuses_tone_control().await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert!(!avr.missing_sources().tone_control);
    avr.update().await.unwrap();
    avr.update().await.unwrap();
    assert_eq!(update_sizes(&fake), [13, 12, 12]);
    assert!(avr.missing_sources().tone_control);
    // A new connection with the stored sources does not ask it.
    let avr = local_builder()
        .known(avr.info().as_ref().clone())
        .missing(avr.missing_sources())
        .connect()
        .await
        .unwrap();
    avr.update().await.unwrap();
    assert_eq!(update_sizes(&fake), [13, 12, 12, 12]);
}

#[tokio::test]
async fn a_2016_receiver_keeps_asking_for_tone_control() {
    // All 2016 models have tone control, so a refusal is not a reason to drop it.
    let fake = receiver_that_refuses_tone_control().await;
    let avr = connect(&fake, ReceiverType::AvrX2016).await.unwrap();
    assert!(avr.update().await.unwrap_err().is_status());
    assert!(avr.update().await.unwrap_err().is_status());
    assert_eq!(update_sizes(&fake), [13, 13]);
}

#[tokio::test]
async fn a_receiver_that_lists_tone_control_keeps_asking_for_it() {
    let fake = receiver_with_info_that_refuses_tone_control(AVR_X_OUTPUT_SETTINGS_INFO).await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert!(avr.update().await.unwrap_err().is_status());
    assert!(avr.update().await.unwrap_err().is_status());
    assert_eq!(update_sizes(&fake), [13, 13]);
}

#[tokio::test]
async fn a_receiver_that_lists_no_tone_control_is_not_asked_for_it() {
    let fake = receiver_with_info_that_refuses_tone_control(AUDIO_INFO_ONLY_INFO).await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    avr.update().await.unwrap();
    assert_eq!(update_sizes(&fake), [12]);
}

#[tokio::test]
async fn only_the_listed_signal_queries_are_sent() {
    let answer = format!("<rx>{}</rx>", appcommand0300_item("GetAudioInfo"));
    let fake = receiver_with_info_and_signal_answers(AUDIO_INFO_ONLY_INFO, false, move |_| {
        Reply::Body(answer.clone().into_bytes())
    })
    .await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    let queries: ListedQueries = avr.info().queries.unwrap();
    assert!(queries.audio_info && !queries.video_info && !queries.tone_control);
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::Read
    );
    let bodies = appcommand0300_requests(&fake);
    assert_eq!(bodies.len(), 1);
    assert!(bodies[0].contains("GetAudioInfo"), "{}", bodies[0]);
    for query in [
        "GetAudyssey",
        "GetVideoInfo",
        "GetInputSignal",
        "GetActiveSpeaker",
    ] {
        assert!(!bodies[0].contains(query), "{query}");
    }
    assert_eq!(
        avr.snapshot().device().signal.audio_sound.as_deref(),
        Some("Stereo")
    );
}

#[tokio::test]
async fn a_receiver_that_lists_no_signal_query_is_not_asked() {
    const INFO: &[u8] = b"<Device_Info><CommApiVers>0300</CommApiVers>\
        <DeviceCapabilities><Setup><StatusInfo><Commands/></StatusInfo></Setup>\
        </DeviceCapabilities></Device_Info>";
    let fake = receiver_with_info_and_signal_answers(INFO, false, |_| Reply::Status(500)).await;
    let avr = connect(&fake, ReceiverType::AvrX).await.unwrap();
    assert_eq!(
        avr.update_signal_and_settings().await.unwrap(),
        PageStatus::NotFound
    );
    assert_eq!(appcommand0300_requests(&fake).len(), 0);
}

#[tokio::test]
async fn known_values_connect_without_a_request() {
    let fake = avr_x_receiver().await;
    let info = connect(&fake, ReceiverType::AvrX)
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    let before = fake.seen.lock().unwrap().len();
    let avr = local_builder().known(info.clone()).connect().await.unwrap();
    assert_eq!(fake.seen.lock().unwrap().len(), before);
    assert_eq!(*avr.info(), info);
    // The receiver gives the same values.
    assert_eq!(avr.verify().await.unwrap(), None);
}

#[tokio::test]
async fn a_hand_made_info_connects() {
    let mut info = Info::new("not used", ReceiverType::AvrX, ReceiverType::AvrX.port());
    info.set_zone_count(Some(2));
    info.friendly_name = "Made by hand".to_owned();
    let avr = local_builder().known(info.clone()).connect().await.unwrap();
    info.host = "127.0.0.1".to_owned();
    assert_eq!(*avr.info(), info);
    assert_eq!(avr.info().zones, [Zone::Main, Zone::Zone2]);
}

#[tokio::test]
async fn known_values_keep_the_firmware_and_the_absent_values() {
    let fake = avr_x_receiver().await;
    let mut info = connect(&fake, ReceiverType::AvrX)
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    info.absent = QuerySet::EMPTY.with(Query::AudioDelay);
    let avr = local_builder().known(info.clone()).connect().await.unwrap();
    assert!(!avr.info().offers(Query::AudioDelay));
    let firmware = avr.firmware();
    assert_eq!(firmware.description.as_deref(), Some("1.544.240"));
    assert_eq!(firmware.heos, None);
    // The description is not read again: the stored values stay.
    assert_eq!(avr.verify().await.unwrap(), None);
    // The builder value replaces the known one.
    let avr = local_builder()
        .known(info)
        .absent(QuerySet::EMPTY)
        .connect()
        .await
        .unwrap();
    assert!(avr.info().offers(Query::AudioDelay));
}

#[tokio::test]
async fn verify_logs_in_the_avr_span() {
    let (logs, _guard) = LogBuffer::capture("denon_marantz=debug");
    let fake = avr_x_receiver().await;
    let info = connect(&fake, ReceiverType::AvrX)
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    let avr = local_builder().known(info).connect().await.unwrap();
    let before = logs.line_count();
    avr.verify().await.unwrap();
    // The span of this `Avr`, not the one of the first connect.
    let span = logs.span_of("connected with known values", 0, "avr");
    assert_eq!(
        logs.span_of("identified avr-x receiver", before, "avr"),
        span
    );
    logs.assert_all_in(before, &[&span]);
}

#[tokio::test]
async fn verify_gives_the_values_that_changed() {
    let fake = avr_x_receiver().await;
    let info = connect(&fake, ReceiverType::AvrX)
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    let mut old = info.clone();
    old.friendly_name = "Old name".to_owned();
    old.quick_select_count = Some(9);
    old.reported_quick_selects = 6;
    old.set_zone_count(Some(1));
    old.host = "not used".to_owned();
    let avr = local_builder().known(old).connect().await.unwrap();
    // The host of the builder wins.
    assert_eq!(avr.info().host, "127.0.0.1");
    // The result has the set of `set_absent`.
    let absent = QuerySet::EMPTY.with(Query::AudioDelay);
    avr.set_absent(absent);
    let mut info = info;
    info.absent = absent;
    // The reported quick selects are kept.
    info.reported_quick_selects = 6;
    assert_eq!(avr.verify().await.unwrap(), Some(info));
}

#[tokio::test]
async fn verify_does_not_report_the_reported_quick_selects() {
    let fake = avr_x_receiver().await;
    let mut info = connect(&fake, ReceiverType::AvrX)
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    info.reported_quick_selects = 6;
    let avr = local_builder().known(info).connect().await.unwrap();
    assert_eq!(avr.verify().await.unwrap(), None);
}

#[tokio::test]
async fn verify_keeps_what_only_the_description_gives() {
    let fake = avr_x_receiver().await;
    let info = connect(&fake, ReceiverType::AvrX)
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    let mut known = info.clone();
    known.model_name = Some("Stored model".to_owned());
    known.serial_number = None;
    let avr = local_builder().known(known).connect().await.unwrap();
    assert_eq!(avr.verify().await.unwrap(), None);
}

#[tokio::test]
async fn verify_reports_a_receiver_that_does_not_answer() {
    let fake = avr_x_receiver().await;
    let mut info = connect(&fake, ReceiverType::AvrX)
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    // Nothing listens on this port.
    info.port = common::CLOSED_PORT;
    // The request limit is longer than the connect limit, so that a timeout
    // is known to be from the connect.
    let mut config = test_http_config();
    config.request_timeout = std::time::Duration::from_secs(3);
    let avr = local_builder()
        .http_config(config)
        .known(info)
        .connect()
        .await
        .unwrap();
    let error = avr.verify().await.unwrap_err();
    assert!(is_refused(&error) && error.is_not_sent(), "{error:?}");
}

#[tokio::test]
async fn verify_does_not_report_a_device_information_that_fails() {
    let fake = avr_x_receiver().await;
    let mut info = connect(&fake, ReceiverType::AvrX)
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    let failing = Fake::start(|_| Reply::Status(500)).await;
    info.port = failing.port;
    let avr = local_builder().known(info).connect().await.unwrap();
    assert!(matches!(avr.verify().await, Err(Error::NothingRead)));
}

#[cfg(feature = "serde")]
#[tokio::test]
async fn info_survives_serde() {
    let fake = avr_x_receiver_with_info(AVR_X_OUTPUT_SETTINGS_INFO).await;
    let mut info = connect(&fake, ReceiverType::AvrX)
        .await
        .unwrap()
        .info()
        .as_ref()
        .clone();
    assert!(info.queries.is_some());
    info.absent = QuerySet::EMPTY.with(Query::Subwoofer);
    info.web_interface_port = Some(denon_marantz_proto::WEB_INTERFACE_HTTPS_PORT);
    info.reported_quick_selects = 6;
    let text = serde_json::to_string(&info).unwrap();
    let back: Info = serde_json::from_str(&text).unwrap();
    // `host` and `absent` are not serialized.
    info.host.clear();
    info.absent = QuerySet::EMPTY;
    assert_eq!(back, info);
    // A stored value from a version with the field `hdmi_output_over_http`.
    let old = text.replacen('{', "{\"hdmi_output_over_http\":false,", 1);
    let back: Info = serde_json::from_str(&old).unwrap();
    assert_eq!(back, info);
    assert!(back.hdmi_output_over_http());
    // A stored value from a version without `firmware`,
    // `web_interface_port` and `reported_quick_selects`.
    let mut value: serde_json::Value = serde_json::from_str(&text).unwrap();
    let fields = value.as_object_mut().unwrap();
    assert!(fields.remove("firmware").is_some());
    assert!(fields.remove("web_interface_port").is_some());
    assert!(fields.remove("reported_quick_selects").is_some());
    assert!(!fields.contains_key("host"));
    assert!(!fields.contains_key("absent"));
    let back: Info = serde_json::from_value(value.clone()).unwrap();
    assert_eq!(info.firmware.as_deref(), Some("1.544.240"));
    let mut without = info;
    without.firmware = None;
    without.web_interface_port = None;
    without.reported_quick_selects = 0;
    assert_eq!(back, without);
    // A stored value from a version that serialized `host` and `absent`.
    let fields = value.as_object_mut().unwrap();
    fields.insert("host".into(), "10.0.0.1".into());
    fields.insert(
        "absent".into(),
        serde_json::to_value(QuerySet::EMPTY.with(Query::Subwoofer)).unwrap(),
    );
    let back: Info = serde_json::from_value(value).unwrap();
    assert_eq!(back, without);
}

#[cfg(feature = "serde")]
#[test]
fn missing_sources_survive_serde() {
    use denon_marantz::MissingSources;
    use denon_marantz_proto::{AUDIO_CHANNELS_PATH, VIDEO_SIGNAL_PATH};
    let missing = MissingSources {
        appcommand0300: true,
        web_interface_refused: true,
        web_pages: WebPages::of(VIDEO_SIGNAL_PATH),
        web_pages_failed: WebPages::of(AUDIO_CHANNELS_PATH),
        ..MissingSources::default()
    };
    let text = serde_json::to_string(&missing).unwrap();
    assert_eq!(
        text,
        r#"{"appcommand0300":true,"tone_control":false,"web_interface":false,"web_interface_refused":true,"web_pages":["/ajax/info/get_config?type=3"],"web_pages_failed":["/ajax/info/get_config?type=2"]}"#
    );
    let back: MissingSources = serde_json::from_str(&text).unwrap();
    assert_eq!(back, missing);
    // A stored value without some fields loads, with false or empty for
    // them. A path that the library does not read is ignored.
    let back: MissingSources =
        serde_json::from_str(r#"{"web_pages":["/ajax/info/get_config?type=3","/other"]}"#).unwrap();
    assert_eq!(
        back,
        MissingSources {
            web_pages: WebPages::of(VIDEO_SIGNAL_PATH),
            ..MissingSources::default()
        }
    );
    let back: MissingSources = serde_json::from_str("{}").unwrap();
    assert_eq!(back, MissingSources::default());
    // A field from a newer or an older version is ignored.
    let back: MissingSources = serde_json::from_str(r#"{"x":1,"video_page":true}"#).unwrap();
    assert_eq!(back, MissingSources::default());
}
