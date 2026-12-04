//! Checks XML parsing on answers that real receivers sent.
//!
//! `data/xml` has the answers. `data/appcommand_golden.tsv` and
//! `data/deviceinfo_golden.tsv` have the expected values.

#![allow(clippy::unwrap_used, reason = "test code")]

mod common;

use common::{read_bytes, read_data, unescape};

use std::collections::BTreeMap;

use denon_marantz_proto::appcommand::{self as ac, Definition, Response};
use denon_marantz_proto::telnet::{Message, state_queries};
use denon_marantz_proto::{
    AudioChannelsPage, BassSettings, Brand, DeviceDescription, DeviceFeature, DeviceInfo, Error,
    GeneralPage, GroupAvailability, HdmiOutput, InputAssignment, ListedQueries, ListedQuery,
    NowPlaying, Playback2Ch, SettingsGroup, SourceLevels, SourceNames, SpeakerTable,
    SpecGeneration, State, SystemSettings, TunerBand, TunerInfo, TunerPage, ValueRange,
    VideoMenuPage, VideoSignalPage, XlrAssign, Zone, is_old_model_page,
};

const DEFINITIONS: [(&str, Definition); 10] = [
    ("GetAllZoneMuteStatus", ac::GET_ALL_ZONE_MUTE_STATUS),
    ("GetAllZonePowerStatus", ac::GET_ALL_ZONE_POWER_STATUS),
    ("GetAllZoneSource", ac::GET_ALL_ZONE_SOURCE),
    ("GetAllZoneVolume", ac::GET_ALL_ZONE_VOLUME),
    ("GetAutoStandby", ac::GET_AUTO_STANDBY),
    ("GetDimmer", ac::GET_DIMMER),
    ("GetECO", ac::GET_ECO),
    ("GetSurroundModeStatus", ac::GET_SURROUND_MODE_STATUS),
    ("GetToneControl", ac::GET_TONE_CONTROL),
    ("GetAudyssey", ac::GET_AUDYSSEY),
];

type Values = Vec<(String, Option<String>)>;

#[test]
fn appcommand_answers_have_the_expected_values() {
    let golden = read_data("appcommand_golden.tsv");
    let mut files = Vec::new();
    let mut expected: BTreeMap<(String, usize, String, String), Values> = BTreeMap::new();
    for row in golden.lines() {
        let f: Vec<&str> = row.split('\t').collect();
        match f[0] {
            "F" => files.push((
                f[1].to_owned(),
                f[2].to_owned(),
                f.get(3).map(|n| n.parse::<usize>().unwrap()),
            )),
            "R" => expected
                .entry((
                    f[1].to_owned(),
                    f[2].parse().unwrap(),
                    f[3].to_owned(),
                    f[4].to_owned(),
                ))
                .or_default()
                .push((f[5].to_owned(), unescape(f[6]))),
            other => panic!("unknown row {other}"),
        }
    }

    let (mut ok_files, mut html_files, mut compared) = (0, 0, 0);
    for (name, kind, count) in &files {
        let body = read_bytes(&format!("xml/{name}"));
        match kind.as_str() {
            "html" => {
                assert_eq!(
                    Response::parse(&body, 0).unwrap_err(),
                    Error::HtmlResponse,
                    "{name}"
                );
                html_files += 1;
            }
            "ok" => {
                let count = count.unwrap();
                let response =
                    Response::parse(&body, count).unwrap_or_else(|e| panic!("{name}: {e}"));
                assert_eq!(response.items().count(), count, "{name}");
                for (i, item) in response.items().enumerate() {
                    for (dname, definition) in &DEFINITIONS {
                        for zone in Zone::ALL {
                            let mut got: Values = Vec::new();
                            definition.extract(&item, zone, &mut |field, value| {
                                got.push((format!("{field:?}"), value.map(str::to_owned)));
                            });
                            got.sort();
                            let key =
                                (name.clone(), i, (*dname).to_owned(), zone.name().to_owned());
                            let mut want = expected.remove(&key).unwrap_or_default();
                            want.sort();
                            // These commands give nothing for a blank value.
                            if !definition.blank_is_unknown {
                                want.retain(|(_, value)| value.is_some());
                            }
                            assert_eq!(got, want, "{name} item {i} {dname} {zone:?}");
                            compared += want.len();
                        }
                    }
                }
                ok_files += 1;
            }
            other => panic!("{name}: {other}"),
        }
    }
    assert!(
        expected.is_empty(),
        "golden rows without a Rust result: {}",
        expected.len()
    );
    assert!(
        ok_files > 80 && html_files > 30 && compared > 700,
        "{ok_files} {html_files} {compared}"
    );
}

