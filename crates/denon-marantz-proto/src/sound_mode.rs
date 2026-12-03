//! Sound mode groups and the raw modes reported by receivers.

use crate::telnet::Query;

code_enum! {
    /// Sound mode group. The code is the name of the group. See
    /// [`SoundModeGroup::select_code`] for the name that selects it.
    pub enum SoundModeGroup {
        Music = "MUSIC", "MUSIC";
        Movie = "MOVIE", "MOVIE";
        Game = "GAME", "GAME";
        Auto = "AUTO", "AUTO";
        Standard = "STANDARD", "STANDARD";
        Virtual = "VIRTUAL", "VIRTUAL";
        Matrix = "MATRIX", "MATRIX";
        RockArena = "ROCK ARENA", "ROCK ARENA";
        JazzClub = "JAZZ CLUB", "JAZZ CLUB";
        VideoGame = "VIDEO GAME", "VIDEO GAME";
        MonoMovie = "MONO MOVIE", "MONO MOVIE";
        SuperStadium = "SUPER STADIUM", "SUPER STADIUM";
        ClassicConcert = "CLASSIC CONCERT", "CLASSIC CONCERT";
        WideScreen = "WIDE SCREEN", "WIDE SCREEN";
        Direct = "DIRECT", "DIRECT";
        PureDirect = "PURE DIRECT", "PURE DIRECT";
        DolbyDigital = "DOLBY DIGITAL", "DOLBY DIGITAL";
        DtsSurround = "DTS SURROUND", "DTS SURROUND";
        Auro3d = "AURO3D", "AURO3D";
        Auro2dSurround = "AURO2DSURR", "AURO2DSURR";
        McHStereo = "MCH STEREO", "MCH STEREO";
        MultiChIn = "MULTI CH IN", "MULTI CH IN";
        Stereo = "STEREO", "STEREO";
        AllZoneStereo = "ALL ZONE STEREO", "ALL ZONE STEREO";
    }
}

