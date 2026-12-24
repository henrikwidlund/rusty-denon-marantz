//! Commands with text from a caller: the line must have one end only and is
//! never longer than `MAX_LINE_LEN`. A source select of the main zone never
//! writes `SISOURCE`. The settings parts and the query and spec lookups of
//! each line must not panic. The sound mode rule for the text as a sound mode
//! must not panic. The speaker questions and the main zone questions must not
//! panic for the text. A source read from the text must have the text as a
//! name. Each command gives the same answers to the speaker questions and the
//! main zone questions as its line.
#![no_main]

use denon_marantz_proto::appcommand::settings_parts_of_command;
use denon_marantz_proto::telnet::{
    Command, MAX_LINE_LEN, Query, changes_speaker_setting, query_for_command, selects_dirac_slot,
    selects_main_source, selects_speaker_preset, turns_main_zone_on,
};
use denon_marantz_proto::{Brand, SoundModeUse, Source, Zone, spec_feature_of_line};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|text: &str| {
    for brand in [Brand::Denon, Brand::Marantz] {
        let _ = settings_parts_of_command(text, brand);
    }
    let _ = query_for_command(text);
    let _ = spec_feature_of_line(text);
    let _ = changes_speaker_setting(text);
    let _ = selects_speaker_preset(text);
    let _ = selects_dirac_slot(text);
    let _ = turns_main_zone_on(text);
    let _ = selects_main_source(text);
    let used = SoundModeUse::of(Some(text));
    for query in Query::ALL {
        let _ = used.answers(*query);
    }
    let found = Source::from_name(text);
    if let Some(source) = &found {
        assert!(source.has_name(text), "{source:?}");
    }
    let source = Source::Other(text.into());
    let mut commands = vec![
        Command::SelectSource(&source),
        Command::SelectSoundMode(text),
        Command::VideoSelectSource(&source),
        Command::RecordSource(&source),
        Command::Raw(text),
    ];
    if let Some(found) = &found {
        commands.push(Command::SelectSource(found));
    }
    for command in commands {
        for brand in [Brand::Denon, Brand::Marantz] {
            for zone in [Zone::Main, Zone::Zone2, Zone::Zone3] {
                let mut out = String::new();
                if command.write_line(brand, zone, &mut out).is_ok() {
                    assert!(out.ends_with('\r'));
                    assert!(out.len() <= MAX_LINE_LEN, "{out:?}");
                    assert_eq!(out.matches(['\r', '\n']).count(), 1, "{out:?}");
                    let main_select =
                        matches!((zone, command), (Zone::Main, Command::SelectSource(_)));
                    assert!(!main_select || out != "SISOURCE\r", "{command:?}");
                    let _ = settings_parts_of_command(&out, brand);
                    let _ = query_for_command(&out);
                    let _ = spec_feature_of_line(&out);
                    let typed = (
                        command.changes_speaker_setting(),
                        command.selects_speaker_preset(),
                        command.selects_dirac_slot(),
                        command.turns_main_zone_on(zone),
                        command.selects_main_source(zone),
                    );
                    let of_line = (
                        changes_speaker_setting(&out),
                        selects_speaker_preset(&out),
                        selects_dirac_slot(&out),
                        turns_main_zone_on(&out),
                        selects_main_source(&out),
                    );
                    assert_eq!(typed, of_line, "{command:?} {out:?}");
                } else {
                    assert!(out.is_empty());
                }
            }
        }
    }
});