#[test]
fn wrong_item_count_is_an_error() {
    let body = read_bytes("xml/AVC-X3700H-AppCommand-update-8080.xml");
    let count = Response::parse(&body, usize::MAX).unwrap_err();
    assert!(
        matches!(
            count,
            Error::UnexpectedItemCount {
                expected: usize::MAX,
                ..
            }
        ),
        "{count:?}"
    );
    assert!(Response::parse(&body, 0).is_err());
}

#[test]
fn output_settings_answer_has_the_hdmi_output() {
    let body = read_bytes("xml/AVC-A10H-AppCommand0300-outputsettings.xml");
    let response = Response::parse(&body, 1).unwrap();
    let mut values = Vec::new();
    response.extract(&[ac::GET_OUTPUT_SETTINGS], Zone::Main, |field, value| {
        values.push((field, value.map(str::to_owned)));
    });
    assert_eq!(values, [(ac::Field::HdmiOutput, Some("1".to_owned()))]);
}

#[test]
fn signal_answer_with_output_settings_has_all_items() {
    // The request had two `tx` elements, five commands and one. The receiver
    // answers all six in one `rx`.
    let body = read_bytes("xml/AVC-A10H-AppCommand0300-answer-output.xml");
    let definitions = [
        ac::GET_AUDYSSEY,
        ac::GET_VIDEO_INFO,
        ac::GET_AUDIO_INFO,
        ac::GET_INPUT_SIGNAL,
        ac::GET_ACTIVE_SPEAKER,
        ac::GET_OUTPUT_SETTINGS,
    ];
    let response = Response::parse(&body, definitions.len()).unwrap();
    let mut state = State::new(false);
    response.extract(&definitions, Zone::Main, |field, value| {
        state.apply_field(Zone::Main, field, value);
    });
    let device = state.device();
    assert_eq!(device.video_settings.hdmi_output, Some(HdmiOutput::Hdmi1));
    assert_eq!(device.signal.audio_sound.as_deref(), Some("AURO-3D"));
    assert_eq!(device.signal.video.input, None);
    assert_eq!(device.dynamic_eq, None);
}

#[test]
fn device_info_has_the_expected_values() {
    let golden = read_data("deviceinfo_golden.tsv");
    let (mut ok, mut html) = (0, 0);
    for row in golden.lines() {
        let f: Vec<&str> = row.split('\t').collect();
        let name = f[0];
        let body = read_bytes(&format!("xml/{name}"));
        if f[1] == "html" {
            assert_eq!(
                DeviceInfo::parse(&body).unwrap_err(),
                Error::HtmlResponse,
                "{name}"
            );
            assert!(is_old_model_page(&body), "{name}");
            html += 1;
            continue;
        }
        assert_eq!(f[1], "ok", "{name}");
        assert!(!is_old_model_page(&body), "{name}");
        let info = DeviceInfo::parse(&body).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(
            info.comm_api_version.as_deref(),
            unescape(f[2]).as_deref(),
            "{name}"
        );
        assert_eq!(
            info.model_name.as_deref(),
            unescape(f[3]).as_deref(),
            "{name}"
        );
        assert_eq!(
            info.device_zones.map(|z| z.to_string()),
            unescape(f[4]),
            "{name}"
        );
        assert_eq!(info.dirac_live, f[5] == "True", "{name}");
        assert_eq!(info.is_avr_x(), f[6] == "True", "{name}");
        assert_eq!(
            info.brand.map(Brand::name),
            Some(f[7]).filter(|brand| !brand.is_empty()),
            "{name}"
        );
        ok += 1;
    }
    assert!(ok > 15 && html > 3, "{ok} {html}");
}

