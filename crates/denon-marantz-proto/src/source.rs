//! Input sources.
//!
//! Receivers report a source by its telnet name, for example `BD`, by its
//! display name, for example `Internet Radio`, or by its name in the XML of
//! the web interface, for example `Blu-ray`. [`Source`] is one value for all
//! of these names.

use core::fmt;

use crate::now_playing::PlayingKind;

const NET: Option<PlayingKind> = Some(PlayingKind::NetAudio);
const TUNER: Option<PlayingKind> = Some(PlayingKind::Tuner);
const HD: Option<PlayingKind> = Some(PlayingKind::HdRadio);
const NONE: Option<PlayingKind> = None;

/// Defines [`Source`] from one table. Each row has the telnet name (`None` if
/// no telnet name is known), the display name, the other names that
/// receivers use for the source, and what the source plays.
macro_rules! sources {
    (
        $(
            $(#[$meta:meta])*
            $variant:ident => $code:expr, $display:literal, [$($alias:literal),*], $kind:ident;
        )+
    ) => {
        /// An input source.
        ///
        /// [`Source::from_name`] reads any name of a source. Two values are
        /// equal if they are the same source, whatever name the receiver used.
        /// The two telnet names of internet radio are two values:
        /// [`Source::InternetRadio`] and [`Source::InternetRadioIrp`], see
        /// [`Source::is_same`].
        ///
        /// With the `serde` feature a source is stored as its
        /// [`Source::display_name`] and read with [`Source::from_name`].
        /// [`Source::InternetRadioIrp`] is read back as
        /// [`Source::InternetRadio`], see [`Source::is_same`].
        #[derive(Debug, Clone, PartialEq, Eq, Hash)]
        #[non_exhaustive]
        pub enum Source {
            $( $(#[$meta])* $variant, )+
            /// A source that this type does not know, or a name that the user
            /// gave a source, as the receiver wrote it. Spaces at the end are
            /// removed. Use [`Source::from_name`] to make one: a value made
            /// by hand with the name of a known source is not equal to that
            /// source.
            Other(Box<str>),
        }

        impl Source {
            /// All sources that this type knows.
            pub const KNOWN: &[Self] = &[ $( Self::$variant, )+ ];

            /// The telnet name of a known source. `None` for
            /// [`Source::Other`] and for a source without a known telnet name.
            #[must_use]
            pub const fn telnet_name(&self) -> Option<&'static str> {
                match self {
                    $( Self::$variant => $code, )+
                    Self::Other(_) => None,
                }
            }

            /// The name to show, for example `Internet Radio` for `IRADIO`.
            /// It is the telnet name if the source has no other display name,
            /// and the text of [`Source::Other`].
            #[must_use]
            pub fn display_name(&self) -> &str {
                match self {
                    $( Self::$variant => $display, )+
                    Self::Other(text) => text,
                }
            }

            /// Other names that receivers use for a known source, for example
            /// `Blu-ray` for `BD`.
            #[must_use]
            pub const fn other_names(&self) -> &'static [&'static str] {
                match self {
                    $( Self::$variant => &[$($alias),*], )+
                    Self::Other(_) => &[],
                }
            }

            /// What the source plays, if it reports it.
            #[must_use]
            pub const fn playing_kind(&self) -> Option<PlayingKind> {
                match self {
                    $( Self::$variant => $kind, )+
                    Self::Other(_) => None,
                }
            }
        }
    };
}

sources! {
    /// `CD`.
    Cd => Some("CD"), "CD", [], NONE;
    /// `PHONO`.
    Phono => Some("PHONO"), "PHONO", [], NONE;
    /// `TUNER`. The XML names are `Tuner` and `FM`.
    Tuner => Some("TUNER"), "TUNER", ["Tuner", "FM"], TUNER;
    /// `DVD`.
    Dvd => Some("DVD"), "DVD", [], NONE;
    /// `BD`. The XML name is `Blu-ray`.
    Bluray => Some("BD"), "BD", ["Blu-ray"], NONE;
    /// `TV`. The XML name is `TV AUDIO`.
    Tv => Some("TV"), "TV", ["TV AUDIO"], NONE;
    /// `SAT/CBL`. The XML name is `CBL/SAT`.
    SatCbl => Some("SAT/CBL"), "SAT/CBL", ["CBL/SAT"], NONE;
    /// `MPLAY`. The XML name is `Media Player`.
    MediaPlayer => Some("MPLAY"), "MPLAY", ["Media Player"], NONE;
    /// `GAME`.
    Game => Some("GAME"), "GAME", [], NONE;
    /// `GAME1`.
    Game1 => Some("GAME1"), "GAME1", [], NONE;
    /// `GAME2`.
    Game2 => Some("GAME2"), "GAME2", [], NONE;
    /// `8K`.
    EightK => Some("8K"), "8K", [], NONE;
    /// `HDRADIO`. The XML name is `HD Radio`.
    HdRadio => Some("HDRADIO"), "HDRADIO", ["HD Radio"], HD;
    /// `NET`. The XML name is `NETWORK`, and some receivers show it as
    /// `Online Music`.
    Net => Some("NET"), "NET", ["NETWORK", "Online Music"], NET;
    /// `SPOTIFY`, shown as `Spotify`.
    Spotify => Some("SPOTIFY"), "Spotify", [], NET;
    /// `PANDORA`. That it reports what plays is not proven by a spec or a
    /// capture.
    Pandora => Some("PANDORA"), "PANDORA", [], NET;
    /// `SIRIUSXM`. That it reports what plays is not proven by a spec or a
    /// capture.
    SiriusXm => Some("SIRIUSXM"), "SIRIUSXM", [], NET;
    /// `SOURCE`: the source of the main zone, for zone 2 and zone 3. The
    /// main zone cannot select it. For the recording output it is the
    /// same as [`Command::RecordSourceOff`](crate::telnet::Command::RecordSourceOff).
    /// For video select on older Denon and Marantz receivers it is the video
    /// of the selected source.
    MainSource => Some("SOURCE"), "SOURCE", [], NONE;
    /// `LASTFM`. That it reports what plays is not proven by a spec or a
    /// capture.
    LastFm => Some("LASTFM"), "LASTFM", [], NET;
    /// `FLICKR`, shown as `Flickr`.
    Flickr => Some("FLICKR"), "Flickr", [], NET;
    /// `IRADIO`, shown as `Internet Radio`.
    InternetRadio => Some("IRADIO"), "Internet Radio", [], NET;
    /// `IRP`, a second telnet name of internet radio, shown as
    /// `Internet Radio`.
    InternetRadioIrp => Some("IRP"), "Internet Radio", [], NET;
    /// `SERVER`, shown as `Media Server`.
    MediaServer => Some("SERVER"), "Media Server", [], NET;
    /// `FAVORITES`, shown as `Favorites`.
    Favorites => Some("FAVORITES"), "Favorites", [], NET;
    /// `AUX1`. The XML name is `AUX`.
    Aux1 => Some("AUX1"), "AUX1", ["AUX"], NONE;
    /// `AUX2`.
    Aux2 => Some("AUX2"), "AUX2", [], NONE;
    /// `AUX3`.
    Aux3 => Some("AUX3"), "AUX3", [], NONE;
    /// `AUX4`.
    Aux4 => Some("AUX4"), "AUX4", [], NONE;
    /// `AUX5`.
    Aux5 => Some("AUX5"), "AUX5", [], NONE;
    /// `AUX6`.
    Aux6 => Some("AUX6"), "AUX6", [], NONE;
    /// `AUX7`.
    Aux7 => Some("AUX7"), "AUX7", [], NONE;
    /// `BT`. The XML name is `Bluetooth`.
    Bluetooth => Some("BT"), "BT", ["Bluetooth"], NET;
    /// `USB/IPOD`. The XML name is `iPod/USB`.
    UsbIpod => Some("USB/IPOD"), "USB/IPOD", ["iPod/USB"], NET;
    /// `USB DIRECT`. USB, iPod and their direct modes use the network audio
    /// display.
    UsbDirect => Some("USB DIRECT"), "USB DIRECT", [], NET;
    /// `IPOD DIRECT`. It uses the network audio display.
    IpodDirect => Some("IPOD DIRECT"), "IPOD DIRECT", [], NET;
    /// `CDR`. Older Marantz receivers.
    Cdr => Some("CDR"), "CDR", [], NONE;
    /// `FVP`. Older Denon and Marantz receivers. It uses the network audio
    /// display.
    Fvp => Some("FVP"), "FVP", [], NET;
    /// `IPD`. Older Denon and Marantz receivers. It uses the network audio
    /// display.
    Ipd => Some("IPD"), "IPD", [], NET;
    /// `MXPORT`. Older Marantz receivers. The XML name is `M-XPORT`.
    MxPort => Some("MXPORT"), "MXPORT", ["M-XPORT"], NONE;
    /// `NAPSTER`. Older Denon and Marantz receivers. That it reports what
    /// plays is not proven by a spec or a capture.
    Napster => Some("NAPSTER"), "NAPSTER", [], NET;
    /// `OTP`. Older Marantz receivers.
    Otp => Some("OTP"), "OTP", [], NONE;
    /// `RHAPSODY`. Older Denon and Marantz receivers. That it reports what
    /// plays is not proven by a spec or a capture.
    Rhapsody => Some("RHAPSODY"), "RHAPSODY", [], NET;
    /// `SAT`. Older Marantz receivers.
    Sat => Some("SAT"), "SAT", [], NONE;
    /// `SIRIUS`. Older Denon and Marantz receivers. Satellite radio. It
    /// does not use the network audio display, unlike [`Source::SiriusXm`].
    Sirius => Some("SIRIUS"), "SIRIUS", [], NONE;
    /// `USB`. Older Denon and Marantz receivers. It uses the network audio
    /// display.
    Usb => Some("USB"), "USB", [], NET;
    /// `V.AUX`. Older Denon and Marantz receivers.
    VAux => Some("V.AUX"), "V.AUX", [], NONE;
    /// `VCR`. Older Denon and Marantz receivers.
    Vcr => Some("VCR"), "VCR", [], NONE;
    /// `AirPlay`. No telnet name is known.
    AirPlay => None, "AirPlay", [], NET;
    /// `Spotify Connect`. The XML name is `SpotifyConnect`. No telnet name is
    /// known.
    SpotifyConnect => None, "Spotify Connect", ["SpotifyConnect"], NET;
    /// `Music Server`. No telnet name is known.
    MusicServer => None, "Music Server", [], NET;
    /// `NET/USB`. Older Denon and Marantz receivers.
    NetUsb => Some("NET/USB"), "NET/USB", [], NET;
}

impl Source {
    /// The known source with this telnet name, for example `BD`. Upper and
    /// lower case are not the same. `None` for any other text.
    #[must_use]
    pub fn from_telnet(name: &str) -> Option<Self> {
        Self::KNOWN
            .iter()
            .find(|source| source.telnet_name() == Some(name))
            .cloned()
    }

    /// The source with this name: a telnet name, a display name or another
    /// name of a known source, for example `Blu-ray` for [`Source::Bluray`].
    /// ASCII upper and lower case are the same. Spaces at the end are
    /// ignored. Any other text gives [`Source::Other`]. `None` for an empty
    /// name.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        let name = name.trim_end();
        if name.is_empty() {
            return None;
        }
        let found = Self::KNOWN.iter().find(|source| source.has_name(name));
        Some(found.cloned().unwrap_or_else(|| Self::Other(name.into())))
    }

    /// Returns true if `name` is a name of the source, as in
    /// [`Source::from_name`]. For [`Source::Other`] the text must be the same,
    /// with the same case. Spaces at the end are ignored.
    #[must_use]
    pub fn has_name(&self, name: &str) -> bool {
        let name = name.trim_end();
        if let Self::Other(text) = self {
            return **text == *name;
        }
        self.telnet_name()
            .is_some_and(|code| code.eq_ignore_ascii_case(name))
            || self.display_name().eq_ignore_ascii_case(name)
            || self
                .other_names()
                .iter()
                .any(|other| other.eq_ignore_ascii_case(name))
    }

    /// The text that selects the source on telnet: the telnet name of a known
    /// source, or the text of [`Source::Other`]. `None` for a known source
    /// without a telnet name.
    #[must_use]
    pub fn select_text(&self) -> Option<&str> {
        match self {
            Self::Other(text) => Some(text),
            known => known.telnet_name(),
        }
    }

    /// Returns true if both are the same input: equal, or the two telnet
    /// names of internet radio ([`Source::InternetRadio`] and
    /// [`Source::InternetRadioIrp`]).
    #[must_use]
    pub fn is_same(&self, other: &Self) -> bool {
        self == other
            || matches!(
                (self, other),
                (Self::InternetRadio, Self::InternetRadioIrp)
                    | (Self::InternetRadioIrp, Self::InternetRadio)
            )
    }

    /// Returns true for a source that reports what is playing, see
    /// [`Source::playing_kind`].
    #[must_use]
    pub const fn reports_playing(&self) -> bool {
        self.playing_kind().is_some()
    }
}

