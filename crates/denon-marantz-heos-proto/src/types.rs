//! Values of the HEOS CLI.

use std::borrow::Cow;
use std::fmt;
use std::net::IpAddr;
use std::str::FromStr;

use serde::{Deserialize, Deserializer};

use crate::de::{self, Number};

/// Highest volume level of a player or a group.
pub(crate) const MAX_VOLUME: u8 = 100;

/// Id of a player (`pid`) or of a group (`gid`). It can be negative.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerId(pub i64);

/// Id of a music source (`sid`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SourceId(pub u32);

/// Id of an item in the queue of a player (`qid`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct QueueId(pub u64);

macro_rules! id_impls {
    ($($name:ident($inner:ty)),*) => {$(
        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                self.0.fmt(formatter)
            }
        }

        /// Spaces around the number are ignored.
        impl FromStr for $name {
            type Err = std::num::ParseIntError;

            fn from_str(text: &str) -> Result<Self, Self::Err> {
                text.trim().parse().map(Self)
            }
        }

        impl Number for $name {
            fn from_i64(value: i64) -> Option<Self> {
                <$inner>::from_i64(value).map(Self)
            }

            fn from_u64(value: u64) -> Option<Self> {
                <$inner>::from_u64(value).map(Self)
            }

            fn from_text(text: &str) -> Option<Self> {
                <$inner>::from_text(text).map(Self)
            }
        }

        impl<'de> Deserialize<'de> for $name {
            fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                de::number(deserializer)
            }
        }
    )*};
}

id_impls!(PlayerId(i64), SourceId(u32), QueueId(u64));

impl SourceId {
    /// Pandora.
    pub const PANDORA: Self = Self(1);
    /// Rhapsody.
    pub const RHAPSODY: Self = Self(2);
    /// `TuneIn`.
    pub const TUNEIN: Self = Self(3);
    /// Spotify.
    pub const SPOTIFY: Self = Self(4);
    /// Deezer.
    pub const DEEZER: Self = Self(5);
    /// Napster.
    pub const NAPSTER: Self = Self(6);
    /// iHeartRadio.
    pub const IHEARTRADIO: Self = Self(7);
    /// Sirius XM.
    pub const SIRIUS_XM: Self = Self(8);
    /// `SoundCloud`.
    pub const SOUNDCLOUD: Self = Self(9);
    /// Tidal.
    pub const TIDAL: Self = Self(10);
    /// Amazon Music.
    pub const AMAZON_MUSIC: Self = Self(13);
    /// Qobuz. Not in the specification.
    pub const QOBUZ: Self = Self(30);
    /// Local USB media and DLNA servers. `AirPlay` also uses this id.
    pub const LOCAL_MUSIC: Self = Self(1024);
    /// HEOS playlists.
    pub const PLAYLISTS: Self = Self(1025);
    /// HEOS history.
    pub const HISTORY: Self = Self(1026);
    /// HEOS aux inputs.
    pub const AUX_INPUT: Self = Self(1027);
    /// HEOS Favorites.
    pub const FAVORITES: Self = Self(1028);
}

macro_rules! name_enum {
    ($(#[$meta:meta])* $name:ident { $($(#[$variant_meta:meta])* $variant:ident = $text:literal,)* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        pub enum $name {
            $($(#[$variant_meta])* $variant,)*
        }

        impl $name {
            /// The name that the CLI uses.
            #[must_use]
            pub const fn name(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)*
                }
            }

            /// Parses the name that the CLI uses.
            #[must_use]
            pub fn from_name(name: &str) -> Option<Self> {
                match name {
                    $($text => Some(Self::$variant),)*
                    _ => None,
                }
            }
        }
    };
}

name_enum!(
    /// Play state of a player.
    PlayState {
        /// Playing.
        Play = "play",
        /// Paused.
        Pause = "pause",
        /// Stopped. Pausing a station that cannot pause gives this state.
        Stop = "stop",
    }
);

name_enum!(
    /// Repeat mode of a player.
    RepeatMode {
        /// No repeat.
        Off = "off",
        /// Repeat the whole queue.
        OnAll = "on_all",
        /// Repeat one item.
        OnOne = "on_one",
    }
);