#[test]
fn device_info_tells_the_tuner() {
    let bands = |bands: &[TunerBand]| TunerInfo::Present(bands.iter().copied().collect());
    let (am, fm, dab) = (TunerBand::Am, TunerBand::Fm, TunerBand::Dab);
    let cases = [
        // Older receivers describe the tuner and its bands.
        ("AVR-X1100W-Deviceinfo.xml", bands(&[am, fm])),
        ("AVR-X4000-Deviceinfo.xml", bands(&[fm])),
        ("AV7703-Deviceinfo-8080.xml", bands(&[am, fm])),
        ("M-RC610-Deviceinfo.xml", bands(&[fm, dab])),
        // `Control` 0: no tuner.
        ("M-CR510-Deviceinfo.xml", TunerInfo::Absent),
        ("DRA-N4-Deviceinfo.xml", TunerInfo::Absent),
        // Newer receivers only link the tuner source to it, also without a
        // tuner.
        ("AVC-A10H-Deviceinfo-8080.xml", TunerInfo::Unknown),
        ("AVC-X3700H-Deviceinfo-8080.xml", TunerInfo::Unknown),
        ("AVC-8500H-Deviceinfo-8080.xml", TunerInfo::Unknown),
    ];
    for (name, expected) in cases {
        let body = read_bytes(&format!("xml/{name}"));
        let info = DeviceInfo::parse(&body).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(info.tuner, expected, "{name}");
    }
}

#[test]
fn device_info_tells_the_quick_select_count() {
    let cases = [
        ("AVC-A10H-Deviceinfo-8080.xml", Some(4)),
        ("AV7703-Deviceinfo-8080.xml", Some(4)),
        ("AVR-X1100W-Deviceinfo.xml", Some(4)),
        // `Control` 0: no quick select.
        ("DRA-N4-Deviceinfo.xml", Some(0)),
        // The file does not say.
        ("NR1604-Deviceinfo.xml", None),
    ];
    for (name, expected) in cases {
        let body = read_bytes(&format!("xml/{name}"));
        let info = DeviceInfo::parse(&body).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(info.quick_select_count, expected, "{name}");
    }
}

