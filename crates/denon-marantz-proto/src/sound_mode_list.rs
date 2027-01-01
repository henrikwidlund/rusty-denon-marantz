//! The sound modes that a receiver offers, in groups. Telnet reports them.

use std::mem;

use crate::sound_mode::{SoundModeGroup, words_eq_ignore_case};
use crate::telnet::is_end;

code_enum! {
    /// Group of a sound mode in the list of the receiver.
    pub enum SoundModeCategory {
        Movie = "MOV", "Movie";
        Music = "MUS", "Music";
        Game = "GAM", "Game";
        Pure = "PUR", "Pure";
    }
}

/// Most sound modes of a list that are kept. A receiver has less than 100,
/// and a mode that comes after this is ignored.
const MAX_MODES: usize = 256;

/// One sound mode that the receiver offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SoundModeEntry {
    /// Group of the mode.
    pub category: SoundModeCategory,
    /// Number of the mode in the list of the receiver.
    pub index: u16,
    /// Name of the mode, for example `Dolby Surround`. The same name can be
    /// in more than one group.
    pub name: String,
}

/// The names of the list and the group whose code selects the mode. The names
/// are the ones that receivers write in the list. Some receivers write the
/// same mode in another way, so a name that is not here has no code.
const LIST_NAMES: [(&str, SoundModeGroup); 23] = [
    ("Stereo", SoundModeGroup::Stereo),
    ("Dolby Surround", SoundModeGroup::DolbyDigital),
    ("Dolby Digital", SoundModeGroup::DolbyDigital),
    ("DTS Neural:X", SoundModeGroup::DtsSurround),
    ("DTS Surround", SoundModeGroup::DtsSurround),
    ("AURO-3D", SoundModeGroup::Auro3d),
    ("AURO Surround", SoundModeGroup::Auro2dSurround),
    ("Multi Ch Stereo", SoundModeGroup::McHStereo),
    ("Multi Channel Stereo", SoundModeGroup::McHStereo),
    ("Multi Ch In", SoundModeGroup::MultiChIn),
    ("Mono Movie", SoundModeGroup::MonoMovie),
    ("Rock Arena", SoundModeGroup::RockArena),
    ("Jazz Club", SoundModeGroup::JazzClub),
    ("Matrix", SoundModeGroup::Matrix),
    ("Video Game", SoundModeGroup::VideoGame),
    ("Super Stadium", SoundModeGroup::SuperStadium),
    ("Classic Concert", SoundModeGroup::ClassicConcert),
    ("Wide Screen", SoundModeGroup::WideScreen),
    ("Virtual", SoundModeGroup::Virtual),
    ("All Zone Stereo", SoundModeGroup::AllZoneStereo),
    ("Direct", SoundModeGroup::Direct),
    ("Pure Direct", SoundModeGroup::PureDirect),
    ("Auto", SoundModeGroup::Auto),
];

/// The list names for sound modes as the receiver reports them, for the time
/// before the list arrives. Only pairs with proof: the list name was seen in an
/// `OPSMLALL` answer, and the reported text in an `MS` event or a protocol spec.
/// See [`SoundModeList::name_for`].
const REPORTED_NAMES: [(&str, &str); 11] = [
    ("STEREO", "Stereo"),
    ("MULTI CH IN", "Multi Ch In"),
    ("MCH STEREO", "Multi Ch Stereo"),
    ("DIRECT", "Direct"),
    ("PURE DIRECT", "Pure Direct"),
    ("DOLBY ATMOS", "Dolby Atmos"),
    ("VIDEO GAME", "Video Game"),
    ("MATRIX", "Matrix"),
    ("ROCK ARENA", "Rock Arena"),
    ("JAZZ CLUB", "Jazz Club"),
    ("MONO MOVIE", "Mono Movie"),
];

impl SoundModeGroup {
    /// The group whose code selects the mode with this name in the sound
    /// mode list of the receiver, for example [`Self::DolbyDigital`] for
    /// `Dolby Surround`. Case and extra spaces do not matter. `None` if the
    /// library does not know the name. Use [`Self::select_code`] for the
    /// code to send: some groups have none. See [`SoundModeEntry::code`].
    ///
    /// Some group codes are not list names, for example `MCH STEREO`: use
    /// [`Self::from_select_code`] for a code, and [`Self::from_raw`] for the
    /// sound mode that the receiver reports.
    #[must_use]
    pub fn from_list_name(name: &str) -> Option<Self> {
        LIST_NAMES
            .iter()
            .find(|(list_name, _)| words_eq_ignore_case(list_name, name))
            .map(|&(_, group)| group)
    }
}

