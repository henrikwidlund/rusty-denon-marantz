//! Text lines straight into the parser and the state. Names, levels and the
//! quick select must stay in their documented ranges. A source is never empty
//! and has no spaces at the end. A Dirac slot name or kind is never blank and
//! has no spaces at the ends. A tuner frequency is never zero. Each toggle
//! that gives a command writes one line, and the command applied with
//! `State::apply_command` switches it. A line of zone 2 or zone 3 changes no
//! value of the receiver.
//! Lines that start with `@` stand for HTTP values, so that telnet and HTTP
//! source names mix: `@1Name` is the source name of zone 1 to 3 from an
//! `AppCommand` answer, and `@RName=New` is a new name of a source. `@RName`
//! without `=` clears the name.
#![no_main]

mod checks;

use denon_marantz_proto::appcommand::Field;
use denon_marantz_proto::telnet::{EventZone, Message};
use denon_marantz_proto::{
    Brand, ChannelLevel, MAX_QUICK_SELECT, MAX_TUNER_PRESET, State, Toggle, ToneLevel, Zone,
};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let Some((&first, rest)) = data.split_first() else {
        return;
    };
    let text = String::from_utf8_lossy(rest);
    let mut state = State::new(first & 1 != 0);
    for line in text.split(['\r', '\n']) {
        if let Some(http) = line.strip_prefix('@') {
            apply_http(&mut state, http);
        } else if let Some(message) = Message::parse(line) {
            if matches!(message.zone, EventZone::Zone2 | EventZone::Zone3) {
                let device = state.device().clone();
                state.apply_message(&message);
                assert_eq!(state.device(), &device, "{line:?}");
            } else {
                state.apply_message(&message);
            }
        }
    }
    // The state must stay usable: read it back.
    let _ = state.clone();
    let _ = state.main_playing_kind();
    let signal = &state.device().signal;
    let _ = signal.effective_pixel_depth();
    let _ = signal.video_color().input.map(|color| color.to_string());
    check_ranges(&state);
    checks::check_sources(&state);
    check_toggles(&state);
});

/// Asserts that each toggle that gives a command writes one line, and that
/// applying its command twice gives the first command again.
fn check_toggles(state: &State) {
    let mut out = String::new();
    for &toggle in Toggle::ALL {
        if let Some(command) = toggle.command(state) {
            out.clear();
            command
                .write_line(Brand::Denon, toggle.zone(), &mut out)
                .unwrap();
            assert_eq!(out.matches(['\r', '\n']).count(), 1, "{out:?}");
            // The command, applied as an answer, switches the toggle, and
            // two switches give the first command again.
            let mut applied = state.clone();
            let zone = toggle.zone();
            let first = applied.apply_command(Brand::Denon, zone, &command);
            assert!(first.is_some(), "{toggle:?}");
            let back = toggle.command(&applied).unwrap();
            let second = applied.apply_command(Brand::Denon, zone, &back);
            assert!(second.is_some(), "{toggle:?}");
            assert_eq!(toggle.command(&applied), Some(command), "{toggle:?}");
        }
    }
}

/// Applies a line that stands for an HTTP value, see the top of the file.
fn apply_http(state: &mut State, line: &str) {
    let mut chars = line.chars();
    let zone = match chars.next() {
        Some('1') => Zone::Main,
        Some('2') => Zone::Zone2,
        Some('3') => Zone::Zone3,
        Some('R') => {
            let (name, rename) = chars
                .as_str()
                .split_once('=')
                .unwrap_or((chars.as_str(), ""));
            let _ = state.apply_renamed_source(name, Some(rename));
            return;
        }
        _ => return,
    };
    let _ = state.apply_field(zone, Field::InputFunc, Some(chars.as_str()));
}

fn check_level(level: ChannelLevel) {
    let range = ChannelLevel::MIN.db()..=ChannelLevel::MAX.db();
    assert!(range.contains(&level.db()), "{level:?}");
}

fn check_ranges(state: &State) {
    let device = state.device();
    assert!(device.bluetooth_level.is_none() || device.bluetooth_level_db().is_some());
    // A name that is missing or empty is `None`.
    assert!(device.quick_select_names.len() <= usize::from(MAX_QUICK_SELECT));
    for names in [&device.quick_select_names, &device.network_preset_names] {
        assert!(names.iter().flatten().all(|name| !name.is_empty()));
    }
    let tuner = &device.tuner;
    assert!(tuner.presets.len() <= usize::from(MAX_TUNER_PRESET));
    for name in tuner
        .presets
        .iter()
        .flatten()
        .filter_map(|preset| preset.name.as_deref())
    {
        assert!(!name.is_empty() && name.trim() == name, "{name:?}");
    }
    let presets = tuner
        .presets
        .iter()
        .flatten()
        .filter_map(|preset| preset.frequency);
    for frequency in tuner
        .frequency
        .into_iter()
        .chain(tuner.hd.frequency)
        .chain(presets)
    {
        assert!(frequency.hundredths() > 0);
    }
    for slot in &device.dirac_slots {
        for text in slot.name.iter().chain(&slot.kind) {
            assert!(!text.is_empty() && text.trim() == text, "{text:?}");
        }
    }
    let sound = &device.sound_settings;
    device
        .speaker_levels
        .iter()
        .chain(&device.channel_volumes)
        .map(|(_, level)| *level)
        .chain(sound.subwoofer_levels.into_iter().flatten())
        .chain(sound.center_level)
        .chain(sound.tactile_level)
        .chain(sound.tactile_channel_level)
        .for_each(check_level);
    for zone in [Zone::Main, Zone::Zone2, Zone::Zone3] {
        let zone = state.zone(zone);
        assert!(zone.quick_select.is_none_or(|n| n <= MAX_QUICK_SELECT));
        zone.left_level
            .into_iter()
            .chain(zone.right_level)
            .for_each(check_level);
        for tone in zone.bass.into_iter().chain(zone.treble) {
            assert!((ToneLevel::MIN..=ToneLevel::MAX).contains(&tone));
        }
    }
}