#[test]
fn device_info_lists_the_queries() {
    let mut all = ListedQueries::default();
    all.tone_control = true;
    all.audyssey = true;
    all.video_info = true;
    all.audio_info = true;
    all.input_signal = true;
    all.active_speaker = true;
    all.output_settings = true;
    // Settings queries of 2016 and newer models.
    let mut x4300h = all;
    x4300h.restorer = true;
    x4300h.hdmi_setup = true;
    x4300h.graphic_eq = true;
    x4300h.surround_parameter = true;
    x4300h.audio_delay = true;
    x4300h.input_select = true;
    x4300h.zone_tone = true;
    x4300h.zone_channel_levels = true;
    x4300h.bass_sync = true;
    x4300h.sound_mode_category = true;
    let mut no_bass_sync = x4300h;
    no_bass_sync.bass_sync = false;
    let mut avc8500h = x4300h;
    avc8500h.dialog_enhancer = true;
    let mut x3700h = no_bass_sync;
    x3700h.bluetooth_transmitter = true;
    x3700h.speaker_preset = true;
    // Zone 2 only, with channel levels but no tone.
    let mut nr1609 = no_bass_sync;
    nr1609.zone_tone = false;
    let mut a10h = x4300h;
    a10h.bluetooth_transmitter = true;
    a10h.dialog_enhancer = true;
    a10h.speaker_preset = true;
    // Older models list version 1 of `GetSurroundParameter`, `GetHdmiSetup`
    // and `GetAudioDelay`, whose parameters are not known.
    let mut older = all;
    older.output_settings = false;
    older.restorer = true;
    older.graphic_eq = true;
    older.zone_tone = true;
    older.zone_channel_levels = true;
    older.sound_mode_category = true;
    let mut no_zone_tone = older;
    no_zone_tone.zone_tone = false;
    // A stereo receiver lists its tone control under the zone only.
    let mut stereo = ListedQueries::default();
    stereo.tone_control = true;
    stereo.audio_info = true;
    for (name, expected) in [
        ("AVC-A10H-Deviceinfo-8080.xml", Some(a10h)),
        ("AVR-X4300H-Deviceinfo-8080.xml", Some(x4300h)),
        ("SR6011-Deviceinfo.xml", Some(no_bass_sync)),
        ("SR6012-Deviceinfo-8080.xml", Some(no_bass_sync)),
        ("AV7703-Deviceinfo-8080.xml", Some(no_bass_sync)),
        ("AVC-8500H-Deviceinfo-8080.xml", Some(avc8500h)),
        ("AVC-X3700H-Deviceinfo-8080.xml", Some(x3700h)),
        ("NR1609-Deviceinfo-8080.xml", Some(nr1609)),
        ("AVR-X4100W-Deviceinfo.xml", Some(older)),
        ("AVR-X2100W-2-Deviceinfo.xml", Some(no_zone_tone)),
        ("DRA-N4-Deviceinfo.xml", Some(stereo)),
        // Has `DeviceCapabilities`, but no list of queries.
        ("AVR-X1100W-Deviceinfo.xml", None),
        ("AVR-X2000-Deviceinfo.xml", None),
        ("AVR-3313-Deviceinfo.xml", None),
    ] {
        let body = read_bytes(&format!("xml/{name}"));
        let info = DeviceInfo::parse(&body).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(info.queries, expected, "{name}");
    }
    assert!(all.lists(ListedQuery::VideoInfo));
    assert!(!stereo.lists(ListedQuery::VideoInfo));
    assert_eq!(
        ListedQuery::from_name("GetVideoInfo"),
        Some(ListedQuery::VideoInfo)
    );
    assert_eq!(ListedQuery::from_name("GetOther"), None);
    assert!(
        a10h.lists(ListedQuery::DialogEnhancer) && !older.lists(ListedQuery::SurroundParameter)
    );
}

#[test]
fn device_description_of_a_real_receiver() {
    let body = read_bytes("xml/AVR-X1600H-description.xml");
    let description = DeviceDescription::parse(&body).unwrap();
    assert_eq!(description.manufacturer, "Denon");
    assert_eq!(description.model_name.as_deref(), Some("Denon AVR-X1600H"));
    assert_eq!(
        description.friendly_name.as_deref(),
        Some("Denon AVR-X1600H")
    );
    assert_eq!(description.serial_number.as_deref(), Some("XXX"));
    assert_eq!(description.presentation_url, None);
    assert_eq!(description.brand(), Brand::Denon);
}

#[test]
fn tone_control_answers_when_it_is_off_and_on() {
    let values = |name: &str| {
        let body = read_bytes(&format!("xml/{name}"));
        let response = Response::parse(&body, 1).unwrap();
        let item = response.items().next().unwrap();
        let mut got: Values = Vec::new();
        ac::GET_TONE_CONTROL.extract(&item, Zone::Main, &mut |field, value| {
            got.push((format!("{field:?}"), value.map(str::to_owned)));
        });
        got
    };
    let get = |got: &Values, field: &str| {
        got.iter()
            .find(|(name, _)| name == field)
            .and_then(|(_, value)| value.clone())
    };
    let off = values("AVR-X1700H-AppCommand-tonecontrol-dormant.xml");
    assert_eq!(get(&off, "ToneControlStatus").as_deref(), Some("0"));
    assert_eq!(get(&off, "ToneControlAdjust"), None);
    assert_eq!(get(&off, "BassLevel"), None);
    let on = values("AVR-X1700H-AppCommand-tonecontrol-engaged.xml");
    assert_eq!(get(&on, "ToneControlStatus").as_deref(), Some("1"));
    assert_eq!(get(&on, "ToneControlAdjust").as_deref(), Some("1"));
    assert_eq!(get(&on, "BassLevel").as_deref(), Some("+4dB"));
    assert_eq!(get(&on, "TrebleLevel").as_deref(), Some("-4dB"));
}