impl SoundModeEntry {
    /// The group whose code selects this mode, if the library knows the name.
    /// See [`SoundModeGroup::from_list_name`].
    #[must_use]
    pub fn group(&self) -> Option<SoundModeGroup> {
        SoundModeGroup::from_list_name(&self.name)
    }

    /// The code that selects this mode, for example `DOLBY DIGITAL` for
    /// `Dolby Surround`. `None` if the library does not know the name, or
    /// the group has no code, see [`SoundModeGroup::select_code`].
    ///
    /// The code does not say the category: when a name is in more than one
    /// category (Movie, Music and Game), the receiver chooses the one that
    /// fits the current mode. The receiver reports the active mode under its
    /// own raw name (for example `DOLBY AUDIO - DOLBY SURROUND`), which is
    /// not the code.
    #[must_use]
    pub fn code(&self) -> Option<&'static str> {
        self.group().and_then(SoundModeGroup::select_code)
    }
}

/// The sound modes of a receiver, in the order that the receiver reports them.
///
/// The receiver sends the whole list, then an end line. The list changes at
/// the end line, so a list that is cut short does not change it. If the
/// lines of two answers mix, the order can differ.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SoundModeList {
    modes: Vec<SoundModeEntry>,
    pending: Vec<SoundModeEntry>,
}

impl SoundModeList {
    /// The sound modes, in the order that the receiver reports them.
    #[must_use]
    pub fn as_slice(&self) -> &[SoundModeEntry] {
        &self.modes
    }

    /// The sound modes of one group.
    pub fn in_category(
        &self,
        category: SoundModeCategory,
    ) -> impl Iterator<Item = &SoundModeEntry> {
        self.modes
            .iter()
            .filter(move |mode| mode.category == category)
    }

    /// The entry for a sound mode as the receiver reports it in
    /// [`ZoneState::sound_mode`](crate::ZoneState::sound_mode), for example
    /// `MCH STEREO` gives `Multi Ch Stereo`.
    ///
    /// An entry with the same words comes first, see [`Self::entry_named`].
    /// Otherwise the first entry of the same [`SoundModeGroup`]. The report
    /// does not say the category, so a name that is in more than one category
    /// gives the first one in the list. `None` if no entry fits.
    #[must_use]
    pub fn entry_for(&self, raw: &str) -> Option<&SoundModeEntry> {
        if let Some(entry) = self.entry_named(raw) {
            return Some(entry);
        }
        let group = SoundModeGroup::from_raw(raw)?;
        self.modes.iter().find(|entry| entry.group() == Some(group))
    }

    /// The first entry whose name has the same words as `raw`, without ASCII
    /// case and extra white space, for example `DOLBY ATMOS` gives
    /// `Dolby Atmos`. `None` if no name has the same words.
    ///
    /// Unlike [`Self::entry_for`], this gives no entry of the same group, so
    /// the entry never names another mode than `raw`. `MCH STEREO` gives
    /// `None` here and `Multi Ch Stereo` there.
    #[must_use]
    pub fn entry_named(&self, raw: &str) -> Option<&SoundModeEntry> {
        self.modes
            .iter()
            .find(|entry| words_eq_ignore_case(raw, &entry.name))
    }

    /// The list name for a sound mode as the receiver reports it in
    /// [`ZoneState::sound_mode`](crate::ZoneState::sound_mode), for example
    /// `Stereo` for `STEREO`. Also works before the list arrives.
    ///
    /// The name of [`Self::entry_named`] comes first. Otherwise the library
    /// has a built-in name for some common modes, for example
    /// `Multi Ch Stereo` for `MCH STEREO`. When the list has an entry with the
    /// words of that name, the list spelling comes back. Otherwise that name
    /// comes back when no entry of the list has its group (see
    /// [`SoundModeGroup::from_list_name`]), for example while the list is
    /// empty, or when the list is still the one of another input. When an
    /// entry of the list has that group, the receiver writes the mode in
    /// another way: `None`, and [`Self::entry_for`] finds that entry. `None`
    /// for a mode that neither the list nor the library knows.
    #[must_use]
    pub fn name_for(&self, raw: &str) -> Option<&str> {
        if let Some(entry) = self.entry_named(raw) {
            return Some(&entry.name);
        }
        let &(_, name) = REPORTED_NAMES
            .iter()
            .find(|(reported, _)| words_eq_ignore_case(reported, raw))?;
        if let Some(entry) = self.entry_named(name) {
            return Some(&entry.name);
        }
        let Some(group) = SoundModeGroup::from_list_name(name) else {
            return Some(name);
        };
        (!self.modes.iter().any(|entry| entry.group() == Some(group))).then_some(name)
    }

