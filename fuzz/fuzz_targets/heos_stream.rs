//! Bytes from a HEOS connection in chunks: decoder, lines, events and payloads.
//! The lines must be the same as when the bytes come in one piece.
#![no_main]

mod chunks;

use denon_marantz_heos_proto::{
    BrowseItem, LineDecoder, NowPlaying, Player, QueueItem, QuickSelect, Response, Status,
};
use libfuzzer_sys::fuzz_target;

/// Reads a player with each accessor.
fn read_player(player: Player<'_>) {
    let _ = player.ip_addr();
    let _ = player.into_owned();
}

fuzz_target!(|data: &[u8]| {
    let Some((sizes, rest)) = chunks::split_sizes(data) else {
        return;
    };
    let mut whole = Vec::new();
    LineDecoder::new().decode(rest, |line| whole.push(line.to_owned()));

    let mut decoder = LineDecoder::new();
    let mut count = 0;
    for part in chunks::chunks(sizes, rest) {
        decoder.decode(part, |line| {
            assert_eq!(whole.get(count).map(String::as_str), Some(line));
            count += 1;
            let Ok(response) = Response::parse(line) else {
                return;
            };
            let _ = response.command();
            let _ = response.raw_payload();
            let is_event = response.is_event();
            if let Ok(Some(event)) = response.event() {
                assert!(is_event);
                let _ = event.pid();
                let _ = event.into_owned();
                // The volume events have a level and a mute state.
                let _ = response.volume();
                let _ = response.message().get("mute");
                return;
            }
            if let Status::Fail(failure) = response.status() {
                let _ = failure.into_owned();
            }
            let _ = response.play_state();
            if let Ok(Some(now)) = response.now_playing() {
                assert!(!(now.is_empty() && now.has_text()));
                let _ = now.into_owned();
            }
            let _ = response
                .payload::<NowPlaying<'_>>()
                .map(NowPlaying::into_owned);
            let _ = response
                .payload::<Vec<Player<'_>>>()
                .map(|players| players.into_iter().for_each(read_player));
            let _ = response.payload::<Player<'_>>().map(read_player);
            let _ = response
                .payload::<Vec<QuickSelect<'_>>>()
                .map(|slots| slots.into_iter().map(QuickSelect::into_owned).count());
            let _ = response
                .payload::<Vec<QueueItem<'_>>>()
                .map(|items| items.into_iter().map(QueueItem::into_owned).count());
            let _ = response
                .payload::<Vec<BrowseItem<'_>>>()
                .map(|items| items.into_iter().map(BrowseItem::into_owned).count());
            let _ = response.play_mode();
            let _ = response.volume();
            let _ = response.mute();
            let _ = response.count();
        });
    }
    assert_eq!(count, whole.len());
});
