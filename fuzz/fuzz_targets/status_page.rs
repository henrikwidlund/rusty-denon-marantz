//! The XML status pages of a zone. Names and values that the docs say are
//! never empty must not be. A source is never empty and has no spaces at the
//! end.
#![no_main]

mod checks;

use denon_marantz_proto::status_page::{Page, extract, friendly_name, sources};
use denon_marantz_proto::{State, Zone};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // The input is two pages, split at the byte in the middle.
    let (first, second) = data.split_at(data.len() / 2);
    let status = Page::parse(first).ok();
    let zone_page = Page::parse(second).ok();
    if let Some(page) = &status
        && let Some(name) = friendly_name(page)
    {
        assert!(!name.is_empty() && name.trim() == name, "{name:?}");
    }
    let mut state = State::new(false);
    // The zone fields come before the source names, so that the names search
    // the sources of the zones again.
    for zone in Zone::ALL {
        extract(
            status.as_ref(),
            zone_page.as_ref(),
            zone,
            &mut |field, value| {
                // An empty value is skipped or gives `None`.
                assert_ne!(value, Some(""), "{field:?}");
                state.apply_field(zone, field, value);
            },
        );
    }
    sources(
        status.as_ref(),
        zone_page.as_ref(),
        |name, rename, in_use| {
            assert_ne!(rename, Some(""));
            state.apply_renamed_source(name, rename);
            if let Some(in_use) = in_use {
                state.apply_source_in_use(name, in_use);
            }
        },
    );
    let _ = state.main_playing_kind();
    checks::check_sources(&state);
});
