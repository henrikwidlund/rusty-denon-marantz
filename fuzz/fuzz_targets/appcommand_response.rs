//! XML answers of the `AppCommand` endpoints. A source is never empty and has
//! no spaces at the end. An answer gives no bass or treble to zone 2 and
//! zone 3.
#![no_main]

mod checks;

use denon_marantz_proto::appcommand::{
    GET_ACTIVE_SPEAKER, GET_ALL_ZONE_MUTE_STATUS, GET_ALL_ZONE_POWER_STATUS, GET_ALL_ZONE_SOURCE,
    GET_ALL_ZONE_VOLUME, GET_AUDIO_INFO, GET_AUDYSSEY, GET_AUTO_STANDBY, GET_DELETED_SOURCE,
    GET_DIMMER, GET_ECO, GET_FRIENDLY_NAME, GET_INPUT_SIGNAL, GET_OUTPUT_SETTINGS,
    GET_RENAME_SOURCE, GET_SURROUND_MODE_STATUS, GET_TONE_CONTROL, GET_VIDEO_INFO, GET_ZONE_NAME,
    Response, settings_lines,
};
use denon_marantz_proto::telnet::Message;
use denon_marantz_proto::{Brand, ChannelLayout, State, Zone};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let [count, start, body @ ..] = data else {
        return;
    };
    // The first 11 commands are in the order of the update answers in the
    // test data. The seed inputs of `scripts/fuzz-seeds.sh` use the places
    // in this list.
    let all = [
        GET_ALL_ZONE_POWER_STATUS,
        GET_AUTO_STANDBY,
        GET_DIMMER,
        GET_ECO,
        GET_ALL_ZONE_SOURCE,
        GET_RENAME_SOURCE,
        GET_DELETED_SOURCE,
        GET_SURROUND_MODE_STATUS,
        GET_TONE_CONTROL,
        GET_ALL_ZONE_VOLUME,
        GET_ALL_ZONE_MUTE_STATUS,
        GET_ZONE_NAME,
        GET_FRIENDLY_NAME,
        GET_AUDYSSEY,
        GET_VIDEO_INFO,
        GET_AUDIO_INFO,
        GET_INPUT_SIGNAL,
        GET_ACTIVE_SPEAKER,
        GET_OUTPUT_SETTINGS,
    ];
    // The second byte sets the first command of the request. The first byte
    // sets how many commands the request has.
    let definitions = &all[usize::from(*start) % all.len()..];
    let expected = usize::from(*count) % (definitions.len() + 1);
    if let Ok(response) = Response::parse_at_most(body, expected) {
        for (index, item) in response.matched(&definitions[..expected]) {
            assert!(index < expected);
            // An item with a name gets a command with that name, or a
            // command with no name.
            if let (Some(asked), Some(name)) = (definitions[index].cmd.name, item.name()) {
                assert_eq!(asked, name);
            }
        }
        // Each settings line must parse as a telnet event. Its query must
        // exist for the brand. Applying it must not panic.
        for brand in [Brand::Denon, Brand::Marantz] {
            let mut state = State::new(false);
            settings_lines(&response, brand, |line, query| {
                assert!(query.text(brand).is_some(), "{line}");
                let message = Message::parse(line).expect("settings line is an event");
                let _ = state.apply_message(&message);
            });
            checks::check_sources(&state);
        }
    }
    let Ok(response) = Response::parse(body, expected) else {
        return;
    };
    let mut state = State::new(false);
    // The zone fields come before the source names, so that the names search
    // the sources of the zones again.
    for zone in Zone::ALL {
        response.extract(&definitions[..expected], zone, |field, value| {
            state.apply_field(zone, field, value);
        });
    }
    for zone in [Zone::Zone2, Zone::Zone3] {
        let zone = state.zone(zone);
        assert!(zone.bass.is_none() && zone.treble.is_none());
    }
    for item in response.items() {
        let _ = item.is_error();
        let _ = item.error_code();
        item.renamed_sources(|name, rename| {
            state.apply_renamed_source(name, rename);
        });
        item.source_use(|name, value| {
            state.apply_source_use(name, value);
        });
        let _ = state.apply_channel_grid(true, ChannelLayout::from_appcommand(&item));
        item.params(|name, control, text| {
            let _ = (name.len(), control, text.len());
        });
    }
    checks::check_sources(&state);
});