/// The names of the files in `data/xml` that end with `suffix`.
fn fixtures(suffix: &str) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(common::data("xml"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().into_string().unwrap())
        .filter(|name| name.ends_with(suffix))
        .collect();
    names.sort();
    names
}

#[test]
fn now_playing_pages_of_all_receivers_are_read() {
    let (mut pages, mut playing, mut idle) = (0, 0, 0);
    for name in fixtures("formNetAudio_StatusXml.xml") {
        let body = read_bytes(&format!("xml/{name}"));
        let now = NowPlaying::parse_net_audio(&body).unwrap_or_else(|e| panic!("{name}: {e}"));
        match now.is_playing() {
            Some(true) => {
                assert!(now.title.is_some(), "{name}");
                playing += 1;
            }
            // A page without a first line is idle too.
            Some(false) | None => idle += 1,
        }
        pages += 1;
    }
    // Pages that show a menu, a list or nothing do not play anything.
    assert!(
        pages >= 22 && playing >= 6 && idle >= 10,
        "{pages} {playing} {idle}"
    );

    let mut hd_pages = 0;
    for name in fixtures("formTuner_HdXml.xml") {
        let body = read_bytes(&format!("xml/{name}"));
        NowPlaying::parse_hd_radio(&body).unwrap_or_else(|e| panic!("{name}: {e}"));
        hd_pages += 1;
    }
    assert!(hd_pages >= 14, "{hd_pages}");

    let mut tuned = 0;
    let names = fixtures("formTuner_TunerXml.xml");
    for name in &names {
        let body = read_bytes(&format!("xml/{name}"));
        let page = TunerPage::parse(&body).unwrap_or_else(|e| panic!("{name}: {e}"));
        tuned += usize::from(page.frequency.is_some());
    }
    // Only the page of a DAB receiver is tuned.
    assert!(names.len() >= 15 && tuned == 1, "{} {tuned}", names.len());
}

#[test]
fn device_info_lists_the_features() {
    use DeviceFeature as F;
    let features = |name: &str| {
        let body = read_bytes(&format!("xml/{name}"));
        DeviceInfo::parse(&body)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .features
    };
    let a10h = features("AVC-A10H-Deviceinfo-8080.xml").unwrap();
    for feature in [
        F::Imax,
        F::HighPassFilter,
        F::AuroMatic3dStrength,
        F::SurroundLevelCompensation,
        F::DiracLive,
        F::Zone3Setup,
        F::Dimmer,
        F::HdmiAudioOut,
        F::DynamicEq,
        F::AutoLipSync,
        F::SoundModeGenre,
    ] {
        assert!(a10h.has(feature), "{feature:?}");
    }
    for feature in [F::SubwooferMode, F::PictureMode] {
        assert!(!a10h.has(feature), "{feature:?}");
    }
    assert!(!a10h.allows("PSIMAXSWM ?"));
    assert!(!a10h.allows("PVCN ?"));
    assert!(a10h.allows("TFAN?"));
    assert!(a10h.allows("PSIMAXHPF ?"));
    assert!(a10h.allows("CV?"));
    assert!(a10h.allows("SSQS ?"));
    assert!(a10h.allows("XYZ ?"));
    // Checked on the receiver: none of these gets an answer.
    let skipped: Vec<_> = state_queries(Brand::Denon)
        .filter(|query| !a10h.allows(query))
        .collect();
    assert_eq!(
        skipped,
        [
            "PSIMAXSWM ?",
            "VSASP ?",
            "VSSC ?",
            "PSDIL ?",
            "PV?",
            "PVCN ?",
            "PVBR ?",
            "PVST ?",
            "PVDNR ?",
            "PVENH ?"
        ]
    );

    let x4300h = features("AVR-X4300H-Deviceinfo-8080.xml").unwrap();
    for feature in [F::SubwooferMode, F::PictureMode, F::Zone3Setup] {
        assert!(x4300h.has(feature), "{feature:?}");
    }
    assert!(
        !features("AVC-X3700H-Deviceinfo-8080.xml")
            .unwrap()
            .has(F::Zone3Setup)
    );
    // Files of about 2015 and older list only a few features.
    for name in [
        "AVR-X4100W-Deviceinfo.xml",
        "AVR-X2100W-2-Deviceinfo.xml",
        "DRA-N4-Deviceinfo.xml",
        "AVR-X1100W-Deviceinfo.xml",
        "AVR-X2000-Deviceinfo.xml",
        "AVR-3313-Deviceinfo.xml",
        "AVR-X4000-Deviceinfo.xml",
    ] {
        assert_eq!(features(name), None, "{name}");
    }
    for name in ["SR6011-Deviceinfo.xml", "NR1609-Deviceinfo-8080.xml"] {
        assert!(features(name).is_some(), "{name}");
    }
}