/// Media type of what is playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[serde(rename_all = "lowercase")]
#[non_exhaustive]
pub enum MediaType {
    /// A track.
    Song,
    /// A station. `AirPlay` and inputs are also stations.
    Station,
    /// Any other type.
    #[serde(other)]
    Other,
}

/// Position in what is playing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct Progress {
    /// Position in milliseconds.
    pub position_ms: u64,
    /// Length in milliseconds. It is 0 for a live station.
    pub duration_ms: u64,
}

/// A player from `get_players` or `get_player_info`.
///
/// Fields other than `name` and `pid` can be missing. An optional number that
/// is not valid is `None`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Player<'a> {
    /// Name.
    #[serde(borrow, deserialize_with = "de::text")]
    pub name: Cow<'a, str>,
    /// Player id.
    pub pid: PlayerId,
    /// Id of the group leader, if the player is in a group.
    #[serde(default, deserialize_with = "de::lenient_number")]
    pub gid: Option<PlayerId>,
    /// Model.
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    pub model: Option<Cow<'a, str>>,
    /// Firmware version.
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    pub version: Option<Cow<'a, str>>,
    /// IP address as text. Not in the protocol specification, but some
    /// devices send it.
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    pub ip: Option<Cow<'a, str>>,
    /// Network type: `wired`, `wifi` or `unknown`.
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    pub network: Option<Cow<'a, str>>,
    /// Line out level type: 1 variable, 2 fixed. Some devices send 0.
    #[serde(default, deserialize_with = "de::lenient_number")]
    pub lineout: Option<u8>,
    /// Line out control when the level is fixed: 1 none, 2 IR, 3 trigger,
    /// 4 network.
    #[serde(default, deserialize_with = "de::lenient_number")]
    pub control: Option<u8>,
    /// Serial number.
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    pub serial: Option<Cow<'a, str>>,
}

impl Player<'_> {
    /// The IP address, if it is present and valid.
    #[must_use]
    pub fn ip_addr(&self) -> Option<IpAddr> {
        self.ip.as_deref()?.parse().ok()
    }

    /// Copies the borrowed text.
    #[must_use]
    pub fn into_owned(self) -> Player<'static> {
        Player {
            name: owned(self.name),
            pid: self.pid,
            gid: self.gid,
            model: self.model.map(owned),
            version: self.version.map(owned),
            ip: self.ip.map(owned),
            network: self.network.map(owned),
            lineout: self.lineout,
            control: self.control,
            serial: self.serial.map(owned),
        }
    }
}

/// What a player plays, from `get_now_playing_media`.
///
/// After a stop, the CLI can still send the last item. An optional number that
/// is not valid is `None`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NowPlaying<'a> {
    /// Media type.
    pub media_type: MediaType,
    /// Track title. For a station it can be the stream description.
    pub song: Cow<'a, str>,
    /// Station name, for a station.
    pub station: Option<Cow<'a, str>>,
    /// Album.
    pub album: Cow<'a, str>,
    /// Artist.
    pub artist: Cow<'a, str>,
    /// URL of the cover image. It can be empty.
    pub image_url: Cow<'a, str>,
    /// Album id.
    pub album_id: Option<Cow<'a, str>>,
    /// Media id.
    pub mid: Option<Cow<'a, str>>,
    /// Queue id.
    pub qid: Option<QueueId>,
    /// Source id.
    pub sid: Option<SourceId>,
}

/// The payload of `get_now_playing_media`. It has the fields of
/// [`NowPlaying`], but the media type is missing or `null` when nothing
/// plays.
#[derive(Deserialize)]
pub(crate) struct NowPlayingPayload<'a> {
    #[serde(default, rename = "type")]
    media_type: Option<MediaType>,
    #[serde(default, borrow, deserialize_with = "de::text_or_empty")]
    song: Cow<'a, str>,
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    station: Option<Cow<'a, str>>,
    #[serde(default, borrow, deserialize_with = "de::text_or_empty")]
    album: Cow<'a, str>,
    #[serde(default, borrow, deserialize_with = "de::text_or_empty")]
    artist: Cow<'a, str>,
    #[serde(default, borrow, deserialize_with = "de::text_or_empty")]
    image_url: Cow<'a, str>,
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    album_id: Option<Cow<'a, str>>,
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    mid: Option<Cow<'a, str>>,
    #[serde(default, deserialize_with = "de::lenient_number")]
    qid: Option<QueueId>,
    #[serde(default, deserialize_with = "de::lenient_number")]
    sid: Option<SourceId>,
}