    /// Forgets the lines of a list that has not ended.
    pub(crate) fn forget_pending(&mut self) {
        self.pending.clear();
    }

    /// Applies the text of an `OP` event, for example
    /// `SMLALL MOV020Dolby Surround` or `SMLALL END`.
    ///
    /// Returns `None` if the event is not about sound modes. Otherwise returns
    /// true if the list changed.
    pub(crate) fn apply_op(&mut self, parameter: &str) -> Option<bool> {
        let rest = parameter.strip_prefix("SMLALL ")?.trim_end();
        if is_end(rest) {
            let list = mem::take(&mut self.pending);
            return Some(!list.is_empty() && crate::shared::set(&mut self.modes, list));
        }
        if let Some(entry) = parse_entry(rest) {
            let same = |e: &SoundModeEntry| e.category == entry.category && e.index == entry.index;
            // The first line again means that a new list has started, and
            // the lines of a list that was cut short are not part of it.
            if self.pending.first().is_some_and(same) {
                self.pending.clear();
            }
            // Any other line that comes again is kept once.
            if self.pending.len() < MAX_MODES && !self.pending.iter().any(same) {
                self.pending.push(entry);
            }
        }
        Some(false)
    }
}

/// Reads `MOV020Dolby Surround`: a group, three digits and the name.
fn parse_entry(text: &str) -> Option<SoundModeEntry> {
    let category = SoundModeCategory::from_code(text.get(..3)?)?;
    let digits = text.get(3..6)?;
    if !digits.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    let index = digits.parse().ok()?;
    let name = text.get(6..)?.trim();
    (!name.is_empty()).then(|| SoundModeEntry {
        category,
        index,
        name: name.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feed(list: &mut SoundModeList, lines: &[&str]) -> Vec<Option<bool>> {
        lines.iter().map(|line| list.apply_op(line)).collect()
    }

    #[test]
    fn the_list_changes_at_the_end_line() {
        let mut list = SoundModeList::default();
        let results = feed(
            &mut list,
            &[
                "SMLALL MOV011Stereo",
                "SMLALL MUS080Stereo ",
                "SMLALL PUR250Pure Direct",
            ],
        );
        assert_eq!(results, [Some(false); 3]);
        assert_eq!(list.as_slice(), []);
        assert_eq!(list.apply_op("SMLALL END"), Some(true));
        let names: Vec<_> = list.as_slice().iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Stereo", "Stereo", "Pure Direct"]);
        assert_eq!(list.as_slice()[1].category, SoundModeCategory::Music);
        assert_eq!(list.as_slice()[1].index, 80);
        assert_eq!(list.in_category(SoundModeCategory::Pure).count(), 1);
    }

    #[test]
    fn a_list_that_was_cut_short_leaves_nothing_in_the_next_one() {
        let mut list = SoundModeList::default();
        feed(&mut list, &["SMLALL MOV001Stereo", "SMLALL MOV002Matrix"]);
        feed(&mut list, &["SMLALL MOV001Stereo", "SMLALL END"]);
        assert_eq!(list.as_slice().len(), 1);
        assert_eq!(list.as_slice()[0].name, "Stereo");
    }

    #[test]
    fn the_same_index_in_two_groups_is_two_modes_and_signs_are_not_digits() {
        let mut list = SoundModeList::default();
        feed(
            &mut list,
            &[
                "SMLALL MOV011Stereo",
                "SMLALL MUS011Jazz Club",
                "SMLALL MOV+12Matrix",
                "SMLALL END",
            ],
        );
        let names: Vec<_> = list.as_slice().iter().map(|m| m.name.as_str()).collect();
        assert_eq!(names, ["Stereo", "Jazz Club"]);
    }

    #[test]
    fn the_number_of_modes_is_limited() {
        let mut list = SoundModeList::default();
        for index in 0..MAX_MODES + 50 {
            list.apply_op(&format!("SMLALL MOV{index:03}Mode {index}"));
        }
        assert_eq!(list.apply_op("SMLALL END"), Some(true));
        assert_eq!(list.as_slice().len(), MAX_MODES);
        assert_eq!(list.as_slice()[MAX_MODES - 1].name, "Mode 255");
    }

    #[test]
    fn the_same_list_again_is_no_change() {
        let mut list = SoundModeList::default();
        feed(&mut list, &["SMLALL MOV011Stereo", "SMLALL END"]);
        let again = feed(&mut list, &["SMLALL MOV011Stereo", "SMLALL END"]);
        assert_eq!(again, [Some(false), Some(false)]);
    }

    #[test]
    fn a_new_list_replaces_the_old_one() {
        let mut list = SoundModeList::default();
        feed(
            &mut list,
            &[
                "SMLALL MOV011Stereo",
                "SMLALL MOV020Dolby Surround",
                "SMLALL END",
            ],
        );
        let results = feed(&mut list, &["SMLALL MOV011Stereo", "SMLALL END"]);
        assert_eq!(results, [Some(false), Some(true)]);
        assert_eq!(list.as_slice().len(), 1);
    }

    #[test]
    fn a_repeated_index_is_kept_once() {
        let mut list = SoundModeList::default();
        feed(
            &mut list,
            &["SMLALL MOV011Stereo", "SMLALL MOV011Stereo", "SMLALL END"],
        );
        assert_eq!(list.as_slice().len(), 1);
    }

    #[test]
    fn a_repeated_later_line_loses_nothing() {
        let names = |list: &SoundModeList| -> Vec<String> {
            list.as_slice().iter().map(|e| e.name.clone()).collect()
        };
        let (a, b, c) = (
            "SMLALL MOV011Stereo",
            "SMLALL MOV020Dolby Surround",
            "SMLALL MUS030Rock Arena",
        );
        let mut list = SoundModeList::default();
        feed(&mut list, &[a, b, b, "SMLALL END"]);
        assert_eq!(names(&list), ["Stereo", "Dolby Surround"]);
        // Two answers at the same time: each line comes twice.
        let mut list = SoundModeList::default();
        let results = feed(&mut list, &[a, a, b, b, c, c, "SMLALL END", "SMLALL END"]);
        assert_eq!(results[6..], [Some(true), Some(false)]);
        assert_eq!(names(&list), ["Stereo", "Dolby Surround", "Rock Arena"]);
    }

    #[test]
    fn bad_lines_are_skipped() {
        let mut list = SoundModeList::default();
        let results = feed(
            &mut list,
            &[
                "SMLALL XXX011Stereo",
                "SMLALL MOV01",
                "SMLALL MOVabcStereo",
                "SMLALL MOV011   ",
                "SMLALL END",
            ],
        );
        assert_eq!(results, [Some(false); 5]);
        assert_eq!(list.as_slice(), []);
    }

    #[test]
    fn other_lines_are_not_sound_modes() {
        let mut list = SoundModeList::default();
        assert_eq!(list.apply_op("DLSSL1NAME Cinema"), None);
        assert_eq!(list.apply_op("SML 011Stereo"), None);
        assert_eq!(list.apply_op("STS 0000"), None);
    }

    fn entry(category: SoundModeCategory, name: &str) -> SoundModeEntry {
        SoundModeEntry {
            category,
            index: 1,
            name: name.to_owned(),
        }
    }

    #[test]
    fn the_modes_of_the_a10h_have_a_code() {
        use SoundModeCategory::{Game, Movie, Music, Pure};
        let list = [
            (Movie, "Stereo", "STEREO"),
            (Movie, "Dolby Surround", "DOLBY DIGITAL"),
            (Movie, "DTS Neural:X", "DTS SURROUND"),
            (Movie, "AURO-3D", "AURO3D"),
            (Movie, "AURO Surround", "AURO2DSURR"),
            (Movie, "Multi Ch In", "MULTI CH IN"),
            (Movie, "Multi Ch Stereo", "MCH STEREO"),
            (Movie, "Mono Movie", "MONO MOVIE"),
            (Music, "Dolby Surround", "DOLBY DIGITAL"),
            (Music, "Rock Arena", "ROCK ARENA"),
            (Music, "Jazz Club", "JAZZ CLUB"),
            (Music, "Matrix", "MATRIX"),
            (Game, "Video Game", "VIDEO GAME"),
            (Pure, "Direct", "DIRECT"),
            (Pure, "Pure Direct", "PURE DIRECT"),
        ];
        for (category, name, code) in list {
            assert_eq!(entry(category, name).code(), Some(code), "{name}");
        }
    }

    #[test]
    fn case_and_spaces_in_a_name_do_not_matter_and_an_unknown_name_has_no_code() {
        let movie = SoundModeCategory::Movie;
        assert_eq!(
            entry(movie, "  dolby   SURROUND ").code(),
            Some("DOLBY DIGITAL")
        );
        assert_eq!(entry(movie, "Something New").code(), None);
        assert_eq!(entry(movie, "").code(), None);
        assert_eq!(entry(movie, "Stereo").group(), Some(SoundModeGroup::Stereo));
        // A known group without a sound mode code.
        let all_zone = entry(movie, "All Zone Stereo");
        assert_eq!(all_zone.group(), Some(SoundModeGroup::AllZoneStereo));
        assert_eq!(all_zone.code(), None);
    }

    #[test]
    fn a_list_name_gives_its_group_without_an_entry() {
        assert_eq!(
            SoundModeGroup::from_list_name(" dolby  surround"),
            Some(SoundModeGroup::DolbyDigital)
        );
        assert_eq!(SoundModeGroup::from_list_name("Dolby Atmos"), None);
        // A group code that is not also a list name.
        assert_eq!(SoundModeGroup::from_list_name("MCH STEREO"), None);
    }

    /// The list of the AVC-A10H with a multichannel input.
    fn a10h_list() -> SoundModeList {
        let mut list = SoundModeList::default();
        feed(
            &mut list,
            &[
                "SMLALL MOV011Stereo",
                "SMLALL MOV020Multi Ch In",
                "SMLALL MOV030Multi Ch Stereo",
                "SMLALL MUS040Stereo",
                "SMLALL MUS050Multi Ch In",
                "SMLALL MUS060Multi Ch Stereo",
                "SMLALL GAM070Stereo",
                "SMLALL GAM080Multi Ch In",
                "SMLALL GAM090Multi Ch Stereo",
                "SMLALL PUR100Direct",
                "SMLALL PUR110Pure Direct",
                "SMLALL END",
            ],
        );
        list
    }

    #[test]
    fn the_reported_modes_of_the_a10h_find_their_entry() {
        let list = a10h_list();
        for (raw, index, name) in [
            ("STEREO", 11, "Stereo"),
            ("MULTI CH IN", 20, "Multi Ch In"),
            ("MULTI CH IN 7.1", 20, "Multi Ch In"),
            ("MCH STEREO", 30, "Multi Ch Stereo"),
            ("DIRECT", 100, "Direct"),
            ("PURE DIRECT", 110, "Pure Direct"),
        ] {
            let entry = list.entry_for(raw).unwrap_or_else(|| panic!("{raw}"));
            assert_eq!((entry.index, entry.name.as_str()), (index, name), "{raw}");
        }
    }

    #[test]
    fn a_mode_that_is_not_in_the_list_has_no_entry() {
        let list = a10h_list();
        assert_eq!(list.entry_for("DOLBY ATMOS"), None);
        assert_eq!(list.entry_for("SOMETHING NEW"), None);
        assert_eq!(list.entry_for(""), None);
        assert_eq!(SoundModeList::default().entry_for("STEREO"), None);
    }

    #[test]
    fn a_name_finds_only_the_entry_with_its_words() {
        let mut list = SoundModeList::default();
        feed(
            &mut list,
            &[
                "SMLALL MOV011Stereo",
                "SMLALL MOV120Dolby Atmos",
                "SMLALL END",
            ],
        );
        for (raw, index) in [
            ("DOLBY ATMOS", 120),
            (" dolby\tatmos ", 120),
            ("STEREO", 11),
        ] {
            let entry = list.entry_named(raw).unwrap_or_else(|| panic!("{raw:?}"));
            assert_eq!(entry.index, index, "{raw:?}");
            assert_eq!(list.entry_for(raw), Some(entry), "{raw:?}");
        }
        let list = a10h_list();
        // The first of the entries with the same name.
        let first = list
            .entry_named("STEREO")
            .map(|entry| (entry.category, entry.index));
        assert_eq!(first, Some((SoundModeCategory::Movie, 11)));
        // `entry_for` finds these by their group.
        for raw in ["MCH STEREO", "MULTI CH IN 7.1"] {
            assert_eq!(list.entry_named(raw), None, "{raw}");
            assert!(list.entry_for(raw).is_some(), "{raw}");
        }
        assert_eq!(list.entry_named("DOLBY ATMOS"), None);
        assert_eq!(list.entry_named("Multi Ch"), None);
        assert_eq!(list.entry_named(""), None);
        assert_eq!(list.entry_named(" \t"), None);
        assert_eq!(SoundModeList::default().entry_named("STEREO"), None);
    }

    #[test]
    fn a_mode_finds_an_entry_of_its_group() {
        let mut list = SoundModeList::default();
        feed(
            &mut list,
            &[
                "SMLALL MOV011Stereo",
                "SMLALL MOV020Dolby Surround",
                "SMLALL END",
            ],
        );
        let entry = list.entry_for("DOLBY AUDIO - DOLBY SURROUND").unwrap();
        assert_eq!(entry.name, "Dolby Surround");
    }

    #[test]
    fn spaces_in_a_name_of_the_list_do_not_matter() {
        let mut list = SoundModeList::default();
        feed(&mut list, &["SMLALL MOV011Something  New", "SMLALL END"]);
        assert_eq!(list.entry_for("SOMETHING NEW").unwrap().index, 11);
    }

    #[test]
    fn each_reported_name_has_its_list_name_before_the_list_arrives() {
        let list = SoundModeList::default();
        for (reported, name) in REPORTED_NAMES {
            assert_eq!(list.name_for(reported), Some(name), "{reported}");
            assert_eq!(list.name_for(&reported.to_lowercase()), Some(name));
        }
        assert_eq!(list.name_for(" mch  stereo "), Some("Multi Ch Stereo"));
    }

    #[test]
    fn the_list_spelling_wins() {
        let mut list = SoundModeList::default();
        feed(
            &mut list,
            &[
                "SMLALL MOV011STEREO",
                "SMLALL MOV030multi ch stereo",
                "SMLALL END",
            ],
        );
        assert_eq!(list.name_for("Stereo"), Some("STEREO"));
        assert_eq!(list.name_for("MCH STEREO"), Some("multi ch stereo"));
        assert_eq!(a10h_list().name_for("MCH STEREO"), Some("Multi Ch Stereo"));
    }

    #[test]
    fn an_entry_of_the_group_in_other_words_gives_none() {
        let mut list = SoundModeList::default();
        feed(
            &mut list,
            &["SMLALL MOV030Multi Channel Stereo", "SMLALL END"],
        );
        assert_eq!(list.name_for("MCH STEREO"), None);
        assert_eq!(
            list.name_for("MULTI CHANNEL STEREO"),
            Some("Multi Channel Stereo")
        );
        // No entry of the stereo group.
        assert_eq!(list.name_for("STEREO"), Some("Stereo"));
    }

    #[test]
    fn the_list_of_another_input_leaves_the_built_in_name() {
        let mut list = SoundModeList::default();
        feed(
            &mut list,
            &[
                "SMLALL MOV011Stereo",
                "SMLALL MOV021Dolby Atmos",
                "SMLALL MOV030Multi Ch Stereo",
                "SMLALL END",
            ],
        );
        assert_eq!(list.name_for("MULTI CH IN"), Some("Multi Ch In"));
        assert_eq!(list.name_for("PURE DIRECT"), Some("Pure Direct"));
    }

    #[test]
    fn a_list_name_has_the_group_of_its_reported_mode() {
        for (reported, name) in REPORTED_NAMES {
            if let Some(group) = SoundModeGroup::from_list_name(name) {
                assert_eq!(
                    SoundModeGroup::from_raw(reported),
                    Some(group),
                    "{reported}"
                );
            }
        }
        // Dolby Atmos has no group of its own in the list names.
        assert_eq!(SoundModeGroup::from_list_name("Dolby Atmos"), None);
    }

    #[test]
    fn another_mode_of_the_same_group_leaves_the_built_in_name() {
        let mut list = SoundModeList::default();
        feed(
            &mut list,
            &[
                "SMLALL MOV011Stereo",
                "SMLALL MOV020Dolby Surround",
                "SMLALL END",
            ],
        );
        assert_eq!(list.name_for("DOLBY ATMOS"), Some("Dolby Atmos"));
    }

    #[test]
    fn an_unknown_mode_has_no_list_name() {
        let empty = SoundModeList::default();
        for raw in ["DOLBY AUDIO-DSUR", "", " ", "MCH", "PURE", "STEREO STEREO"] {
            assert_eq!(empty.name_for(raw), None, "{raw:?}");
            assert_eq!(a10h_list().name_for(raw), None, "{raw:?}");
        }
    }
}