#[test]
fn marantz_0300_follows_the_specs_of_2014_to_2016() {
    let body = read_bytes("xml/SR6011-Deviceinfo.xml");
    let info = DeviceInfo::parse(&body).unwrap();
    assert_eq!(info.brand, Some(Brand::Marantz));
    assert_eq!(
        SpecGeneration::of(info.comm_api_version.as_deref(), Brand::Marantz),
        SpecGeneration::Marantz2015
    );
}

#[test]
fn device_info_lists_the_ranges() {
    let ranges = |name: &str| {
        let body = read_bytes(&format!("xml/{name}"));
        DeviceInfo::parse(&body)
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .ranges
    };
    let range = |min_tenths, max_tenths, step_tenths| {
        Some(ValueRange {
            min_tenths,
            max_tenths,
            step_tenths,
        })
    };
    let a10h = ranges("AVC-A10H-Deviceinfo-8080.xml");
    assert_eq!(a10h.auro_matic_strength, range(0, 150, Some(10)));
    assert_eq!(a10h.bass_sync, range(0, 160, Some(10)));
    assert_eq!(a10h.lfe, range(-100, 0, Some(10)));
    assert_eq!(a10h.lfe_external_input, range(0, 150, Some(50)));
    assert_eq!(a10h.eq_adjust_db, range(-200, 60, Some(5)));
    assert_eq!(a10h.delay_time, range(0, 3000, None));
    assert_eq!(a10h.audio_delay, range(0, 5000, Some(10)));
    assert_eq!(a10h.containment_amount, range(10, 70, Some(10)));
    assert_eq!(a10h.dialog_control, range(0, 60, Some(10)));
    assert_eq!(a10h.effect_level, range(10, 150, Some(10)));
    for zone in Zone::ALL {
        assert_eq!(a10h.zone(zone).volume, range(0, 980, Some(5)), "{zone:?}");
    }
    assert_eq!(a10h.zone(Zone::Main).bass, None);
    assert_eq!(a10h.zone(Zone::Zone2).bass, range(-100, 100, Some(10)));
    assert_eq!(
        a10h.zone(Zone::Zone3).right_level,
        range(-120, 120, Some(10))
    );

    assert_eq!(
        ranges("AVR-X4300H-Deviceinfo-8080.xml").auro_matic_strength,
        range(10, 160, Some(10))
    );
    let x4100w = ranges("AVR-X4100W-Deviceinfo.xml");
    assert_eq!(
        x4100w.zone(Zone::Zone2).treble.map(|r| r.max_tenths),
        Some(140)
    );
    assert_eq!(x4100w.audio_delay.map(|r| r.max_tenths), Some(2000));
    let old = ranges("AVR-X2000-Deviceinfo.xml");
    assert_eq!(old.auro_matic_strength, None);
    assert_eq!(old.zone(Zone::Zone2).bass, None);

    for name in fixtures(".xml") {
        let body = read_bytes(&format!("xml/{name}"));
        // Some captured files are HTML pages of old receivers.
        let Ok(info) = DeviceInfo::parse(&body) else {
            continue;
        };
        for range in info.ranges.all() {
            assert!(range.min_tenths <= range.max_tenths, "{name}: {range:?}");
            assert_ne!(range.step_tenths, Some(0), "{name}: {range:?}");
        }
    }
    // 10 sound ranges, 3 volumes and 4 levels of zone 2 and of zone 3.
    assert_eq!(a10h.all().count(), 21);
}

