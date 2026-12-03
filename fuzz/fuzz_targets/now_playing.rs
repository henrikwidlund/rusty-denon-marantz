//! The status pages and the events about what plays.
#![no_main]

use denon_marantz_proto::telnet::Message;
use denon_marantz_proto::{NowPlaying, State, TunerPage};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let mut state = State::new(false);
    for parse in [NowPlaying::parse_net_audio, NowPlaying::parse_hd_radio] {
        if let Ok(now_playing) = parse(data) {
            let _ = state.apply_now_playing(now_playing);
        }
    }
    if let Ok(page) = TunerPage::parse(data) {
        let _ = state.apply_tuner_page(page);
    }
    if let Ok(text) = std::str::from_utf8(data) {
        for line in text.lines().take(64) {
            if let Some(message) = Message::parse(line) {
                let _ = state.apply_message(&message);
            }
        }
    }
});