impl<'a> NowPlayingPayload<'a> {
    /// What plays, or `None` if the payload has no media type.
    pub(crate) fn into_now_playing(self) -> Option<NowPlaying<'a>> {
        let Self {
            media_type,
            song,
            station,
            album,
            artist,
            image_url,
            album_id,
            mid,
            qid,
            sid,
        } = self;
        Some(NowPlaying {
            media_type: media_type?,
            song,
            station,
            album,
            artist,
            image_url,
            album_id,
            mid,
            qid,
            sid,
        })
    }
}

/// The media type (`type`) is required. A JSON list is read field by field,
/// as serde does for a struct: use
/// [`Response::now_playing`](crate::Response::now_playing) for the payload of
/// `get_now_playing_media`, which takes an object only.
impl<'de: 'a, 'a> Deserialize<'de> for NowPlaying<'a> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        NowPlayingPayload::deserialize(deserializer)?
            .into_now_playing()
            .ok_or_else(|| serde::de::Error::missing_field("type"))
    }
}

impl NowPlaying<'_> {
    /// Returns true if song, station, album, artist and image URL are all
    /// empty or only spaces. `AirPlay` sends such an item when it starts,
    /// before the title. See [`NowPlaying::has_text`].
    #[must_use]
    pub fn is_empty(&self) -> bool {
        !self.has_text() && is_blank(&self.image_url)
    }

    /// Returns true if song, station, album or artist has text: it is not
    /// empty and not only spaces. The image URL does not count.
    #[must_use]
    pub fn has_text(&self) -> bool {
        !(is_blank(&self.song)
            && self.station.as_deref().is_none_or(is_blank)
            && is_blank(&self.album)
            && is_blank(&self.artist))
    }

    /// Copies the borrowed text.
    #[must_use]
    pub fn into_owned(self) -> NowPlaying<'static> {
        NowPlaying {
            media_type: self.media_type,
            song: owned(self.song),
            station: self.station.map(owned),
            album: owned(self.album),
            artist: owned(self.artist),
            image_url: owned(self.image_url),
            album_id: self.album_id.map(owned),
            mid: self.mid.map(owned),
            qid: self.qid,
            sid: self.sid,
        }
    }
}

/// A quick select slot from `get_quickselects`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct QuickSelect<'a> {
    /// Slot, from 1.
    #[serde(deserialize_with = "de::number")]
    pub id: u8,
    /// Name.
    #[serde(borrow, deserialize_with = "de::text")]
    pub name: Cow<'a, str>,
}

impl QuickSelect<'_> {
    /// Copies the borrowed text.
    #[must_use]
    pub fn into_owned(self) -> QuickSelect<'static> {
        QuickSelect {
            id: self.id,
            name: owned(self.name),
        }
    }
}

/// Repeat and shuffle modes of a player.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct PlayMode {
    /// Repeat mode.
    pub repeat: RepeatMode,
    /// Shuffle is on.
    pub shuffle: bool,
}

/// An item of the queue, from `get_queue`.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct QueueItem<'a> {
    /// Queue id.
    pub qid: QueueId,
    /// Track title.
    #[serde(default, borrow, deserialize_with = "de::text_or_empty")]
    pub song: Cow<'a, str>,
    /// Album.
    #[serde(default, borrow, deserialize_with = "de::text_or_empty")]
    pub album: Cow<'a, str>,
    /// Artist.
    #[serde(default, borrow, deserialize_with = "de::text_or_empty")]
    pub artist: Cow<'a, str>,
    /// URL of the cover image. It can be empty.
    #[serde(default, borrow, deserialize_with = "de::text_or_empty")]
    pub image_url: Cow<'a, str>,
    /// Media id.
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    pub mid: Option<Cow<'a, str>>,
    /// Album id.
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    pub album_id: Option<Cow<'a, str>>,
}

