//! Checks that more than one fuzz target uses.

use denon_marantz_proto::{SamplingRate, Source, State, Zone};

/// Asserts that the sources of the zones, of video select and of the
/// recording output have a name that is never empty and has no spaces at the
/// end, and that the name gives the source back. The source list has no two
/// entries for one input and has no `SOURCE`.
pub fn check_sources(state: &State) {
    let device = state.device();
    let list = device.sources.as_slice();
    for (index, info) in list.iter().enumerate() {
        assert_ne!(
            info.source.select_text(),
            Source::MainSource.telnet_name(),
            "{:?}",
            info.source
        );
        let later = &list[index + 1..];
        assert!(
            !later.iter().any(|other| other.source.is_same(&info.source)),
            "{:?}",
            info.source
        );
    }
    let zones = Zone::ALL.map(|zone| &state.zone(zone).source);
    for source in zones
        .into_iter()
        .chain([&device.video_select_source, &device.record_source])
        .flatten()
    {
        let name = source.display_name();
        assert!(!name.is_empty() && name.trim_end() == name, "{source:?}");
        assert!(source.has_name(name), "{source:?}");
        let found = Source::from_name(name);
        assert!(
            found.is_some_and(|found| found.is_same(source)),
            "{source:?}"
        );
    }
    if let Some(rate) = device.signal.sampling_rate {
        assert_eq!(SamplingRate::from_answer(&rate.to_string()), Some(rate));
    }
}