/// Our own settings requests for the AVC-A10H fit the answers that the
/// receiver gave to them: a full one, and a short one from a busy receiver.
/// Each answered parameter was asked for. The requests were made without
/// the features, so the IMAX subwoofer mode is in them.
#[test]
fn own_settings_requests_fit_the_receiver_answers() {
    let body = read_bytes("xml/AVC-A10H-Deviceinfo-8080.xml");
    let listed = DeviceInfo::parse(&body).unwrap().queries.unwrap();
    for (part, count, line_of_each, answers) in [
        (
            ac::SettingsPart::Fast,
            10,
            "Z2PSBAS 50",
            &[
                ("AVC-A10H-AppCommand0300-settings-own-fast.xml", 10),
                ("AVC-A10H-AppCommand0300-settings-own-fast-short.xml", 6),
            ][..],
        ),
        (
            ac::SettingsPart::Slow,
            4,
            "PSDELAY 267",
            &[("AVC-A10H-AppCommand0300-settings-own-slow.xml", 4)][..],
        ),
    ] {
        let mut request = Vec::new();
        assert_eq!(
            ac::write_settings_request(&listed, Brand::Denon, 3, None, part, &mut request).unwrap(),
            count
        );
        let request = String::from_utf8(request).unwrap();
        for &(name, items) in answers {
            let answer = read_bytes(&format!("xml/{name}"));
            let response =
                Response::parse_at_most(&answer, count).unwrap_or_else(|e| panic!("{name}: {e}"));
            assert_eq!(response.items().count(), items, "{name}");
            for item in response.items() {
                item.params(|param, _, _| {
                    let asked = format!("<param name=\"{param}\" />");
                    assert!(request.contains(&asked), "{name}: {param}");
                });
            }
            let mut lines = Vec::new();
            ac::settings_lines(&response, Brand::Denon, |line, _| {
                lines.push(line.to_owned());
            });
            let mut state = State::new(false);
            for line in &lines {
                let message = Message::parse(line).unwrap_or_else(|| panic!("{name}: {line}"));
                assert!(state.apply_message(&message).is_some(), "{name}: {line}");
            }
            assert!(lines.iter().any(|line| line == line_of_each), "{name}");
        }
    }
}

/// The Marantz receivers call the restorer M-DAX. Their settings requests
/// ask for it once, and its answer gives an MDAX event. Parameters without
/// a Marantz query are not asked.
#[test]
fn marantz_settings_requests_ask_for_mdax() {
    let answer = br#"<?xml version="1.0" encoding="utf-8" ?>
<rx>
<cmd><name>GetRestorerMode</name><list>
<param name="mode" control="1">3</param>
</list></cmd>
</rx>"#;
    for name in [
        "SR6011-Deviceinfo.xml",
        "SR6012-Deviceinfo-8080.xml",
        "AV7703-Deviceinfo-8080.xml",
        "NR1609-Deviceinfo-8080.xml",
    ] {
        let body = read_bytes(&format!("xml/{name}"));
        let info = DeviceInfo::parse(&body).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(info.brand, Some(Brand::Marantz), "{name}");
        let listed = info.queries.unwrap();
        let request = |part| {
            let mut out = Vec::new();
            ac::write_settings_request(&listed, Brand::Marantz, 3, info.features, part, &mut out)
                .unwrap();
            String::from_utf8(out).unwrap()
        };
        let slow = request(ac::SettingsPart::Slow);
        assert_eq!(
            slow.matches("<name>GetRestorerMode</name>").count(),
            1,
            "{name}: {slow}"
        );
        let fast = request(ac::SettingsPart::Fast);
        assert!(fast.contains("\"cinemaeq\""), "{name}: {fast}");
        for param in ["delaytime", "effectlev", "roomsize"] {
            assert!(!fast.contains(&format!("\"{param}\"")), "{name}: {param}");
        }
    }
    let response = Response::parse_at_most(answer, 1).unwrap();
    let mut lines = Vec::new();
    ac::settings_lines(&response, Brand::Marantz, |line, _| {
        lines.push(line.to_owned());
    });
    assert_eq!(lines, ["PSMDAX HI"]);
}