impl QueueItem<'_> {
    /// Copies the borrowed text.
    #[must_use]
    pub fn into_owned(self) -> QueueItem<'static> {
        QueueItem {
            qid: self.qid,
            song: owned(self.song),
            album: owned(self.album),
            artist: owned(self.artist),
            image_url: owned(self.image_url),
            mid: self.mid.map(owned),
            album_id: self.album_id.map(owned),
        }
    }
}

/// An item from `browse`, for example a HEOS Favorite.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct BrowseItem<'a> {
    /// Name.
    #[serde(borrow, deserialize_with = "de::text")]
    pub name: Cow<'a, str>,
    /// Media type. HEOS Favorites are stations.
    #[serde(rename = "type")]
    pub media_type: MediaType,
    /// URL of the image. It can be empty.
    #[serde(default, borrow, deserialize_with = "de::text_or_empty")]
    pub image_url: Cow<'a, str>,
    /// Media id.
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    pub mid: Option<Cow<'a, str>>,
    /// Container id, if the item is a container.
    #[serde(default, borrow, deserialize_with = "de::option_text")]
    pub cid: Option<Cow<'a, str>>,
    /// The item has other items. Only `yes` is true.
    #[serde(default, deserialize_with = "de::yes")]
    pub container: bool,
    /// The item can be played. Only `yes` is true.
    #[serde(default, deserialize_with = "de::yes")]
    pub playable: bool,
}

impl BrowseItem<'_> {
    /// Copies the borrowed text.
    #[must_use]
    pub fn into_owned(self) -> BrowseItem<'static> {
        BrowseItem {
            name: owned(self.name),
            media_type: self.media_type,
            image_url: owned(self.image_url),
            mid: self.mid.map(owned),
            cid: self.cid.map(owned),
            container: self.container,
            playable: self.playable,
        }
    }
}

/// Returns true if the text is empty or only spaces.
fn is_blank(text: &str) -> bool {
    text.trim().is_empty()
}