/// The source with a name, for tests.
#[cfg(test)]
pub(crate) fn src(name: &str) -> Source {
    Source::from_name(name).unwrap()
}

impl fmt::Display for Source {
    /// Writes [`Source::display_name`].
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.display_name())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_give_the_same_source() {
        for name in ["BD", "Blu-ray", "bd", "BD  "] {
            assert_eq!(Source::from_name(name), Some(Source::Bluray), "{name}");
        }
        assert_eq!(Source::from_name("FM"), Some(Source::Tuner));
        assert_eq!(Source::from_name("CBL/SAT"), Some(Source::SatCbl));
        assert_eq!(
            Source::from_name("Internet Radio"),
            Some(Source::InternetRadio)
        );
        assert_eq!(Source::from_name("Online Music"), Some(Source::Net));
        assert_eq!(Source::from_name("Game"), Some(Source::Game));
        assert_eq!(
            Source::from_name("Apple TV "),
            Some(Source::Other("Apple TV".into()))
        );
        assert_eq!(Source::from_name("   "), None);
        assert_eq!(Source::from_name(""), None);
    }

    #[test]
    fn telnet_names_are_exact() {
        assert_eq!(Source::from_telnet("SAT/CBL"), Some(Source::SatCbl));
        assert_eq!(Source::from_telnet("IRP"), Some(Source::InternetRadioIrp));
        assert_eq!(Source::from_telnet("V.AUX"), Some(Source::VAux));
        assert_eq!(Source::from_telnet("sat/cbl"), None);
        assert_eq!(Source::from_telnet("Blu-ray"), None);
        assert_eq!(Source::from_telnet("AirPlay"), None);
    }

    #[test]
    fn display_names() {
        assert_eq!(Source::InternetRadioIrp.display_name(), "Internet Radio");
        assert_eq!(Source::Cd.display_name(), "CD");
        assert_eq!(Source::Spotify.to_string(), "Spotify");
        assert_eq!(Source::Other("Kitchen".into()).to_string(), "Kitchen");
    }

    #[test]
    fn select_texts() {
        assert_eq!(Source::Net.select_text(), Some("NET"));
        assert_eq!(Source::Other("XYZ".into()).select_text(), Some("XYZ"));
        assert_eq!(Source::AirPlay.select_text(), None);
    }

    #[test]
    fn other_names_only_match_the_same_text() {
        let other = Source::Other("Kitchen".into());
        assert!(other.has_name("Kitchen "));
        assert!(!other.has_name("kitchen"));
        assert!(Source::Bluray.has_name("blu-ray"));
        assert!(!Source::Bluray.has_name("DVD"));
    }

    #[test]
    fn names_are_unique() {
        // A name must give one source only, or `from_name` depends on the
        // order of the table. Both telnet names of internet radio have the
        // same display name.
        for (index, source) in Source::KNOWN.iter().enumerate() {
            let names = source
                .telnet_name()
                .into_iter()
                .chain([source.display_name()])
                .chain(source.other_names().iter().copied());
            for name in names {
                for other in &Source::KNOWN[index + 1..] {
                    let shared = *source == Source::InternetRadio
                        && *other == Source::InternetRadioIrp
                        && name == "Internet Radio";
                    assert!(
                        shared || !other.has_name(name),
                        "{name}: {source:?} {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn playing_kinds() {
        assert_eq!(Source::UsbIpod.playing_kind(), Some(PlayingKind::NetAudio));
        assert_eq!(Source::Tuner.playing_kind(), Some(PlayingKind::Tuner));
        assert_eq!(Source::HdRadio.playing_kind(), Some(PlayingKind::HdRadio));
        for name in [
            "USB",
            "IPD",
            "FVP",
            "USB DIRECT",
            "IPOD DIRECT",
            "PANDORA",
            "SIRIUSXM",
            "LASTFM",
            "NAPSTER",
            "RHAPSODY",
            "AirPlay",
            "SpotifyConnect",
            "Music Server",
            "NET/USB",
            "Media Server",
        ] {
            let source = Source::from_name(name).unwrap();
            assert_eq!(source.playing_kind(), Some(PlayingKind::NetAudio), "{name}");
        }
        assert!(Source::Spotify.reports_playing());
        assert!(!Source::Cd.reports_playing());
        assert!(!Source::Other("Car Radio".into()).reports_playing());
    }
}
