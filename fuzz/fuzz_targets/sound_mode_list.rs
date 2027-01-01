//! Lines of the sound mode list through the telnet parser and the state, then the codes
//! and the group of each name, and for each line the entry as a reported mode and the
//! group as a list name. Each name finds an entry with the same words. For each line,
//! `entry_named` gives the first entry with the words of the line, and `entry_for` gives
//! the same entry when there is one. `name_for` gives the name of that entry, and else a
//! name that the list has, or a name only when no entry has the group of that name. The
//! categories split the list, and case does not change the group of a list name or of a
//! select code. A select code never gives the all zone stereo group.
#![no_main]

use denon_marantz_proto::telnet::Message;
use denon_marantz_proto::{SoundModeCategory, SoundModeGroup, State};
use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    let text = String::from_utf8_lossy(data);
    let mut state = State::new(false);
    for line in text.split(['\r', '\n']) {
        let line = if line.starts_with("OP") {
            line.to_owned()
        } else {
            format!("OPSMLALL {line}")
        };
        if let Some(message) = Message::parse(&line) {
            state.apply_message(&message);
        }
    }
    let list = &state.device().sound_modes;
    for entry in list.as_slice() {
        let _ = (entry.group(), entry.code());
        let found = list
            .entry_named(&entry.name)
            .expect("a listed name has an entry");
        assert!(same_words(&found.name, &entry.name), "{found:?} {entry:?}");
        assert_eq!(list.entry_for(&entry.name), Some(found), "{entry:?}");
    }
    let total: usize = SoundModeCategory::ALL
        .iter()
        .map(|&category| list.in_category(category).count())
        .sum();
    assert_eq!(total, list.as_slice().len());
    for line in text.split(['\r', '\n']) {
        let named = list.entry_named(line);
        let first = list
            .as_slice()
            .iter()
            .find(|entry| same_words(&entry.name, line));
        assert_eq!(named, first, "{line:?}");
        let found = list.entry_for(line);
        if named.is_some() {
            assert_eq!(found, named, "{line:?}");
        }
        let name = list.name_for(line);
        if let Some(entry) = named {
            assert_eq!(name, Some(entry.name.as_str()), "{line:?}");
        } else if let Some(name) = name {
            let modes = list.as_slice();
            let listed = modes.iter().any(|entry| entry.name == name);
            let group = SoundModeGroup::from_list_name(name);
            let in_group = modes
                .iter()
                .any(|entry| group.is_some() && entry.group() == group);
            assert!(listed || !in_group, "{line:?} {name:?}");
        }
        if let Some(group) = SoundModeGroup::from_list_name(line) {
            let lower = line.to_ascii_lowercase();
            assert_eq!(
                SoundModeGroup::from_list_name(&lower),
                Some(group),
                "{line:?}"
            );
        }
        if let Some(group) = SoundModeGroup::from_select_code(line) {
            assert_ne!(group, SoundModeGroup::AllZoneStereo, "{line:?}");
            let lower = line.to_ascii_lowercase();
            assert_eq!(
                SoundModeGroup::from_select_code(&lower),
                Some(group),
                "{line:?}"
            );
        }
    }
});

/// Compares words without ASCII case.
fn same_words(a: &str, b: &str) -> bool {
    let mut a = a.split_ascii_whitespace();
    let mut b = b.split_ascii_whitespace();
    loop {
        match (a.next(), b.next()) {
            (Some(x), Some(y)) if x.eq_ignore_ascii_case(y) => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}