#[test]
fn zone_names_and_the_friendly_name_are_read() {
    let body = b"<rx>
<cmd><zone1>Living room</zone1><zone2>Kitchen</zone2><zone3></zone3></cmd>
<cmd><friendlyname>Receiver</friendlyname></cmd>
</rx>";
    let definitions = [ac::GET_ZONE_NAME, ac::GET_FRIENDLY_NAME];
    let response = Response::parse(body, definitions.len()).unwrap();
    let read = |zone| {
        let mut values = Vec::new();
        response.extract(&definitions, zone, |field, value| {
            values.push((field, value.map(str::to_owned)));
        });
        values
    };
    let name = |text: &str| Some(text.to_owned());
    assert_eq!(
        read(Zone::Main),
        [
            (ac::Field::ZoneName, name("Living room")),
            (ac::Field::FriendlyName, name("Receiver")),
        ]
    );
    assert_eq!(read(Zone::Zone2)[0], (ac::Field::ZoneName, name("Kitchen")));
    assert_eq!(read(Zone::Zone3)[0], (ac::Field::ZoneName, None));
}

type PageParser = (&'static str, Box<dyn Fn(&[u8]) -> bool>);

fn page<T>(root: &'static str, parse: impl Fn(&[u8]) -> Result<T, Error> + 'static) -> PageParser {
    (root, Box::new(move |body| parse(body).is_ok()))
}

/// The parsers of the pages of the web interface, each with the name of the
/// root element of its page.
fn page_parsers() -> Vec<PageParser> {
    let mut parsers = vec![
        page("Distances", SpeakerTable::parse_distances),
        page("Crossovers", SpeakerTable::parse_crossovers),
        page("ChannelLevel", SpeakerTable::parse_channel_levels),
        page("Bass", BassSettings::parse),
        page("Playback2Ch", Playback2Ch::parse),
        page("SwXLROutputAssign", XlrAssign::parse),
        page("SourceLevels", SourceLevels::parse),
        page("InputAssign", InputAssignment::parse),
        page("SourceRename", SourceNames::parse),
        page("Video", VideoSignalPage::parse),
        page("Audio", AudioChannelsPage::parse),
        page("AdvancedMenu", SystemSettings::parse),
        page("item", NowPlaying::parse_net_audio),
        page("item", NowPlaying::parse_hd_radio),
    ];
    // The three trigger pages have the same root.
    let general = ["Language", "Firmware", "UsageData", "TriggerOut"];
    for (index, general_page) in GeneralPage::ALL.into_iter().enumerate() {
        let root = general[index.min(general.len() - 1)];
        parsers.push(page(root, move |body| general_page.parse(body)));
    }
    let video = [
        "OnScreenDisplay",
        "TVFormat",
        "HDCPSetup",
        "ScreenSaver",
        "HDMIScaler",
        "FourKEightKSignalFormatPerInput",
    ];
    for (video_page, root) in VideoMenuPage::ALL.into_iter().zip(video) {
        parsers.push(page(root, move |body| video_page.parse(body)));
    }
    for group in SettingsGroup::ALL {
        parsers.push(page("listSetupMenu", move |body| {
            GroupAvailability::parse(group, body)
        }));
    }
    parsers
}

#[test]
fn a_page_without_content_or_of_another_kind_is_refused() {
    // Such a page must not replace what the state has.
    for (root, parses) in page_parsers() {
        assert!(!parses(b"<Error/>"), "{root}: a document of another kind");
        let bare = format!("<{root}/>");
        assert!(!parses(bare.as_bytes()), "{root}: only the root");
        let empty = format!("<{root}></{root}>");
        assert!(!parses(empty.as_bytes()), "{root}: an empty root");
    }
}
