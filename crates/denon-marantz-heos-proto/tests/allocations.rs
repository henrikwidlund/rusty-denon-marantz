//! Checks allocations on the event path (line decoding, line parsing and
//! event parsing) and for the answer to `get_now_playing_media`. Progress
//! events come every few seconds while something plays. The counter is per
//! thread.
//!
//! Each measured call also checks its result, so a skipped code path fails
//! the test.

mod common;

use std::hint::black_box;

use allocation_counter::measure;
use common::{DATA, PID};
use denon_marantz_heos_proto::{
    Event, LineDecoder, MediaType, PlayState, Progress, RepeatMode, Response,
};

/// The first line of the test data for `command` that contains `text`.
fn line(command: &str, text: &str) -> &'static str {
    let command = format!("\"command\": \"{command}\"");
    DATA.lines()
        .find(|line| line.contains(&command) && line.contains(text))
        .unwrap_or_else(|| panic!("no line {command} with {text}"))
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

#[test]
fn line_decoding_does_not_allocate() {
    let expected = [
        line("event/player_now_playing_progress", "cur_pos=3000"),
        line("event/player_state_changed", "state=pause"),
    ];
    let mut stream = String::new();
    for text in expected {
        stream.push_str(text);
        stream.push_str("\r\n");
    }

    let mut decoder = LineDecoder::new();
    let mut lines = 0;
    // Lines inside one read are not copied.
    assert_no_allocation("decode complete lines", || {
        decoder.decode(stream.as_bytes(), |line| {
            assert_eq!(line, expected[lines]);
            lines += 1;
        });
    });
    assert_eq!(lines, 2);

    // A split line is copied. After the first one the buffer is reused.
    let (head, tail) = stream.as_bytes().split_at(40);
    decoder.decode(head, |line| panic!("line before its end: {line}"));
    decoder.decode(tail, |_| {});
    lines = 0;
    assert_no_allocation("decode split lines", || {
        decoder.decode(head, |line| panic!("line before its end: {line}"));
        decoder.decode(tail, |line| {
            assert_eq!(line, expected[lines]);
            lines += 1;
        });
    });
    assert_eq!(lines, 2);
}

#[test]
fn event_parsing_does_not_allocate() {
    let cases = [
        (
            line("event/player_now_playing_progress", "cur_pos=3000"),
            Event::NowPlayingProgress {
                pid: PID,
                progress: Progress {
                    position_ms: 3000,
                    duration_ms: 0,
                },
            },
        ),
        (
            line("event/player_state_changed", "state=play"),
            Event::PlayerStateChanged {
                pid: PID,
                state: Some(PlayState::Play),
            },
        ),
        (
            line("event/player_now_playing_changed", ""),
            Event::NowPlayingChanged { pid: PID },
        ),
        (
            line("event/player_queue_changed", ""),
            Event::QueueChanged { pid: PID },
        ),
        (
            line("event/repeat_mode_changed", ""),
            Event::RepeatModeChanged {
                pid: PID,
                repeat: RepeatMode::OnOne,
            },
        ),
        (
            line("event/shuffle_mode_changed", ""),
            Event::ShuffleModeChanged {
                pid: PID,
                shuffle: true,
            },
        ),
    ];
    for (text, expected) in cases {
        let mut event = None;
        assert_no_allocation(text, || {
            let response = Response::parse(black_box(text)).unwrap();
            event = response.event().unwrap().map(Event::into_owned);
        });
        assert_eq!(event, Some(expected), "{text}");
    }
}

/// Volume events come as [`Event::Unknown`]. The caller reads the level
/// and the mute state from the message.
#[test]
fn volume_event_does_not_allocate() {
    let text = line("event/player_volume_changed", "");
    let mut values = None;
    assert_no_allocation("volume event", || {
        let response = Response::parse(black_box(text)).unwrap();
        let Ok(Some(Event::Unknown { name, .. })) = response.event() else {
            panic!("not an unknown event");
        };
        assert_eq!(name, "player_volume_changed");
        values = Some((
            response.volume().unwrap(),
            match response.message().get("mute").as_deref() {
                Some("on") => Some(true),
                Some("off") => Some(false),
                _ => None,
            },
        ));
    });
    assert_eq!(values, Some((1, Some(false))));
}

/// Answers to `get_now_playing_media`. They come after each
/// `player_now_playing_changed` event.
#[test]
fn now_playing_answer_allocates_little() {
    let parse = |text: &'static str| {
        let mut playing = None;
        let info = measure(|| {
            let response = Response::parse(black_box(text)).unwrap();
            playing = response.now_playing().unwrap();
        });
        (info.count_total, playing.unwrap())
    };

    let (count, playing) = parse(line("player/get_now_playing_media", "\"type\": \"song\""));
    assert_eq!(count, 0, "song answer allocated {count} times");
    assert_eq!(playing.media_type, MediaType::Song);
    assert_eq!(playing.song, "Track 2.wav");

    // In the answer for a station, `options` holds objects. `Response::parse`
    // skips it, and serde_json keeps a stack in a buffer to skip nested values.
    let (count, playing) = parse(line("player/get_now_playing_media", "\"song\": \"Song A\""));
    assert!(count <= 1, "station answer allocated {count} times");
    assert_eq!(playing.media_type, MediaType::Station);
    assert_eq!(playing.station.as_deref(), Some("Example Radio"));
}
