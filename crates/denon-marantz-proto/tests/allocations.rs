//! Checks allocations on hot paths.
//!
//! Telnet decoding, command encoding and the tables do not allocate. XML
//! parsing allocates a little for each document. The counter is per thread.
//!
//! Each measured call also checks its result, so a skipped code path fails
//! the test.

#![allow(clippy::unwrap_used, reason = "test code")]

use std::fs;
use std::hint::black_box;
use std::path::PathBuf;

use allocation_counter::measure;
use denon_marantz_proto::appcommand::{self as ac, Cmd, Param, Response, write_body};
use denon_marantz_proto::telnet::{
    Command, DuplicateFilter, Event, EventZone, LineDecoder, Message, changes_speaker_setting,
    selects_dirac_slot, selects_main_source, selects_speaker_preset, turns_main_zone_on,
};
use denon_marantz_proto::{
    AudioChannelsPage, Availability, Brand, Change, ChannelLayout, ChannelLevel, DeviceInfo,
    DimmerMode, GroupAvailability, NetworkControl, NowPlaying, PlayingKind, Reading, Setting,
    SettingsGroup, SoundModeGroup, Source, State, SystemSettings, VideoSignalPage, Volume, Zone,
};

fn fixture(name: &str) -> Vec<u8> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/data/xml")
        .join(name);
    fs::read(path).unwrap()
}

/// Runs `work` and fails if it allocates.
fn assert_no_allocation(what: &str, work: impl FnOnce()) {
    let info = measure(work);
    assert_eq!(
        info.count_total, 0,
        "{what} allocated {} times",
        info.count_total
    );
}

/// Runs `work` and returns how many times it allocates.
fn allocations(work: &mut dyn FnMut()) -> u64 {
    measure(work).count_total
}

/// Zone, event and parameter of a message.
type Parts<'a> = (EventZone, Event, &'a str);

/// Parses a line into its parts.
fn parts(line: &str) -> Option<Parts<'_>> {
    Message::parse(line).map(|message| (message.zone, message.event, message.parameter))
}

/// Counts the applied values and the ones that changed the state.
#[derive(Debug, Default, PartialEq, Eq)]
struct Applied {
    calls: usize,
    changes: usize,
}

impl Applied {
    fn add(&mut self, change: Option<Change>) {
        self.calls += 1;
        self.changes += usize::from(change.is_some());
    }
}

/// Applies the lines to the state. Counts the lines that are messages and
/// the ones that changed the state.
fn apply_lines(state: &mut State, lines: &[&str]) -> Applied {
    let mut applied = Applied::default();
    for line in lines {
        if let Some(message) = Message::parse(black_box(line)) {
            applied.add(state.apply_message(&message));
        }
    }
    applied
}

/// Zone and setting of a change.
const fn zone_and_setting(change: Change) -> (Option<Zone>, Setting) {
    (change.zone, change.setting)
}