pub(crate) fn owned(text: Cow<'_, str>) -> Cow<'static, str> {
    Cow::Owned(text.into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn optional_numbers_that_are_not_valid_are_none() {
        let now: NowPlaying<'_> =
            serde_json::from_str(r#"{"type":"song","qid":"","sid":-1,"mid":7,"x":{"a":[1]}}"#)
                .unwrap();
        assert_eq!((now.qid, now.sid), (None, None));
        assert_eq!(now.mid.as_deref(), Some("7"));

        let player: Player<'_> = serde_json::from_str(
            r#"{"name":"A","pid":"-3","gid":[1],"lineout":300,"control":null}"#,
        )
        .unwrap();
        assert_eq!(player.pid, PlayerId(-3));
        assert_eq!(
            (player.gid, player.lineout, player.control),
            (None, None, None)
        );
    }

    #[test]
    fn empty_now_playing() {
        let parse = |line| serde_json::from_str::<NowPlaying<'_>>(line).unwrap();
        assert!(parse(r#"{"type":"station","song":"","station":" ","sid":1024}"#).is_empty());
        assert!(parse(r#"{"type":"song"}"#).is_empty());
        for line in [
            r#"{"type":"station","station":"A"}"#,
            r#"{"type":"song","song":"A"}"#,
            r#"{"type":"song","album":"A"}"#,
            r#"{"type":"song","artist":"A"}"#,
            r#"{"type":"song","image_url":"http://a"}"#,
        ] {
            assert!(!parse(line).is_empty(), "{line}");
        }
    }

    #[test]
    fn now_playing_has_text() {
        let parse = |line| serde_json::from_str::<NowPlaying<'_>>(line).unwrap();
        for line in [
            r#"{"type":"station","station":"A"}"#,
            r#"{"type":"song","song":"A"}"#,
            r#"{"type":"song","album":"A"}"#,
            r#"{"type":"song","artist":"A"}"#,
        ] {
            assert!(parse(line).has_text(), "{line}");
        }
        for line in [
            r#"{"type":"song"}"#,
            r#"{"type":"station","song":"","station":" ","album":" ","artist":""}"#,
            r#"{"type":"song","song":" ","station":"","album":"","artist":" "}"#,
        ] {
            let now = parse(line);
            assert!(!now.has_text() && now.is_empty(), "{line}");
        }
        // Only an image URL: no text, but not empty.
        let image = parse(r#"{"type":"song","image_url":"http://a"}"#);
        assert!(!image.has_text() && !image.is_empty());
    }

    #[test]
    fn null_text_is_like_a_missing_value() {
        let items: Vec<QueueItem<'_>> = serde_json::from_str(
            r#"[{"qid":1,"song":null,"album":null,"artist":null,"image_url":null,"mid":null,"album_id":null},{"qid":2,"song":"B"}]"#,
        )
        .unwrap();
        assert_eq!(items.len(), 2);
        let first = &items[0];
        assert_eq!(
            (
                &*first.song,
                &*first.album,
                &*first.artist,
                &*first.image_url
            ),
            ("", "", "", "")
        );
        assert_eq!((&first.mid, &first.album_id), (&None, &None));
        assert_eq!(items[1].song, "B");

        let item: BrowseItem<'_> =
            serde_json::from_str(r#"{"name":"A","type":"station","image_url":null}"#).unwrap();
        assert_eq!(item.image_url, "");
        // A required text must be there.
        for line in [r#"{"name":null,"type":"station"}"#, r#"{"type":"station"}"#] {
            assert!(
                serde_json::from_str::<BrowseItem<'_>>(line).is_err(),
                "{line}"
            );
        }
    }

    #[test]
    fn now_playing_needs_a_media_type() {
        for line in [r"{}", r#"{"type":null}"#, r#"{"song":"A"}"#] {
            assert!(
                serde_json::from_str::<NowPlaying<'_>>(line).is_err(),
                "{line}"
            );
        }
    }

    #[test]
    fn required_numbers_must_be_valid() {
        for line in [
            r#"{"name":"A","pid":""}"#,
            r#"{"name":"A","pid":null}"#,
            r#"{"name":"A","pid":1.5}"#,
            r#"{"name":"A"}"#,
        ] {
            assert!(serde_json::from_str::<Player<'_>>(line).is_err(), "{line}");
        }
        assert!(serde_json::from_str::<QuickSelect<'_>>(r#"{"id":256,"name":"A"}"#).is_err());
    }

    #[test]
    fn browse_item_flags() {
        let parse = |line| serde_json::from_str::<BrowseItem<'_>>(line).unwrap();
        let item = parse(r#"{"name":"A","type":"station","container":" yes ","playable":"no"}"#);
        assert_eq!((item.container, item.playable), (true, false));
        assert_eq!((item.mid, item.cid), (None, None));
        let item = parse(r#"{"name":"A","type":"album","container":1,"playable":null}"#);
        assert_eq!((item.container, item.playable), (false, false));
        assert_eq!(item.media_type, MediaType::Other);
        assert!(serde_json::from_str::<BrowseItem<'_>>(r#"{"type":"station"}"#).is_err());
    }

    #[test]
    fn queue_item_needs_a_queue_id() {
        let item: QueueItem<'_> = serde_json::from_str(r#"{"qid":"3","song":"A"}"#).unwrap();
        assert_eq!(item.qid, QueueId(3));
        assert_eq!(item.album, "");
        assert!(serde_json::from_str::<QueueItem<'_>>(r#"{"song":"A"}"#).is_err());
        assert!(serde_json::from_str::<QueueItem<'_>>(r#"{"qid":"","song":"A"}"#).is_err());
    }

    #[test]
    fn ids_from_text_ignore_spaces() {
        assert_eq!(" -7 ".parse(), Ok(PlayerId(-7)));
        assert_eq!("1028".parse(), Ok(SourceId::FAVORITES));
        assert!("".parse::<QueueId>().is_err());
        let player: Player<'_> = serde_json::from_str(r#"{"name":"A","pid":" 5 "}"#).unwrap();
        assert_eq!(player.pid, PlayerId(5));
    }
}
