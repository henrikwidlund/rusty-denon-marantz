//! Checks the values that `State` takes from `AppCommand` answers and status
//! pages. The text is from answers that real receivers sent. The expected
//! values are in `data/state_golden.tsv`.

#![allow(clippy::unwrap_used, reason = "test code")]

mod common;

use common::{read_bytes, read_data, unescape};

use denon_marantz_proto::appcommand::Field;
use denon_marantz_proto::{Source, State, Zone};

fn field(name: &str) -> Field {
    match name {
        "Muted" => Field::Muted,
        "Power" => Field::Power,
        "InputFunc" => Field::InputFunc,
        "Volume" => Field::Volume,
        "MaxVolume" => Field::MaxVolume,
        "AutoStandby" => Field::AutoStandby,
        "SoundModeRaw" => Field::SoundModeRaw,
        "Dimmer" => Field::Dimmer,
        "EcoMode" => Field::EcoMode,
        other => panic!("unknown field {other}"),
    }
}

/// The value in `State` as text, like the expected value.
fn rendered(state: &State, name: &str) -> Option<String> {
    let zone = state.zone(Zone::Main);
    match name {
        "Muted" => zone
            .muted
            .map(|m| if m { "True" } else { "False" }.to_owned()),
        "Power" => zone.power.map(|p| p.code().to_owned()),
        "InputFunc" => zone.source.as_ref().map(ToString::to_string),
        "Volume" => zone.volume.map(|v| v.db().to_string()),
        "MaxVolume" => zone.max_volume.map(|v| v.db().to_string()),
        "AutoStandby" => zone.auto_standby.map(|v| v.label().to_owned()),
        "SoundModeRaw" => zone.sound_mode.clone(),
        "Dimmer" => state.device().dimmer.map(|v| v.label().to_owned()),
        "EcoMode" => state.device().eco_mode.map(|v| v.label().to_owned()),
        other => panic!("unknown field {other}"),
    }
}

/// Numbers are compared as numbers, because `-80.0` and `-80` are the same.
fn same(name: &str, actual: Option<&str>, expected: Option<&str>) -> bool {
    if matches!(name, "Volume" | "MaxVolume") {
        let number = |text: Option<&str>| text.map(|t| t.parse::<f64>().unwrap());
        return number(actual) == number(expected);
    }
    actual == expected
}

#[test]
fn answer_values_have_the_expected_state() {
    let golden = read_data("state_golden.tsv");
    let mut rows = 0;
    for row in golden.lines() {
        let f: Vec<&str> = row.split('\t').collect();
        let (name, raw, expected_text) = (f[0], unescape(f[1]), f[2]);
        let expected = unescape(expected_text).filter(|_| expected_text != "<error>");

        let mut state = State::new(false);
        state.apply_field(Zone::Main, field(name), raw.as_deref());
        let actual = rendered(&state, name);

        // Some receivers send text that is not a power state, for example the
        // name of a zone. State knows only the three power values, accepts
        // lower case, and treats other text as unknown.
        // Sound modes are kept in upper case, whatever the receiver sent.
        let expected = if name == "SoundModeRaw" {
            expected.map(|text| text.to_ascii_uppercase())
        } else {
            expected
        };
        let expected = if name == "Power" {
            expected
                .map(|text| text.to_ascii_uppercase())
                .filter(|text| matches!(text.as_str(), "ON" | "OFF" | "STANDBY"))
        } else {
            expected
        };
        // The same for the mute: only `on` and `off` are values.
        let expected = if name == "Muted"
            && !raw
                .as_deref()
                .is_some_and(|text| ["on", "off"].iter().any(|v| text.eq_ignore_ascii_case(v)))
        {
            None
        } else {
            expected
        };
        assert!(
            same(name, actual.as_deref(), expected.as_deref()),
            "{name} {raw:?}: got {actual:?}, expected {expected:?}"
        );
        rows += 1;
    }
    assert!(rows > 50, "{rows}");
}

#[test]
fn the_source_lists_of_a_real_answer_leave_out_the_main_source() {
    use denon_marantz_proto::appcommand::Response;

    // The AVC-A10H lists `SOURCE` in `GetRenameSource` and
    // `GetDeletedSource`.
    let body = read_bytes("xml/AVC-A10H-AppCommand-update-8080.xml");
    let response = Response::parse(&body, 11).unwrap();
    let mut state = State::new(false);
    let mut entries = 0;
    for item in response.items() {
        item.renamed_sources(|name, rename| {
            entries += 1;
            state.apply_renamed_source(name, rename);
        });
        item.source_use(|name, value| {
            entries += 1;
            state.apply_source_use(name, value);
        });
    }
    let sources = state.device().sources.as_slice();
    assert!(entries > 2 && !sources.is_empty(), "{entries}");
    assert!(
        sources
            .iter()
            .all(|info| info.source != Source::MainSource && info.shown_name() != "Source"),
        "{sources:?}"
    );
}

#[test]
fn real_update_answer_fills_the_state() {
    use denon_marantz_proto::appcommand::{self as ac, Response};
    use denon_marantz_proto::{AutoStandby, DimmerMode, EcoMode, Power};

    let body = read_bytes("xml/AVC-X3700H-AppCommand-update-8080.xml");
    // The first five commands of this answer, as the receiver was asked.
    let commands = [
        ac::GET_ALL_ZONE_POWER_STATUS,
        ac::GET_AUTO_STANDBY,
        ac::GET_DIMMER,
        ac::GET_ECO,
        ac::GET_ALL_ZONE_SOURCE,
    ];
    let response = Response::parse(&body, 11).unwrap();
    let mut state = State::new(false);
    for zone in Zone::ALL {
        response.extract(&commands, zone, |field, value| {
            state.apply_field(zone, field, value);
        });
    }
    assert_eq!(state.zone(Zone::Main).power, Some(Power::Off));
    assert_eq!(
        state.zone(Zone::Main).auto_standby,
        Some(AutoStandby::Minutes60)
    );
    assert_eq!(state.zone(Zone::Zone2).auto_standby, Some(AutoStandby::Off));
    assert_eq!(state.zone(Zone::Main).source, Some(Source::MediaPlayer));
    assert_eq!(state.zone(Zone::Zone2).source, Some(Source::MainSource));
    assert_eq!(state.device().dimmer, Some(DimmerMode::Off));
    assert_eq!(state.device().eco_mode, Some(EcoMode::Auto));
}