#[test]
fn telnet_decoding_does_not_allocate() {
    let expected: [(&str, Parts<'_>); 5] = [
        ("PWON", (EventZone::All, Event::Pw, "ON")),
        ("MV435", (EventZone::Main, Event::Mv, "435")),
        ("ZMON", (EventZone::Main, Event::Zm, "ON")),
        ("Z2MUON", (EventZone::Zone2, Event::Mu, "ON")),
        ("SIGAME", (EventZone::Main, Event::Si, "GAME")),
    ];
    let mut decoder = LineDecoder::new();
    let mut lines = 0;
    // Lines inside one read are not copied.
    assert_no_allocation("decode complete lines", || {
        decoder.decode(b"PWON\rMV435\rZMON\rZ2MUON\rSIGAME\r", |line| {
            let (text, message) = expected[lines];
            assert_eq!(line, text);
            assert_eq!(parts(line), Some(message));
            lines += 1;
        });
    });
    assert_eq!(lines, 5);

    // A split line is copied. After the first one the buffer is reused.
    decoder.decode(b"MS", |_| {});
    decoder.decode(b"STEREO\r", |_| {});
    lines = 0;
    assert_no_allocation("decode split lines", || {
        decoder.decode(b"MS", |line| panic!("line before its end: {line}"));
        decoder.decode(b"STEREO\r", |line| {
            assert_eq!(line, "MSSTEREO");
            lines += 1;
        });
    });
    assert_eq!(lines, 1);

    let cases: [(&str, Option<Parts<'_>>); 9] = [
        ("PWON", Some((EventZone::All, Event::Pw, "ON"))),
        ("MV435", Some((EventZone::Main, Event::Mv, "435"))),
        ("Z2ON", Some((EventZone::Zone2, Event::Z2, "ON"))),
        ("Z3CD", Some((EventZone::Zone3, Event::Si, "CD"))),
        ("Z243", Some((EventZone::Zone2, Event::Mv, "43"))),
        ("Z2MUON", Some((EventZone::Zone2, Event::Mu, "ON"))),
        ("NSE1Hello", Some((EventZone::All, Event::Nse, "1Hello"))),
        ("SYSDV END", None),
        ("XYZ", None),
    ];
    let mut parsed = 0;
    let mut prefix = None;
    assert_no_allocation("parse messages", || {
        for (line, expected) in cases {
            assert_eq!(parts(black_box(line)), expected, "{line}");
            parsed += 1;
        }
        prefix = Event::split_prefix(black_box("STBY2H"));
    });
    assert_eq!(parsed, 9);
    assert_eq!(prefix, Some((Event::Stby, "2H")));

    let mut filter = DuplicateFilter::new();
    assert!(filter.accept("INFSIGRES I 4K"));
    let mut accepted = None;
    assert_no_allocation("duplicate filter", || {
        accepted = Some([
            filter.accept("INFSIGRES I 4K"),
            filter.accept("INFSIGRES I 8K"),
            filter.accept("ON"),
        ]);
    });
    // The first one repeats the last value of its group.
    assert_eq!(accepted, Some([false, true, true]));
}

#[test]
fn encoding_and_tables_do_not_allocate() {
    let mut line = String::with_capacity(64);
    let volume = Volume::from_db_rounded(-36.5).unwrap();
    // Zone 2 and zone 3 take whole dB.
    let expected = [
        ["ZMON\r", "MV435\r", "SIGAME\r", "MUON\r"],
        ["Z2ON\r", "Z244\r", "Z2GAME\r", "Z2MUON\r"],
        ["Z3ON\r", "Z344\r", "Z3GAME\r", "Z3MUON\r"],
    ];
    let mut written = 0;
    let mut parsed = None;
    assert_no_allocation("encode commands", || {
        for (zone, expected) in Zone::ALL.into_iter().zip(expected) {
            let commands = [
                Command::PowerOn,
                Command::SetVolume(volume),
                Command::SelectSource(&Source::Game),
                Command::Mute(true),
            ];
            for (command, expected) in commands.into_iter().zip(expected) {
                line.clear();
                command.write_line(Brand::Denon, zone, &mut line).unwrap();
                assert_eq!(line, expected);
                written += 1;
            }
        }
        parsed = Volume::from_telnet(black_box("435"));
    });
    assert_eq!(written, 12);
    assert_eq!(parsed, Some(volume));

    let mut found = None;
    assert_no_allocation("tables", || {
        found = Some((
            SoundModeGroup::from_raw(black_box("dolby audio - dd+   + dsur")),
            SoundModeGroup::guess_from_raw(black_box("new cinema mode")),
            SoundModeGroup::from_list_name(black_box(" dolby  surround")),
            DimmerMode::from_appcommand(black_box("3")),
            ChannelLevel::from_code(black_box("495")),
            Source::from_name(black_box("Blu-ray")),
            Source::from_telnet(black_box("NET")).map(|s| s.reports_playing()),
        ));
    });
    assert_eq!(
        found,
        Some((
            Some(SoundModeGroup::DolbyDigital),
            Some(SoundModeGroup::Movie),
            Some(SoundModeGroup::DolbyDigital),
            Some(DimmerMode::Bright),
            ChannelLevel::from_db(-0.5),
            Some(Source::Bluray),
            Some(true),
        ))
    );

    let params = [Param {
        name: "multeq",
        text: "1",
    }];
    // One request for each endpoint.
    let requests = [[Cmd::get("GetDimmer")], [Cmd::set_audyssey(&params)]];
    let mut body = Vec::with_capacity(1024);
    assert_no_allocation("write request body", || {
        for commands in &requests {
            write_body(commands, &mut body).unwrap();
        }
    });
    assert_eq!(
        str::from_utf8(&body),
        Ok(concat!(
            "<?xml version='1.0' encoding='utf-8'?>\n",
            "<tx><cmd id=\"1\">GetDimmer</cmd></tx>",
            "<?xml version='1.0' encoding='utf-8'?>\n",
            "<tx><cmd id=\"3\"><name>SetAudyssey</name>",
            "<list><param name=\"multeq\">1</param></list></cmd></tx>",
        ))
    );
}

/// XML parsing allocates a little for each reader. The limits are far above
/// today's numbers. They catch a change that allocates for each element.
#[test]
fn xml_parsing_allocates_little() {
    let update = fixture("AVC-X3700H-AppCommand-update-8080.xml");
    let items = 11;
    let definitions = [
        ac::GET_ALL_ZONE_POWER_STATUS,
        ac::GET_AUTO_STANDBY,
        ac::GET_DIMMER,
        ac::GET_ECO,
        ac::GET_ALL_ZONE_SOURCE,
    ];
    let mut values = 0;
    let mut dimmer = None;
    let info = measure(|| {
        let response = Response::parse(&update, items).unwrap();
        for (definition, item) in definitions.iter().zip(response.items()) {
            definition.extract(&item, Zone::Main, &mut |field, value| {
                values += 1;
                if field == ac::Field::Dimmer {
                    dimmer = value.and_then(DimmerMode::from_any);
                }
            });
        }
    });
    assert!(
        info.count_total < 200,
        "answer used {} allocations",
        info.count_total
    );
    // Each command has a value for the main zone.
    assert_eq!(values, 5);
    assert_eq!(dimmer, Some(DimmerMode::Off));

    let device_info = fixture("AVC-X3700H-Deviceinfo-8080.xml");
    let mut is_avr_x = None;
    let info = measure(|| {
        is_avr_x = DeviceInfo::parse(&device_info)
            .map(|info| info.is_avr_x())
            .ok();
    });
    assert_eq!(is_avr_x, Some(true));
    // Each search of the whole file costs about 10, the walk over the listed
    // queries about 100, and the features and ranges about 120: each element
    // that is read inside costs a few. The file is read once at connect.
    assert!(
        info.count_total < 320,
        "device info used {} allocations",
        info.count_total
    );
}

/// The pages of the web interface and the status pages. The limits are about
/// twice today's numbers. Applying a page that did not change does not
/// allocate: the state keeps its buffers.
#[test]
fn web_interface_pages_allocate_little() {
    let video = fixture("AVC-A10H-web-video-signal.xml");
    let audio = fixture("AVC-A10H-web-audio-channels.xml");
    let system = fixture("AVC-A10H-web-system-settings.xml");
    let surround = fixture("AVC-A10H-web-details-surround.xml");
    let net = fixture("AVR-3312-formNetAudio_StatusXml.xml");
    let radio = fixture("Own-formTuner_HdXml-playing.xml");

    let mut video_page = None;
    let mut audio_page = None;
    let mut system_page = None;
    let mut detail_page = None;
    let mut net_page = None;
    let mut radio_page = None;
    let cases = [
        (
            "video signal page",
            120,
            allocations(&mut || {
                video_page = Some(VideoSignalPage::parse(&video).unwrap());
            }),
        ),
        (
            "channels page",
            60,
            allocations(&mut || {
                audio_page = Some(AudioChannelsPage::parse(&audio).unwrap());
            }),
        ),
        (
            "system settings page",
            70,
            allocations(&mut || {
                system_page = Some(SystemSettings::parse(&system).unwrap());
            }),
        ),
        (
            "detail page",
            90,
            allocations(&mut || {
                detail_page = Some(
                    GroupAvailability::parse(SettingsGroup::SurroundParameters, &surround).unwrap(),
                );
            }),
        ),
        (
            "network audio page",
            60,
            allocations(&mut || {
                net_page = Some(NowPlaying::parse_net_audio(&net).unwrap());
            }),
        ),
        (
            "HD radio page",
            90,
            allocations(&mut || {
                radio_page = Some(NowPlaying::parse_hd_radio(&radio).unwrap());
            }),
        ),
    ];
    for (what, limit, count) in cases {
        assert!(count < limit, "{what} used {count} allocations");
    }
    assert_eq!(
        video_page.unwrap().resolution.input,
        Reading::Value("4K50".to_owned())
    );
    let two_one = ChannelLayout {
        bed: 2,
        lfe: 1,
        immersive: 0,
    };
    assert_eq!(audio_page.unwrap().channels.output, Reading::Value(two_one));
    assert_eq!(
        system_page.unwrap().network_control,
        Some(NetworkControl::Always)
    );
    assert_eq!(
        detail_page
            .unwrap()
            .item("CinemaEQ")
            .map(|item| item.availability),
        Some(Availability::Available)
    );
    assert_eq!(net_page.unwrap().status.as_deref(), Some("Now Playing"));
    assert_eq!(radio_page.unwrap().station.as_deref(), Some("WXYZ-HD2"));

    let page = VideoSignalPage::parse(&video).unwrap();
    let mut state = State::new(false);
    let mut change = state.apply_video_signal_page(&page);
    assert_eq!(change.map(zone_and_setting), Some((None, Setting::Signal)));
    let before = state.clone();
    assert_no_allocation("apply the same video page", || {
        change = state.apply_video_signal_page(&page);
    });
    assert_eq!(change, None);
    assert_eq!(state, before);
}

/// The lines that the receiver sends about network audio.
const NET_AUDIO_LINES: [&str; 4] = [
    "NSE0Now Playing",
    "NSE1\u{1}Song title",
    "NSE2Artist",
    "NSE4Album",
];

/// The lines that the receiver sends about HD radio.
const HD_RADIO_LINES: [&str; 4] = [
    "HDARTISTBand",
    "HDTITLESong",
    "HDALBUMRecord",
    "HDST NAMEWXYZ",
];

/// The lines that the receiver sends about the signal.
const SIGNAL_LINES: [&str; 14] = [
    "SSINFSIGRES I4K50",
    "SSINFSIGHDR I HDR10",
    "SSINFSIGFRL O---",
    "SSINFSIGPIX 11",
    "SSINFSIGCOS 22",
    "SSINFSIGECI 00",
    "SSINFAISFSV 48K",
    "SYSDA PCM",
    "SYSMI Stereo",
    "SYSDVIN 4K50",
    "SYSDVOUT 4K50",
    "SYHDMIDIAGMAXRES NO",
    "OPINFINS 22000000",
    "OPINFASP 22200000",
];

/// A value that did not change does not allocate.
#[test]
fn unchanged_now_playing_and_signal_events_do_not_allocate() {
    // Name, lines, and the changes of the first and the second pass.
    let groups: [(&str, &[&str], usize, usize); 3] = [
        ("network audio", &NET_AUDIO_LINES, 4, 0),
        ("HD radio", &HD_RADIO_LINES, 4, 0),
        // `SSINFSIGFRL O---` changes nothing: a new state has no signal, and
        // `---` means no signal. `SYSDVIN` has the resolution that
        // `SSINFSIGRES I` gave. `SYSDVOUT` clears BT.2020 of the output after
        // `SSINFSIGECI` set it, so the second pass sets it again.
        ("signal", &SIGNAL_LINES, 12, 1),
    ];
    for (group, lines, first, second) in groups {
        let changes = |changes| Applied {
            calls: lines.len(),
            changes,
        };
        let mut state = State::new(false);
        assert_eq!(apply_lines(&mut state, lines), changes(first), "{group}");
        assert_eq!(apply_lines(&mut state, lines), changes(second), "{group}");
        let before = state.clone();
        let mut applied = Applied::default();
        assert_no_allocation(group, || {
            applied = apply_lines(&mut state, lines);
        });
        assert_eq!(applied, changes(0), "{group}");
        assert_eq!(state, before, "{group}");
    }
}

#[test]
fn changed_now_playing_text_reuses_the_buffer() {
    let mut state = State::new(false);
    state.apply_message(&Message::parse("NSE1A long first title").unwrap());
    let shorter = Message::parse("NSE1Short").unwrap();
    // A shorter text fits in the buffer that is there.
    let mut change = None;
    assert_no_allocation("a changed title", || {
        change = state.apply_message(&shorter);
    });
    assert_eq!(
        change.map(zone_and_setting),
        Some((None, Setting::NowPlaying))
    );
    assert_eq!(state.device().now_playing.title.as_deref(), Some("Short"));

    // Network audio and HD radio write the same title, artist and album.
    let texts = |state: &State| {
        let now = &state.device().now_playing;
        [&now.title, &now.artist, &now.album].map(|text| text.clone().unwrap_or_default())
    };
    let mut state = State::new(false);
    let all_changed = Applied {
        calls: 4,
        changes: 4,
    };
    assert_eq!(apply_lines(&mut state, &NET_AUDIO_LINES), all_changed);
    assert_eq!(texts(&state), ["Song title", "Artist", "Album"]);
    // No text is longer than the text of network audio that it replaces, so
    // each one fits in the buffer.
    let hd_radio = ["HDTITLESong", "HDARTISTBand", "HDALBUMDisc"];
    let mut applied = Applied::default();
    assert_no_allocation("HD radio texts after network audio", || {
        applied = apply_lines(&mut state, &hd_radio);
    });
    let all_changed = Applied {
        calls: 3,
        changes: 3,
    };
    assert_eq!(applied, all_changed);
    assert_eq!(texts(&state), ["Song", "Band", "Disc"]);

    // The buffers still have room for the texts of network audio. The first
    // line is the status, which is the same.
    let mut applied = Applied::default();
    assert_no_allocation("network audio texts after HD radio", || {
        applied = apply_lines(&mut state, &NET_AUDIO_LINES);
    });
    let all_but_status = Applied {
        calls: 4,
        changes: 3,
    };
    assert_eq!(applied, all_but_status);
    assert_eq!(texts(&state), ["Song title", "Artist", "Album"]);
    let status = state.device().now_playing.status.as_deref();
    assert_eq!(status, Some("Now Playing"));
}

#[test]
fn the_other_pages_allocate_little() {
    use denon_marantz_proto::{
        BassSettings, InputAssignment, SourceNames, SpeakerTable, TunerBand,
    };
    let tuner = fixture("Own-formTuner_TunerXml-fm.xml");
    let bass = fixture("AVC-A10H-web-speakers-bass.xml");
    let assign = fixture("AVC-A10H-web-inputs-assign.xml");
    let names = fixture("AVC-A10H-web-inputs-names.xml");
    let distances = fixture("AVC-A10H-web-speakers-distances.xml");
    let mut tuner_page = None;
    let mut bass_page = None;
    let mut assign_page = None;
    let mut names_page = None;
    let mut distances_page = None;
    let cases = [
        (
            "tuner page",
            50,
            allocations(&mut || {
                tuner_page = Some(denon_marantz_proto::TunerPage::parse(&tuner).unwrap());
            }),
        ),
        (
            "bass page",
            100,
            allocations(&mut || {
                bass_page = Some(BassSettings::parse(&bass).unwrap());
            }),
        ),
        (
            "input assignment page",
            450,
            allocations(&mut || {
                assign_page = Some(InputAssignment::parse(&assign).unwrap());
            }),
        ),
        (
            "source names page",
            130,
            allocations(&mut || {
                names_page = Some(SourceNames::parse(&names).unwrap());
            }),
        ),
        (
            "distances page",
            70,
            allocations(&mut || {
                distances_page = Some(SpeakerTable::parse_distances(&distances).unwrap());
            }),
        ),
    ];
    for (what, limit, count) in cases {
        assert!(count < limit, "{what} used {count} allocations");
    }
    assert_eq!(tuner_page.unwrap().band, Some(TunerBand::Fm));
    assert_eq!(bass_page.unwrap().lpf_for_lfe, Some(120));
    assert_eq!(assign_page.unwrap().len(), 5);
    assert_eq!(names_page.unwrap().max_length, Some(16));
    assert_eq!(distances_page.unwrap().entries.len(), 13);
}

/// The pages of the video, general and speaker menus. The limits are about
/// one and a half times today's numbers, so a large rise is caught.
#[test]
fn menu_pages_allocate_little() {
    use denon_marantz_proto::{
        GeneralPage, GeneralPart, NowPlayingDisplay, Playback2Ch, SignalFormat, SourceLevels,
        Trigger, VideoMenuPage, VideoMenuPart, XlrAssign,
    };
    let mut hdcp_part = None;
    let mut formats_part = None;
    let mut osd_part = None;
    let mut trigger_part = None;
    let mut playback_page = None;
    let mut xlr_page = None;
    let mut levels_page = None;
    let hdcp = fixture("AVC-A10H-web-video-hdcp.xml");
    let formats = fixture("AVC-A10H-web-video-4k8k-per-input.xml");
    let osd = fixture("AVC-A10H-web-video-osd.xml");
    let trigger = fixture("AVC-A10H-web-general-trigger-a.xml");
    let playback = fixture("AVC-A10H-web-speakers-playback-2ch.xml");
    let xlr = fixture("AVC-A10H-web-speakers-xlr-assign.xml");
    let levels = fixture("AVC-A10H-web-inputs-source-levels.xml");
    let cases = [
        (
            "HDCP page",
            120,
            allocations(&mut || {
                hdcp_part = Some(VideoMenuPage::Hdcp.parse(&hdcp).unwrap());
            }),
        ),
        (
            "signal format page",
            135,
            allocations(&mut || {
                formats_part = Some(VideoMenuPage::SignalFormat.parse(&formats).unwrap());
            }),
        ),
        (
            "on-screen display page",
            32,
            allocations(&mut || {
                osd_part = Some(VideoMenuPage::OnScreenDisplay.parse(&osd).unwrap());
            }),
        ),
        (
            "trigger page",
            70,
            allocations(&mut || {
                trigger_part = Some(GeneralPage::Trigger(Trigger::One).parse(&trigger).unwrap());
            }),
        ),
        (
            "playback page",
            65,
            allocations(&mut || {
                playback_page = Some(Playback2Ch::parse(&playback).unwrap());
            }),
        ),
        (
            "XLR page",
            55,
            allocations(&mut || {
                xlr_page = Some(XlrAssign::parse(&xlr).unwrap());
            }),
        ),
        (
            "source levels page",
            20,
            allocations(&mut || {
                levels_page = Some(SourceLevels::parse(&levels).unwrap());
            }),
        ),
    ];
    for (what, limit, count) in cases {
        assert!(count < limit, "{what} used {count} allocations");
    }
    let Some(VideoMenuPart::Hdcp(inputs)) = hdcp_part else {
        panic!("not the HDCP page");
    };
    assert_eq!(inputs.len(), 9);
    let Some(VideoMenuPart::SignalFormat(inputs)) = formats_part else {
        panic!("not the signal format page");
    };
    assert_eq!(inputs[0].value, Some(SignalFormat::Enhanced8k));
    let Some(VideoMenuPart::OnScreenDisplay(display)) = osd_part else {
        panic!("not the on-screen display page");
    };
    assert_eq!(display.now_playing, Some(NowPlayingDisplay::Auto));
    let Some(GeneralPart::Trigger(assignment)) = trigger_part else {
        panic!("not a trigger page");
    };
    assert_eq!(assignment.enabled().count(), 1);
    assert_eq!(playback_page.unwrap().automatic, Some(true));
    assert_eq!(xlr_page.unwrap().outputs.len(), 4);
    assert_eq!(levels_page.unwrap().analog_db, Some(0));
}

#[test]
fn finding_the_entry_of_a_sound_mode_does_not_allocate() {
    let mut state = State::new(false);
    let lines = [
        "OPSMLALL MOV011Stereo",
        "OPSMLALL MOV020Multi Ch In",
        "OPSMLALL MOV030Multi Ch Stereo",
        "OPSMLALL END",
    ];
    // Only the end of the list changes the state.
    let list_changed = Applied {
        calls: 4,
        changes: 1,
    };
    assert_eq!(apply_lines(&mut state, &lines), list_changed);
    let list = &state.device().sound_modes;
    assert_eq!(list.as_slice().len(), 3);
    let empty_state = State::new(false);
    let empty = &empty_state.device().sound_modes;
    let mut found = None;
    assert_no_allocation("sound mode entries", || {
        let name = |raw| list.entry_for(raw).map(|entry| entry.name.as_str());
        found = Some((
            name(black_box("MULTI CH IN")),
            name(black_box("MCH STEREO")),
            list.as_slice()[1].code(),
            list.entry_named(black_box("multi ch stereo"))
                .map(|entry| entry.name.as_str()),
            list.name_for(black_box("MCH STEREO")),
            empty.name_for(black_box("STEREO")),
        ));
    });
    let expected = (
        Some("Multi Ch In"),
        Some("Multi Ch Stereo"),
        Some("MULTI CH IN"),
        Some("Multi Ch Stereo"),
        Some("Multi Ch Stereo"),
        Some("Stereo"),
    );
    assert_eq!(found, Some(expected));
}

#[test]
fn main_playing_kind_does_not_allocate() {
    let mut state = State::new(false);
    assert!(state.apply_renamed_source("CD", Some("Disc")).is_some());
    let renamed = state.apply_renamed_source("HDRADIO", Some("Car Radio"));
    assert!(renamed.is_some());
    let selected = state.apply_field(Zone::Main, ac::Field::InputFunc, Some("Car Radio"));
    assert!(selected.is_some());
    // The name that the user gave is found in the source list.
    assert_eq!(state.main_playing_kind(), Some(PlayingKind::HdRadio));
    let mut kind = None;
    assert_no_allocation("main playing kind", || {
        kind = black_box(&state).main_playing_kind();
    });
    assert_eq!(kind, Some(PlayingKind::HdRadio));
    // A known name with no change does not allocate, and other `SS` events
    // do not either.
    let messages = [
        "SSFUNHDRADIO Car Radio",
        "SSSODHDRADIO USE",
        "SSSMG MOV",
        "SSFUNUSB DIRECT Stick",
    ]
    .map(|line| Message::parse(line).unwrap());
    for message in &messages[1..] {
        assert!(state.apply_message(message).is_some(), "{message:?}");
    }
    let before = state.clone();
    let mut applied = Applied::default();
    assert_no_allocation("source names with no change", || {
        applied.add(state.apply_renamed_source(black_box("HDRADIO"), Some("Car Radio")));
        for message in &messages {
            applied.add(state.apply_message(black_box(message)));
        }
    });
    let expected = Applied {
        calls: 5,
        changes: 0,
    };
    assert_eq!(applied, expected);
    assert_eq!(state, before);
    // A name that this library does not know, with no change, does not
    // allocate either.
    assert!(state.apply_renamed_source("DOCK", Some("Dock")).is_some());
    assert!(state.apply_source_in_use("DOCK", true).is_some());
    let before = state.clone();
    let mut applied = Applied::default();
    assert_no_allocation("unknown source name with no change", || {
        applied.add(state.apply_renamed_source(black_box("DOCK"), Some("Dock")));
        applied.add(state.apply_source_in_use(black_box("DOCK"), true));
    });
    let expected = Applied {
        calls: 2,
        changes: 0,
    };
    assert_eq!(applied, expected);
    assert_eq!(state, before);
    // Events with known sources do not allocate.
    let messages = ["SICD", "SIGAME", "Z2CD", "Z3TUNER", "SVDVD", "SRCD"]
        .map(|line| Message::parse(line).unwrap());
    let mut applied = Applied::default();
    assert_no_allocation("known source events", || {
        for _ in 0..3 {
            for message in &messages {
                applied.add(state.apply_message(black_box(message)));
            }
        }
    });
    // The main zone changes its source twice in each round. The other values
    // change in the first round only.
    let expected = Applied {
        calls: 18,
        changes: 10,
    };
    assert_eq!(applied, expected);
    assert_eq!(state.zone(Zone::Main).source, Some(Source::Game));
    assert_eq!(state.zone(Zone::Zone2).source, Some(Source::Cd));
    assert_eq!(state.zone(Zone::Zone3).source, Some(Source::Tuner));
    // An `AppCommand` name that keeps the source of an `SI` event does not
    // allocate either.
    let before = state.clone();
    let mut change = None;
    assert_no_allocation("source name that keeps the source of an event", || {
        change = Some(state.apply_field(Zone::Main, ac::Field::InputFunc, Some("Game")));
    });
    assert_eq!(change, Some(None));
    assert_eq!(state, before);
    let mut change = state.apply_field(Zone::Main, ac::Field::InputFunc, Some("Car Radio"));
    assert_eq!(
        change.map(zone_and_setting),
        Some((Some(Zone::Main), Setting::Source))
    );
    let before = state.clone();
    // The same source name of an `AppCommand` answer does not allocate.
    assert_no_allocation("same source name", || {
        change = state.apply_field(Zone::Main, ac::Field::InputFunc, Some("Car Radio"));
    });
    assert_eq!(change, None);
    assert_eq!(state, before);
}

#[test]
fn the_speaker_questions_do_not_allocate() {
    let lines = [
        " cvfl up\r",
        "PSSWL2 ?",
        "PSSWR OFF",
        "SPPR 2",
        "PSDIRAC 3",
        " zm on",
        "si tv",
        "MVUP",
    ];
    let command = Command::SetDiracFilter(denon_marantz_proto::DiracFilter::Slot2);
    let mut answers = [(false, false, false, false, false); 8];
    let mut typed = (true, true, false, true, true);
    assert_no_allocation("speaker questions", || {
        for (answer, line) in answers.iter_mut().zip(black_box(lines)) {
            *answer = (
                changes_speaker_setting(line),
                selects_speaker_preset(line),
                selects_dirac_slot(line),
                turns_main_zone_on(line),
                selects_main_source(line),
            );
        }
        let command = black_box(command);
        typed = (
            command.changes_speaker_setting(),
            command.selects_speaker_preset(),
            command.selects_dirac_slot(),
            command.turns_main_zone_on(Zone::Main),
            command.selects_main_source(Zone::Main),
        );
    });
    let expected = [
        (true, false, false, false, false),
        (false, false, false, false, false),
        (true, false, false, false, false),
        (false, true, false, false, false),
        (false, false, true, false, false),
        (false, false, false, true, false),
        (false, false, false, false, true),
        (false, false, false, false, false),
    ];
    assert_eq!(answers, expected);
    assert_eq!(typed, (false, false, true, false, false));
}