/// Raw sound modes in upper case with single spaces.
///
/// Between the Dolby and DTS groups, the decoder in the name decides. Without
/// a Dolby or DTS decoder, the upmixer or virtualizer decides. MPEG modes with
/// neither are in the Dolby group. The music, cinema and game forms of these
/// modes are in the Music, Movie and Game groups.
static RAW_MODES: [(&str, SoundModeGroup); 226] = [
    ("MUSIC", SoundModeGroup::Music),
    ("AAC+NEO:X M", SoundModeGroup::Music),
    ("AAC+PL2X M", SoundModeGroup::Music),
    ("DOLBY D +NEO:X M", SoundModeGroup::Music),
    ("DOLBY D+ +NEO:X M", SoundModeGroup::Music),
    ("DOLBY D+ +PL2X M", SoundModeGroup::Music),
    ("DOLBY D+NEO:X M", SoundModeGroup::Music),
    ("DOLBY D+PL2X M", SoundModeGroup::Music),
    ("DOLBY HD+NEO:X M", SoundModeGroup::Music),
    ("DOLBY HD+PL2X M", SoundModeGroup::Music),
    ("DOLBY PL2 M", SoundModeGroup::Music),
    ("DOLBY PL2 MUSIC", SoundModeGroup::Music),
    ("DOLBY PL2 X MUSIC", SoundModeGroup::Music),
    ("DOLBY PL2X M", SoundModeGroup::Music),
    ("DOLBY PLII MS", SoundModeGroup::Music),
    ("DTS HD+NEO:X M", SoundModeGroup::Music),
    ("DTS HD+PL2X M", SoundModeGroup::Music),
    ("DTS NEO:6 M", SoundModeGroup::Music),
    ("DTS NEO:6 MUSIC", SoundModeGroup::Music),
    ("DTS NEO:X M", SoundModeGroup::Music),
    ("DTS NEO:X MUSIC", SoundModeGroup::Music),
    ("DTS+NEO:X M", SoundModeGroup::Music),
    ("DTS+PL2X M", SoundModeGroup::Music),
    ("M CH IN+NEO:X M", SoundModeGroup::Music),
    ("M CH IN+PL2X M", SoundModeGroup::Music),
    ("NEO:6 M DSX", SoundModeGroup::Music),
    ("PL2 M DSX", SoundModeGroup::Music),
    ("PLII MUSIC", SoundModeGroup::Music),
    ("PLIIX MUSIC", SoundModeGroup::Music),
    ("MOVIE", SoundModeGroup::Movie),
    ("AAC+NEO:X C", SoundModeGroup::Movie),
    ("AAC+PL2X C", SoundModeGroup::Movie),
    ("DOLBY D +NEO:X C", SoundModeGroup::Movie),
    ("DOLBY D+ +NEO:X C", SoundModeGroup::Movie),
    ("DOLBY D+ +PL2X C", SoundModeGroup::Movie),
    ("DOLBY D+NEO:X C", SoundModeGroup::Movie),
    ("DOLBY D+PL2X C", SoundModeGroup::Movie),
    ("DOLBY HD+NEO:X C", SoundModeGroup::Movie),
    ("DOLBY HD+PL2X C", SoundModeGroup::Movie),
    ("DOLBY PL2 C", SoundModeGroup::Movie),
    ("DOLBY PL2 CINEMA", SoundModeGroup::Movie),
    ("DOLBY PL2 MOVIE", SoundModeGroup::Movie),
    ("DOLBY PL2 X MOVIE", SoundModeGroup::Movie),
    ("DOLBY PL2X C", SoundModeGroup::Movie),
    ("DOLBY PLII MOVIE", SoundModeGroup::Movie),
    ("DOLBY PLII MV", SoundModeGroup::Movie),
    ("DTS HD+NEO:X C", SoundModeGroup::Movie),
    ("DTS HD+PL2X C", SoundModeGroup::Movie),
    ("DTS NEO:6 C", SoundModeGroup::Movie),
    ("DTS NEO:6 CINEMA", SoundModeGroup::Movie),
    ("DTS NEO:X C", SoundModeGroup::Movie),
    ("DTS NEO:X CINEMA", SoundModeGroup::Movie),
    ("DTS+NEO:X C", SoundModeGroup::Movie),
    ("DTS+PL2X C", SoundModeGroup::Movie),
    ("M CH IN+NEO:X C", SoundModeGroup::Movie),
    ("M CH IN+PL2X C", SoundModeGroup::Movie),
    ("NEO:6 C DSX", SoundModeGroup::Movie),
    ("PL2 C DSX", SoundModeGroup::Movie),
    ("PLII CINEMA", SoundModeGroup::Movie),
    ("PLII MOVIE", SoundModeGroup::Movie),
    ("PLIIX CINEMA", SoundModeGroup::Movie),
    ("GAME", SoundModeGroup::Game),
    ("AAC+NEO:X G", SoundModeGroup::Game),
    ("DOLBY D +NEO:X G", SoundModeGroup::Game),
    ("DOLBY D+ +NEO:X G", SoundModeGroup::Game),
    ("DOLBY D+NEO:X G", SoundModeGroup::Game),
    ("DOLBY HD+NEO:X G", SoundModeGroup::Game),
    ("DOLBY PL2 G", SoundModeGroup::Game),
    ("DOLBY PL2 GAME", SoundModeGroup::Game),
    ("DOLBY PL2 X GAME", SoundModeGroup::Game),
    ("DOLBY PL2X G", SoundModeGroup::Game),
    ("DOLBY PLII GAME", SoundModeGroup::Game),
    ("DOLBY PLII GM", SoundModeGroup::Game),
    ("DTS HD+NEO:X G", SoundModeGroup::Game),
    ("DTS NEO:X G", SoundModeGroup::Game),
    ("DTS+NEO:X G", SoundModeGroup::Game),
    ("M CH IN+NEO:X G", SoundModeGroup::Game),
    ("PL2 G DSX", SoundModeGroup::Game),
    ("PLII GAME", SoundModeGroup::Game),
    ("AUTO", SoundModeGroup::Auto),
    ("STANDARD", SoundModeGroup::Standard),
    // Older tables had these names in place of AUTO and STANDARD. No receiver
    // is known to send them. They are kept in case one does.
    ("NONE", SoundModeGroup::Auto),
    ("NONE2", SoundModeGroup::Standard),
    ("VIRTUAL", SoundModeGroup::Virtual),
    ("MATRIX", SoundModeGroup::Matrix),
    ("ROCK ARENA", SoundModeGroup::RockArena),
    ("JAZZ CLUB", SoundModeGroup::JazzClub),
    ("VIDEO GAME", SoundModeGroup::VideoGame),
    ("MONO MOVIE", SoundModeGroup::MonoMovie),
    ("SUPER STADIUM", SoundModeGroup::SuperStadium),
    ("CLASSIC CONCERT", SoundModeGroup::ClassicConcert),
    ("WIDE SCREEN", SoundModeGroup::WideScreen),
    ("DIRECT", SoundModeGroup::Direct),
    ("DSD DIRECT", SoundModeGroup::Direct),
    ("PURE_DIRECT", SoundModeGroup::PureDirect),
    ("PURE DIRECT", SoundModeGroup::PureDirect),
    ("DSD PURE DIRECT", SoundModeGroup::PureDirect),
    ("AAC+DOLBY EX", SoundModeGroup::DolbyDigital),
    ("AAC+DS", SoundModeGroup::DolbyDigital),
    ("AAC+DSUR", SoundModeGroup::DolbyDigital),
    ("AAC+PL2Z H", SoundModeGroup::DolbyDigital),
    ("DOLBY ATMOS", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO - DD + DSUR", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO - DD + NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO - DD+ + DSUR", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO - DD+ + NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO - DOLBY DIGITAL", SoundModeGroup::DolbyDigital),
    (
        "DOLBY AUDIO - DOLBY DIGITAL PLUS",
        SoundModeGroup::DolbyDigital,
    ),
    ("DOLBY AUDIO - DOLBY SURROUND", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO - DOLBY TRUEHD", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO - TRUEHD + DSUR", SoundModeGroup::DolbyDigital),
    (
        "DOLBY AUDIO - TRUEHD + NEURAL:X",
        SoundModeGroup::DolbyDigital,
    ),
    ("DOLBY AUDIO-DD", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO-DD+", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO-DD+ +DSUR", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO-DD+ +NERUAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO-DD+ +NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO-DD+DSUR", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO-DD+NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO-DSUR", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO-TRUEHD", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO-TRUEHD+DSUR", SoundModeGroup::DolbyDigital),
    ("DOLBY AUDIO-TRUEHD+NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY D + +DOLBY SURROUND", SoundModeGroup::DolbyDigital),
    ("DOLBY D + DOLBY SURROUND", SoundModeGroup::DolbyDigital),
    ("DOLBY D + NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY D EX", SoundModeGroup::DolbyDigital),
    ("DOLBY D+", SoundModeGroup::DolbyDigital),
    ("DOLBY D+ +DS", SoundModeGroup::DolbyDigital),
    ("DOLBY D+ +EX", SoundModeGroup::DolbyDigital),
    ("DOLBY D+ +NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY D+ +PL2Z H", SoundModeGroup::DolbyDigital),
    ("DOLBY D+DS", SoundModeGroup::DolbyDigital),
    ("DOLBY D+NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY D+PL2Z H", SoundModeGroup::DolbyDigital),
    ("DOLBY DIGITAL", SoundModeGroup::DolbyDigital),
    ("DOLBY DIGITAL +", SoundModeGroup::DolbyDigital),
    ("DOLBY DIGITAL + + NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY DIGITAL + NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY HD", SoundModeGroup::DolbyDigital),
    ("DOLBY HD + DOLBY SURROUND", SoundModeGroup::DolbyDigital),
    ("DOLBY HD+DS", SoundModeGroup::DolbyDigital),
    ("DOLBY HD+EX", SoundModeGroup::DolbyDigital),
    ("DOLBY HD+NEURAL:X", SoundModeGroup::DolbyDigital),
    ("DOLBY HD+PL2Z H", SoundModeGroup::DolbyDigital),
    ("DOLBY PL2Z H", SoundModeGroup::DolbyDigital),
    ("DOLBY PRO LOGIC", SoundModeGroup::DolbyDigital),
    ("DOLBY SURROUND", SoundModeGroup::DolbyDigital),
    ("DOLBY TRUEHD", SoundModeGroup::DolbyDigital),
    ("M CH IN+DOLBY EX", SoundModeGroup::DolbyDigital),
    ("M CH IN+DS", SoundModeGroup::DolbyDigital),
    ("M CH IN+DSUR", SoundModeGroup::DolbyDigital),
    ("M CH IN+PL2Z H", SoundModeGroup::DolbyDigital),
    ("MPEG-H", SoundModeGroup::DolbyDigital),
    ("MPEG2 AAC", SoundModeGroup::DolbyDigital),
    ("MPEG4 AAC", SoundModeGroup::DolbyDigital),
    ("MULTI IN + DOLBY SURROUND", SoundModeGroup::DolbyDigital),
    ("MULTI IN + DSUR", SoundModeGroup::DolbyDigital),
    ("PL DSX", SoundModeGroup::DolbyDigital),
    ("STANDARD(DOLBY)", SoundModeGroup::DolbyDigital),
    ("AAC+NEURAL:X", SoundModeGroup::DtsSurround),
    ("AAC+VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("DTS + DOLBY SURROUND", SoundModeGroup::DtsSurround),
    ("DTS + NEURAL:X", SoundModeGroup::DtsSurround),
    ("DTS + VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("DTS ES 8CH DSCRT", SoundModeGroup::DtsSurround),
    ("DTS ES DSCRT+NEURAL:X", SoundModeGroup::DtsSurround),
    ("DTS ES DSCRT6.1", SoundModeGroup::DtsSurround),
    ("DTS ES MTRX+NEURAL:X", SoundModeGroup::DtsSurround),
    ("DTS ES MTRX6.1", SoundModeGroup::DtsSurround),
    ("DTS EXPRESS", SoundModeGroup::DtsSurround),
    ("DTS HD", SoundModeGroup::DtsSurround),
    ("DTS HD MSTR", SoundModeGroup::DtsSurround),
    ("DTS HD+DS", SoundModeGroup::DtsSurround),
    ("DTS HD+DSUR", SoundModeGroup::DtsSurround),
    ("DTS HD+NEO:6", SoundModeGroup::DtsSurround),
    ("DTS HD+NEURAL:X", SoundModeGroup::DtsSurround),
    ("DTS HD+PL2Z H", SoundModeGroup::DtsSurround),
    ("DTS HD+VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("DTS NEURAL:X", SoundModeGroup::DtsSurround),
    ("DTS SURROUND", SoundModeGroup::DtsSurround),
    ("DTS VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("DTS-HD", SoundModeGroup::DtsSurround),
    ("DTS-HD + DOLBY SURROUND", SoundModeGroup::DtsSurround),
    ("DTS-HD + DSUR", SoundModeGroup::DtsSurround),
    ("DTS-HD + NEURAL:X", SoundModeGroup::DtsSurround),
    ("DTS-HD MSTR", SoundModeGroup::DtsSurround),
    ("DTS:X", SoundModeGroup::DtsSurround),
    ("DTS:X MSTR", SoundModeGroup::DtsSurround),
    ("DTS:X+VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("DTS+DS", SoundModeGroup::DtsSurround),
    ("DTS+DSUR", SoundModeGroup::DtsSurround),
    ("DTS+NEO:6", SoundModeGroup::DtsSurround),
    ("DTS+NEUR", SoundModeGroup::DtsSurround),
    ("DTS+NEURAL:X", SoundModeGroup::DtsSurround),
    ("DTS+PL2Z H", SoundModeGroup::DtsSurround),
    ("DTS+VIRTU", SoundModeGroup::DtsSurround),
    ("DTS+VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("DTS96 ES MTRX", SoundModeGroup::DtsSurround),
    ("DTS96/24", SoundModeGroup::DtsSurround),
    ("IMAX DTS", SoundModeGroup::DtsSurround),
    ("IMAX DTS:X", SoundModeGroup::DtsSurround),
    ("IMAX DTS:X+VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("IMAX DTS+NEURAL:X", SoundModeGroup::DtsSurround),
    ("IMAX DTS+VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("M CH IN+NEURAL:X", SoundModeGroup::DtsSurround),
    ("M CH IN+VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("MAX DTS+VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("MULTI IN + NEURAL:X", SoundModeGroup::DtsSurround),
    ("MULTI IN + VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("NEURAL", SoundModeGroup::DtsSurround),
    ("NEURAL:X", SoundModeGroup::DtsSurround),
    ("STANDARD(DTS)", SoundModeGroup::DtsSurround),
    ("VIRTUAL:X", SoundModeGroup::DtsSurround),
    ("AURO-3D", SoundModeGroup::Auro3d),
    ("AURO3D", SoundModeGroup::Auro3d),
    ("AURO-2D SURROUND", SoundModeGroup::Auro2dSurround),
    ("AURO2DSURR", SoundModeGroup::Auro2dSurround),
    ("MCH STEREO", SoundModeGroup::McHStereo),
    ("MULTI CH STEREO", SoundModeGroup::McHStereo),
    ("MULTI_CH_STEREO", SoundModeGroup::McHStereo),
    ("MULTI CH IN", SoundModeGroup::MultiChIn),
    ("MULTI CH IN 7.1", SoundModeGroup::MultiChIn),
    ("7.1IN", SoundModeGroup::MultiChIn),
    ("STEREO", SoundModeGroup::Stereo),
    ("ALL ZONE STEREO", SoundModeGroup::AllZoneStereo),
];

impl SoundModeGroup {
    /// The name to send with `MS` to select a mode of this group, for
    /// example `DOLBY DIGITAL`. `None` for [`Self::AllZoneStereo`]: it has no
    /// `MS` command, see [`Command::AllZoneStereo`](crate::telnet::Command::AllZoneStereo).
    ///
    /// The raw sound mode that the receiver reports, for example
    /// `DOLBY AUDIO-DSUR`, is not a command. Use [`Self::from_raw`] and then
    /// this method to select its group again. The receiver chooses the mode
    /// in the group, so the raw sound mode that it reports then can differ.
    #[must_use]
    pub const fn select_code(self) -> Option<&'static str> {
        match self {
            Self::AllZoneStereo => None,
            _ => Some(self.code()),
        }
    }

    /// The group whose [`Self::select_code`] is `code`. Case and extra
    /// spaces do not matter. `None` for an unknown code and for
    /// [`Self::AllZoneStereo`], which has no select code. [`Self::from_code`]
    /// reads the exact code, also of [`Self::AllZoneStereo`].
    #[must_use]
    pub fn from_select_code(code: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|group| {
            group
                .select_code()
                .is_some_and(|select| words_eq_ignore_case(select, code))
        })
    }

    /// Finds the group of a raw sound mode reported by the receiver.
    #[must_use]
    pub fn from_raw(raw: &str) -> Option<Self> {
        RAW_MODES
            .iter()
            .find(|(mode, _)| words_eq_ignore_case(mode, raw))
            .map(|&(_, group)| group)
    }

    /// Raw sound modes known for this group.
    pub fn raw_modes(self) -> impl Iterator<Item = &'static str> {
        RAW_MODES
            .iter()
            .filter(move |&&(_, group)| group == self)
            .map(|&(mode, _)| mode)
    }

    /// Guesses the group of an unknown raw sound mode from words in its name.
    /// The checks run in this order: `DTS`, `DOLBY`, `NEURAL` or `VIRTUAL:X`
    /// (DTS Surround), `MUSIC`, `AURO`, `MOVIE` or `CINEMA`.
    #[must_use]
    pub fn guess_from_raw(raw: &str) -> Option<Self> {
        let has = |word: &str| contains_ignore_case(raw, word);
        if has("DTS") {
            Some(Self::DtsSurround)
        } else if has("DOLBY") {
            Some(Self::DolbyDigital)
        } else if has("NEURAL") || has("VIRTUAL:X") {
            Some(Self::DtsSurround)
        } else if has("MUSIC") {
            Some(Self::Music)
        } else if has("AURO") {
            Some(Self::Auro3d)
        } else if has("MOVIE") || has("CINEMA") {
            Some(Self::Movie)
        } else {
            None
        }
    }
}

/// The sound mode settings that a receiver answers in a sound mode, see
/// [`SoundModeUse::answers`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SoundModeUse(ModeKind);

/// The kinds of sound modes that differ in [`SoundModeUse::answers`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ModeKind {
    /// No sound mode, or one that this library does not know.
    Unknown,
    /// A mode with a room size: Rock Arena, Jazz Club, Mono Movie, Video Game,
    /// Super Stadium, Classic Concert, Wide Screen and the Auro modes.
    RoomSize,
    /// A Dolby `PLII` Music mode.
    ProLogicMusic,
    /// A DTS Neo:6 Music mode.
    Neo6Music,
    /// A DTS Neo:X Music mode.
    NeoXMusic,
    /// Any other known mode.
    Other,
}

impl SoundModeUse {
    /// The use of the raw sound mode as the receiver reports it with `MS`,
    /// for example [`ZoneState::sound_mode`](crate::ZoneState::sound_mode).
    /// `None` and a mode that [`SoundModeGroup::from_raw`] does not know give
    /// a use that answers all queries.
    #[must_use]
    pub fn of(sound_mode: Option<&str>) -> Self {
        use SoundModeGroup as G;
        let Some(raw) = sound_mode else {
            return Self(ModeKind::Unknown);
        };
        let has = |word: &str| contains_ignore_case(raw, word);
        Self(match SoundModeGroup::from_raw(raw) {
            None => ModeKind::Unknown,
            Some(
                G::RockArena
                | G::JazzClub
                | G::MonoMovie
                | G::VideoGame
                | G::SuperStadium
                | G::ClassicConcert
                | G::WideScreen
                | G::Auro3d
                | G::Auro2dSurround,
            ) => ModeKind::RoomSize,
            Some(G::Music) if has("PL2") || has("PLII") => ModeKind::ProLogicMusic,
            Some(G::Music) if has("NEO:6") => ModeKind::Neo6Music,
            Some(G::Music) if has("NEO:X") => ModeKind::NeoXMusic,
            Some(_) => ModeKind::Other,
        })
    }

    /// Returns false if the receiver does not answer the query in this sound
    /// mode:
    ///
    /// - `PSRSZ` (room size): only in Rock Arena, Jazz Club, Mono Movie, Video
    ///   Game, Super Stadium, Classic Concert, Wide Screen and the Auro modes.
    /// - `PSPAN`, `PSDIM` and `PSCEN`: only in Dolby `PLII` Music.
    /// - `PSCEI`: only in DTS Neo:6 Music.
    /// - `PSCEG`: only in DTS Neo:X Music.
    /// - `PSCLV`: in no known mode. The specs do not say which modes use it.
    /// - `PSCEW`: in no known mode. No spec has it. A receiver answers either
    ///   `PSCEN` or `PSCEW` for the center width.
    ///
    /// True for all other queries, and for all queries if the sound mode is
    /// not known.
    #[must_use]
    pub const fn answers(self, query: Query) -> bool {
        matches!(self.0, ModeKind::Unknown) || self.surely_answers(query)
    }

    /// As [`SoundModeUse::answers`], but false for the queries that depend on
    /// the sound mode if the sound mode is not known.
    #[must_use]
    pub const fn surely_answers(self, query: Query) -> bool {
        !matches!(mode_answers(self.0, query), Some(false))
    }
}

/// Whether the receiver answers the query in this kind of sound mode. `None`
/// if the query does not depend on the sound mode. `Some(false)` for each
/// query that depends on it if the sound mode is not known.
const fn mode_answers(kind: ModeKind, query: Query) -> Option<bool> {
    Some(match query {
        Query::RoomSize => matches!(kind, ModeKind::RoomSize),
        Query::Panorama | Query::Dimension | Query::CenterWidth => {
            matches!(kind, ModeKind::ProLogicMusic)
        }
        Query::CenterImage => matches!(kind, ModeKind::Neo6Music),
        Query::CenterGain => matches!(kind, ModeKind::NeoXMusic),
        Query::CenterLevel | Query::CenterWidthCew => false,
        _ => return None,
    })
}

/// Returns true if `text` has `word`, ignoring ASCII case.
fn contains_ignore_case(text: &str, word: &str) -> bool {
    text.as_bytes()
        .windows(word.len())
        .any(|part| part.eq_ignore_ascii_case(word.as_bytes()))
}

/// Compares the words, ignoring ASCII case and the white space around them.
pub(crate) fn words_eq_ignore_case(expected: &str, actual: &str) -> bool {
    let mut expected = expected.split_ascii_whitespace();
    let mut actual = actual.split_ascii_whitespace();
    loop {
        match (expected.next(), actual.next()) {
            (Some(e), Some(a)) if e.eq_ignore_ascii_case(a) => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_select_code_finds_each_group_with_a_code() {
        for &group in SoundModeGroup::ALL {
            let found = group
                .select_code()
                .and_then(SoundModeGroup::from_select_code);
            let expected = group.select_code().map(|_| group);
            assert_eq!(found, expected, "{group:?}");
        }
        assert_eq!(
            SoundModeGroup::from_select_code(" dolby  Digital "),
            Some(SoundModeGroup::DolbyDigital)
        );
        assert_eq!(SoundModeGroup::from_select_code("ALL ZONE STEREO"), None);
        assert_eq!(SoundModeGroup::from_select_code("DOLBY"), None);
        assert_eq!(SoundModeGroup::from_select_code(""), None);
    }

    #[test]
    fn words_compare_without_case_and_extra_space() {
        assert!(words_eq_ignore_case("Dolby Atmos", "DOLBY  ATMOS"));
        assert!(words_eq_ignore_case("Dolby  Atmos", "dolby\tatmos "));
        assert!(!words_eq_ignore_case("Dolby Atmos", "Dolby"));
        assert!(!words_eq_ignore_case("Dolby", "Dolby Atmos"));
    }

    /// The queries that [`SoundModeUse::answers`] can refuse, and `PSCES ?`
    /// that it always answers.
    const MODE_QUERIES: [Query; 9] = [
        Query::RoomSize,
        Query::Panorama,
        Query::Dimension,
        Query::CenterWidth,
        Query::CenterWidthCew,
        Query::CenterImage,
        Query::CenterGain,
        Query::CenterLevel,
        Query::CenterSpread,
    ];

    /// The queries of [`MODE_QUERIES`] that the mode answers.
    fn answered(mode: Option<&str>) -> Vec<Query> {
        let used = SoundModeUse::of(mode);
        MODE_QUERIES
            .into_iter()
            .filter(|query| used.answers(*query))
            .collect()
    }

    #[test]
    fn sound_modes_answer_the_settings_that_they_use() {
        use Query as Q;
        let music = [Q::Panorama, Q::Dimension, Q::CenterWidth];
        for mode in [
            "STEREO",
            "MCH STEREO",
            "MATRIX",
            "NEURAL:X",
            "DOLBY AUDIO-DSUR",
            "DIRECT",
            "VIRTUAL",
            "MUSIC",
            "PL DSX",
        ] {
            assert_eq!(answered(Some(mode)), [Q::CenterSpread], "{mode}");
        }
        for mode in [
            "ROCK ARENA",
            "Jazz  Club",
            "MONO MOVIE",
            "VIDEO GAME",
            "SUPER STADIUM",
            "CLASSIC CONCERT",
            "WIDE SCREEN",
            "AURO3D",
            "AURO2DSURR",
        ] {
            assert_eq!(
                answered(Some(mode)),
                [Q::RoomSize, Q::CenterSpread],
                "{mode}"
            );
        }
        for mode in [
            "DOLBY PL2 M",
            "PLIIX MUSIC",
            "dolby plii ms",
            "DTS+PL2X M",
            "PL2 M DSX",
        ] {
            let mut expected = music.to_vec();
            expected.push(Q::CenterSpread);
            assert_eq!(answered(Some(mode)), expected, "{mode}");
        }
        for mode in ["DTS NEO:6 M", "DTS NEO:6 MUSIC", "NEO:6 M DSX"] {
            assert_eq!(
                answered(Some(mode)),
                [Q::CenterImage, Q::CenterSpread],
                "{mode}"
            );
        }
        for mode in ["DTS NEO:X M", "M CH IN+NEO:X M"] {
            assert_eq!(
                answered(Some(mode)),
                [Q::CenterGain, Q::CenterSpread],
                "{mode}"
            );
        }
        // Movie and game modes of the same decoders do not use the settings.
        for mode in [
            "DOLBY PL2 C",
            "DTS NEO:6 C",
            "DTS NEO:X G",
            "PL2 C DSX",
            "PL2 G DSX",
            "NEO:6 C DSX",
        ] {
            assert_eq!(answered(Some(mode)), [Q::CenterSpread], "{mode}");
        }
    }

    #[test]
    fn an_unknown_sound_mode_answers_all() {
        for mode in [None, Some(""), Some("NEW MODE"), Some("ROCK ARENA X")] {
            assert_eq!(answered(mode), MODE_QUERIES, "{mode:?}");
        }
    }

    #[test]
    fn an_unknown_sound_mode_surely_answers_only_the_others() {
        let used = SoundModeUse::of(Some("NEW MODE"));
        for query in MODE_QUERIES {
            let surely = query == Query::CenterSpread;
            assert_eq!(used.surely_answers(query), surely, "{query:?}");
        }
        assert!(used.surely_answers(Query::Mute));
        // A known mode surely answers what it answers.
        let stereo = SoundModeUse::of(Some("STEREO"));
        for query in MODE_QUERIES {
            assert_eq!(
                stereo.surely_answers(query),
                stereo.answers(query),
                "{query:?}"
            );
        }
    }

    #[test]
    fn all_zone_stereo_has_no_select_code() {
        use SoundModeGroup as G;
        for &group in G::ALL {
            let expected = match group {
                G::AllZoneStereo => None,
                _ => Some(group.code()),
            };
            assert_eq!(group.select_code(), expected, "{group:?}");
        }
        let select = |raw| G::from_raw(raw).and_then(G::select_code);
        assert_eq!(select("DOLBY AUDIO-DSUR"), Some("DOLBY DIGITAL"));
        assert_eq!(select("NEURAL:X"), Some("DTS SURROUND"));
        assert_eq!(select("AURO-3D"), Some("AURO3D"));
        assert_eq!(select("MULTI CH IN 7.1"), Some("MULTI CH IN"));
        assert_eq!(select("ALL ZONE STEREO"), None);
    }

    #[test]
    fn groups_round_trip() {
        for &group in SoundModeGroup::ALL {
            assert_eq!(SoundModeGroup::from_code(group.code()), Some(group));
        }
        assert_eq!(SoundModeGroup::ALL.len(), 24);
    }

    #[test]
    fn every_raw_mode_finds_its_group() {
        for &(mode, group) in &RAW_MODES {
            assert_eq!(SoundModeGroup::from_raw(mode), Some(group), "{mode}");
            assert!(group.raw_modes().any(|m| m == mode));
        }
    }

    #[test]
    fn raw_mode_known_answers() {
        use SoundModeGroup as G;
        assert_eq!(G::from_raw("DOLBY ATMOS"), Some(G::DolbyDigital));
        assert_eq!(G::from_raw("DTS:X MSTR"), Some(G::DtsSurround));
        assert_eq!(G::from_raw("PURE_DIRECT"), Some(G::PureDirect));
        assert_eq!(G::from_raw("MULTI_CH_STEREO"), Some(G::McHStereo));
        assert_eq!(G::from_raw("PL2 C DSX"), Some(G::Movie));
        assert_eq!(G::from_raw("PL2 M DSX"), Some(G::Music));
        assert_eq!(G::from_raw("PL2 G DSX"), Some(G::Game));
        assert_eq!(G::from_raw("NEO:6 C DSX"), Some(G::Movie));
        assert_eq!(G::from_raw("NEO:6 M DSX"), Some(G::Music));
        assert_eq!(G::from_raw("PL DSX"), Some(G::DolbyDigital));
        assert_eq!(G::from_raw("AUDYSSEY DSX"), None);
        assert_eq!(G::from_raw("STEREO"), Some(G::Stereo));
        assert_eq!(G::from_raw("AAC+NEURAL:X"), Some(G::DtsSurround));
        assert_eq!(G::from_raw("NEURAL"), Some(G::DtsSurround));
        assert_eq!(G::from_raw("MULTI IN + NEURAL:X"), Some(G::DtsSurround));
        assert_eq!(G::from_raw("MULTI IN + VIRTUAL:X"), Some(G::DtsSurround));
        assert_eq!(G::from_raw("MULTI CH IN"), Some(G::MultiChIn));
        assert_eq!(G::from_raw("MULTI CH IN 7.1"), Some(G::MultiChIn));
        assert_eq!(G::from_raw("DSD DIRECT"), Some(G::Direct));
        assert_eq!(G::from_raw("DSD PURE DIRECT"), Some(G::PureDirect));
        assert_eq!(G::from_raw("7.1IN"), Some(G::MultiChIn));
        assert_eq!(G::from_raw("DOLBY HD+NEURAL:X"), Some(G::DolbyDigital));
        assert_eq!(G::from_raw("M CH IN+DS"), Some(G::DolbyDigital));
        assert_eq!(G::from_raw("DTS HD+DS"), Some(G::DtsSurround));
        for group in [G::Movie, G::Music, G::Game, G::Auto, G::Standard] {
            assert_eq!(G::from_raw(group.code()), Some(group));
        }
    }

    #[test]
    fn raw_mode_matching_ignores_case_and_extra_spaces() {
        use SoundModeGroup as G;
        assert_eq!(
            G::from_raw("dolby audio - dd+   + dsur"),
            Some(G::DolbyDigital)
        );
        assert_eq!(G::from_raw("  Jazz  Club "), Some(G::JazzClub));
        assert_eq!(G::from_raw("None"), Some(G::Auto));
        assert_eq!(G::from_raw("NONE2"), Some(G::Standard));
        assert_eq!(G::from_raw(""), None);
        assert_eq!(G::from_raw("JAZZ"), None);
        assert_eq!(G::from_raw("JAZZ CLUB X"), None);
    }

    #[test]
    fn guess_checks_words_in_a_fixed_order() {
        use SoundModeGroup as G;
        assert_eq!(G::guess_from_raw("NEW DTS DOLBY"), Some(G::DtsSurround));
        assert_eq!(G::guess_from_raw("new dolby thing"), Some(G::DolbyDigital));
        assert_eq!(
            G::guess_from_raw("MULTI IN + NEURAL:X 7.1"),
            Some(G::DtsSurround)
        );
        assert_eq!(G::guess_from_raw("new virtual:x"), Some(G::DtsSurround));
        assert_eq!(
            G::guess_from_raw("NEW DOLBY+NEURAL:X"),
            Some(G::DolbyDigital)
        );
        assert_eq!(G::guess_from_raw("MY MUSIC MOVIE"), Some(G::Music));
        assert_eq!(G::guess_from_raw("AURO X"), Some(G::Auro3d));
        assert_eq!(G::guess_from_raw("NEW CINEMA"), Some(G::Movie));
        assert_eq!(G::guess_from_raw("SOMETHING"), None);
        assert_eq!(G::guess_from_raw(""), None);
    }
}
