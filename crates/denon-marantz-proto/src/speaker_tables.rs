//! Speaker distances and crossovers from the web interface of a receiver.
//!
//! The pages are `/ajax/speakers/get_config?type=N` on port 11080. They list
//! speakers by an index. Each page has its own order of speakers. The orders
//! were read from an AVC-A10H. Entries with an
//! index that is not known are skipped.

use crate::channel::Channel;
use crate::error::Error;
use crate::speaker_setup::SpeakerGroup;
use crate::xml::{Child, Node, child_with, named_root, number};

/// Path of the speaker distances page.
pub const DISTANCES_PATH: &str = "/ajax/speakers/get_config?type=4";
/// Path of the speaker crossovers page.
pub const CROSSOVERS_PATH: &str = "/ajax/speakers/get_config?type=6";

/// Path of the bass page.
pub const BASS_PATH: &str = "/ajax/speakers/get_config?type=7";
/// Path of the channel level page, the dials of the web interface. The levels
/// are a temporary change on top of the speaker levels.
pub const CHANNEL_LEVELS_PATH: &str = "/ajax/option/get_config?type=3";

/// The subwoofer setup code is this number plus the number of subwoofers.
const SUBWOOFER_CODE_BASE: u8 = 5;

/// Most entries of a table that are kept.
const MAX_ENTRIES: usize = 64;

/// Speakers of the distances page, in the order of the index.
const DISTANCE_ORDER: [Channel; 34] = [
    Channel::FrontLeft,
    Channel::FrontRight,
    Channel::Center,
    Channel::Subwoofer,
    Channel::Subwoofer2,
    Channel::Subwoofer3,
    Channel::Subwoofer4,
    Channel::SurroundLeft,
    Channel::SurroundRight,
    Channel::SurroundBackLeft,
    Channel::SurroundBackRight,
    Channel::SurroundBack,
    Channel::FrontWideLeft,
    Channel::FrontWideRight,
    Channel::FrontHeightLeft,
    Channel::FrontHeightRight,
    Channel::FrontDolbyLeft,
    Channel::FrontDolbyRight,
    Channel::TopFrontLeft,
    Channel::TopFrontRight,
    Channel::TopMiddleLeft,
    Channel::TopMiddleRight,
    Channel::SurroundDolbyLeft,
    Channel::SurroundDolbyRight,
    Channel::TopRearLeft,
    Channel::TopRearRight,
    Channel::SurroundHeightLeft,
    Channel::SurroundHeightRight,
    Channel::RearHeightLeft,
    Channel::RearHeightRight,
    Channel::BackDolbyLeft,
    Channel::BackDolbyRight,
    Channel::CenterHeight,
    Channel::TopSurround,
];

/// Channels of the channel level page, in the order of the index.
const CHANNEL_LEVEL_ORDER: [Channel; 34] = [
    Channel::Center,
    Channel::Subwoofer,
    Channel::Subwoofer2,
    Channel::FrontLeft,
    Channel::FrontRight,
    Channel::SurroundLeft,
    Channel::SurroundRight,
    Channel::SurroundBackLeft,
    Channel::SurroundBackRight,
    Channel::SurroundBack,
    Channel::FrontWideLeft,
    Channel::FrontWideRight,
    Channel::FrontHeightLeft,
    Channel::FrontHeightRight,
    Channel::TopFrontLeft,
    Channel::TopFrontRight,
    Channel::TopMiddleLeft,
    Channel::TopMiddleRight,
    Channel::TopRearLeft,
    Channel::TopRearRight,
    Channel::RearHeightLeft,
    Channel::RearHeightRight,
    Channel::SurroundHeightLeft,
    Channel::SurroundHeightRight,
    Channel::FrontDolbyLeft,
    Channel::FrontDolbyRight,
    Channel::SurroundDolbyLeft,
    Channel::SurroundDolbyRight,
    Channel::BackDolbyLeft,
    Channel::BackDolbyRight,
    Channel::CenterHeight,
    Channel::TopSurround,
    Channel::Subwoofer3,
    Channel::Subwoofer4,
];

/// Groups of the crossovers page, in the order of the index.
const CROSSOVER_ORDER: [SpeakerGroup; 16] = [
    SpeakerGroup::Front,
    SpeakerGroup::Center,
    SpeakerGroup::Surround,
    SpeakerGroup::SurroundBack,
    SpeakerGroup::FrontWide,
    SpeakerGroup::FrontHeight,
    SpeakerGroup::FrontDolby,
    SpeakerGroup::TopFront,
    SpeakerGroup::TopMiddle,
    SpeakerGroup::SurroundDolby,
    SpeakerGroup::TopRear,
    SpeakerGroup::SurroundHeight,
    SpeakerGroup::RearHeight,
    SpeakerGroup::BackDolby,
    SpeakerGroup::CenterHeight,
    SpeakerGroup::TopSurround,
];

/// One value of a speaker or a group of speakers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TableEntry<K, V = i32> {
    /// The speaker or the group.
    pub key: K,
    /// The value. A number is as the page gives it.
    pub value: V,
    /// The `display` attribute of the page. The web interface shows an entry
    /// with `2` or `3` and hides one with `1`. With `3` the value can be
    /// changed, with `2` it is shown but cannot.
    pub display: Option<u8>,
}

impl<K, V> TableEntry<K, V> {
    /// Returns true if the web interface shows the entry.
    #[must_use]
    pub const fn is_shown(&self) -> bool {
        matches!(self.display, Some(2 | 3))
    }

    /// Returns true if the web interface lets the user change the value.
    #[must_use]
    pub const fn is_editable(&self) -> bool {
        matches!(self.display, Some(3))
    }
}

/// Unit of the values of the distances page. The page says which one it
/// uses. The unit follows the setting of the receiver.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum DistanceUnit {
    /// Meters. A value is centimeters: `250` is 2.50 m.
    Meters,
    /// Feet. A value is centimeters: `305` is 10.0 ft.
    Feet,
    /// Milliseconds. A value is tenths of a millisecond: `25` is 2.5 ms.
    Milliseconds,
}

impl DistanceUnit {
    /// Centimeters in a foot.
    const CM_PER_FOOT: f32 = 30.48;

    /// The unit for the number of the `Unit` element: `1`, `2` or `3`.
    #[must_use]
    pub const fn from_code(code: u8) -> Option<Self> {
        match code {
            1 => Some(Self::Meters),
            2 => Some(Self::Feet),
            3 => Some(Self::Milliseconds),
            _ => None,
        }
    }

    /// Name of the unit, for example `ms`.
    #[must_use]
    pub const fn symbol(self) -> &'static str {
        match self {
            Self::Meters => "m",
            Self::Feet => "ft",
            Self::Milliseconds => "ms",
        }
    }

    /// A value of the page in this unit, for example `25` is `2.5` for
    /// milliseconds.
    #[must_use]
    #[expect(clippy::cast_precision_loss, reason = "the values are small")]
    pub fn from_raw(self, raw: i32) -> f32 {
        let raw = raw as f32;
        match self {
            Self::Meters => raw / 100.0,
            Self::Feet => raw / Self::CM_PER_FOOT,
            Self::Milliseconds => raw / 10.0,
        }
    }
}

/// A table of the speaker pages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpeakerTable<K> {
    /// Entries in the order of the page.
    pub entries: Vec<TableEntry<K>>,
    /// Values that the page offers for the setting, for example crossover
    /// frequencies. Empty if the page has no list.
    pub choices: Vec<i32>,
    /// The unit of the distances: meters, feet or milliseconds. Only the
    /// distances page has it. `None` if the page has no unit or a number
    /// that is not known.
    pub unit: Option<DistanceUnit>,
    /// Number of subwoofers, from 1 to 4. The distances page has it. The
    /// receiver sends a setup code that is 5 plus the number.
    pub subwoofer_count: Option<u8>,
}

impl SpeakerTable<Channel> {
    /// Reads the distances page.
    ///
    /// The unit of the values is in [`Self::unit`].
    ///
    /// # Errors
    ///
    /// Returns an error if the body is not valid XML, is an HTML page, is not
    /// the distances page, or has no distance. A page without distances must
    /// not replace what the state has.
    pub fn parse_distances(body: &[u8]) -> Result<Self, Error> {
        let table = parse(body, "Distances", |index| {
            DISTANCE_ORDER.get(index).copied()
        })?;
        if table.entries.is_empty() {
            return Err(Error::UnexpectedDocument {
                expected: "a page with a distance",
            });
        }
        Ok(table)
    }

    /// Reads the channel level page. The values are tenths of a dB: `-20` is
    /// -2 dB. The receiver lists all 34 channels. The channels of the current
    /// speaker setup are the shown ones, see [`TableEntry::is_shown`].
    ///
    /// The receiver answers this page with HTTP status 500 when the dials
    /// cannot be used, for example while a Dirac ART filter is active.
    ///
    /// # Errors
    ///
    /// Returns an error if the body is not valid XML, is an HTML page, is not
    /// the channel level page, or has no value. A page without content must
    /// not replace what the state has.
    pub fn parse_channel_levels(body: &[u8]) -> Result<Self, Error> {
        parse(body, "ChannelLevel", |index| {
            CHANNEL_LEVEL_ORDER.get(index).copied()
        })
    }
}

impl SpeakerTable<SpeakerGroup> {
    /// Reads the crossovers page. The values are in Hz, `0` is full range.
    ///
    /// # Errors
    ///
    /// Returns an error if the body is not valid XML, is an HTML page, is not
    /// the crossovers page, or has no value. A page without content must not
    /// replace what the state has.
    pub fn parse_crossovers(body: &[u8]) -> Result<Self, Error> {
        parse(body, "Crossovers", |index| {
            CROSSOVER_ORDER.get(index).copied()
        })
    }
}

/// Reads the `Speaker` elements of a `List`. `value` reads the number of an
/// entry. Entries that are not known or have no value are skipped. A speaker
/// is listed once, and the first entry counts.
pub(crate) fn read_entries<K: PartialEq, V>(
    list: Node<'_>,
    key: impl Fn(usize) -> Option<K>,
    value: impl Fn(i32) -> Option<V>,
) -> Vec<TableEntry<K, V>> {
    let mut entries: Vec<TableEntry<K, V>> = Vec::new();
    for speaker in list.children().filter(|c| c.is("Speaker")) {
        let index = speaker.number_attribute::<usize>("index");
        let number = speaker
            .node()
            .text()
            .and_then(|text| text.trim().parse().ok());
        if let (Some(key), Some(value)) = (index.and_then(&key), number.and_then(&value)) {
            if entries.iter().any(|known| known.key == key) {
                continue;
            }
            if entries.len() == MAX_ENTRIES {
                break;
            }
            entries.push(TableEntry {
                key,
                value,
                display: speaker.number_attribute("display"),
            });
        }
    }
    entries
}

/// Reads the `Item` elements of a `List`. Items that are not a number of the
/// type are skipped.
fn read_choices<T: std::str::FromStr>(list: Node<'_>) -> Vec<T> {
    list.children()
        .filter(|c| c.is("Item"))
        .filter_map(|item| item.node().text()?.trim().parse().ok())
        .take(MAX_ENTRIES)
        .collect()
}

fn parse<K: PartialEq>(
    body: &[u8],
    root_name: &'static str,
    key: impl Fn(usize) -> Option<K>,
) -> Result<SpeakerTable<K>, Error> {
    let node = named_root(body, root_name)?.node();
    let table = SpeakerTable {
        entries: node
            .child("List")
            .map_or_default(|list| read_entries(list.node(), key, Some)),
        choices: node
            .child("SelectableValue")
            .and_then(|selectable| selectable.node().child("List"))
            .map_or_default(|list| read_choices(list.node())),
        unit: number::<u8>(node, "Unit").and_then(DistanceUnit::from_code),
        subwoofer_count: node
            .child("SubwooferType")
            .and_then(|kind| number::<u8>(kind.node(), "CurrentNumber"))
            .and_then(|code| code.checked_sub(SUBWOOFER_CODE_BASE))
            .filter(|count| (1..=4).contains(count)),
    };
    if table.entries.is_empty()
        && table.choices.is_empty()
        && table.unit.is_none()
        && table.subwoofer_count.is_none()
    {
        return Err(Error::UnexpectedDocument {
            expected: "a page with a value",
        });
    }
    Ok(table)
}

/// Groups of the LFE distribution, in the order of the index. The indexes
/// 2 and 5 are not used.
const LFE_DISTRIBUTION_ORDER: [Option<SpeakerGroup>; 7] = [
    Some(SpeakerGroup::Front),
    Some(SpeakerGroup::Center),
    None,
    Some(SpeakerGroup::Surround),
    Some(SpeakerGroup::SurroundBack),
    None,
    Some(SpeakerGroup::FrontWide),
];

/// The number of the pages that means no LFE.
const LFE_DISTRIBUTION_OFF: i32 = 99;

/// How much of the LFE channel goes to speakers that are not subwoofers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LfeDistribution {
    /// None of it.
    Off,
    /// The level in whole dB, from -20 to 0.
    Db(i8),
}

impl LfeDistribution {
    /// The distribution for the number of a page: `99` is off, and -20 to 0
    /// is the level in dB.
    #[must_use]
    pub fn from_page_value(value: i32) -> Option<Self> {
        match value {
            LFE_DISTRIBUTION_OFF => Some(Self::Off),
            -20..=0 => i8::try_from(value).ok().map(Self::Db),
            _ => None,
        }
    }
}

code_enum! {
    /// Which low frequencies go to the subwoofer outputs: only the LFE
    /// channel, or also the low frequencies of the main channels.
    pub enum SubwooferOutputMode {
        Lfe = "1", "LFE";
        LfeAndMain = "2", "LFE + Main";
    }
}

/// The bass page of the web interface: subwoofer output, the low pass filter of
/// the LFE channel and how much LFE the speakers get.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BassSettings {
    /// Which low frequencies go to the subwoofers.
    pub subwoofer_output: Option<SubwooferOutputMode>,
    /// The `display` attribute of the subwoofer output, see
    /// [`TableEntry::is_shown`].
    pub subwoofer_output_display: Option<u8>,
    /// Low pass filter of the LFE channel in Hz.
    pub lpf_for_lfe: Option<u16>,
    /// The `display` attribute of the low pass filter.
    pub lpf_for_lfe_display: Option<u8>,
    /// Frequencies that the receiver offers for the low pass filter.
    pub lpf_choices: Vec<u16>,
    /// LFE that each group of speakers gets. The receiver takes steps of
    /// 2 dB. The speakers need to be full range. A group with a number that
    /// is not known is left out.
    pub lfe_distribution: Vec<TableEntry<SpeakerGroup, LfeDistribution>>,
    /// The `display` attribute of the whole distribution.
    pub lfe_distribution_display: Option<u8>,
}

impl BassSettings {
    /// Reads the bass page.
    ///
    /// # Errors
    ///
    /// Returns an error if the body is not valid XML, is an HTML page, is not
    /// the bass page, or has no value. A page without content must not
    /// replace what the state has.
    pub fn parse(body: &[u8]) -> Result<Self, Error> {
        let node = named_root(body, "Bass")?.node();
        let display = |child: &Child<'_>| child.number_attribute("display");
        let output = node.child("SubwooferOutput");
        let lpf = node.child("LPFforLFE");
        let distribution = node.child("LFEDistribution");
        let page = Self {
            subwoofer_output: child_with(node, "SubwooferOutput", SubwooferOutputMode::from_code),
            subwoofer_output_display: output.as_ref().and_then(display),
            lpf_for_lfe: number(node, "LPFforLFE"),
            lpf_for_lfe_display: lpf.as_ref().and_then(display),
            lpf_choices: node
                .child("SelectableValue")
                .and_then(|selectable| selectable.node().child("LPFforLFE"))
                .and_then(|lpf| lpf.node().child("List"))
                .map_or_default(|list| read_choices(list.node())),
            lfe_distribution: distribution
                .as_ref()
                .and_then(|d| d.node().child("List"))
                .map_or_default(|list| {
                    read_entries(
                        list.node(),
                        |index| LFE_DISTRIBUTION_ORDER.get(index).copied().flatten(),
                        LfeDistribution::from_page_value,
                    )
                }),
            lfe_distribution_display: distribution.as_ref().and_then(display),
        };
        if page.subwoofer_output.is_none()
            && page.lpf_for_lfe.is_none()
            && page.lpf_choices.is_empty()
            && page.lfe_distribution.is_empty()
        {
            return Err(Error::UnexpectedDocument {
                expected: "a page with a value",
            });
        }
        Ok(page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DISTANCES: &[u8] =
        include_bytes!("../tests/data/xml/AVC-A10H-web-speakers-distances.xml");
    const CHANNEL_LEVELS: &[u8] =
        include_bytes!("../tests/data/xml/AVC-A10H-web-option-channel-levels.xml");
    const CROSSOVERS: &[u8] =
        include_bytes!("../tests/data/xml/AVC-A10H-web-speakers-crossovers.xml");
    const BASS: &[u8] = include_bytes!("../tests/data/xml/AVC-A10H-web-speakers-bass.xml");

    fn entry<K: Copy>(table: &SpeakerTable<K>, index: usize) -> (K, i32, Option<u8>) {
        let entry = table.entries[index];
        (entry.key, entry.value, entry.display)
    }

    #[test]
    fn distances_of_the_a10h() {
        let table = SpeakerTable::parse_distances(DISTANCES).unwrap();
        // The page has two subwoofers.
        assert_eq!(table.subwoofer_count, Some(2));
        assert_eq!(table.entries.len(), 13);
        // Unit 3 is milliseconds: the web interface shows 2.5, 2.8, 2.7 and so on.
        let unit = table.unit.unwrap();
        assert_eq!(unit, DistanceUnit::Milliseconds);
        assert!((unit.from_raw(58) - 5.8).abs() < 1e-6);
        assert_eq!(entry(&table, 0), (Channel::FrontLeft, 25, Some(3)));
        assert_eq!(entry(&table, 2), (Channel::Center, 27, Some(3)));
        assert_eq!(entry(&table, 6), (Channel::SurroundRight, 58, Some(3)));
        // The page has front height and top middle speakers.
        assert_eq!(entry(&table, 9), (Channel::FrontHeightLeft, 6, Some(3)));
        assert_eq!(entry(&table, 11), (Channel::TopMiddleLeft, 54, Some(3)));
        assert_eq!(entry(&table, 12), (Channel::TopMiddleRight, 58, Some(3)));
        assert_eq!(table.choices.len(), 0);
    }

    #[test]
    fn channel_levels_of_the_a10h() {
        let table = SpeakerTable::parse_channel_levels(CHANNEL_LEVELS).unwrap();
        assert_eq!(table.entries.len(), 34);
        // The dial of the center was at -2 dB when the page was saved.
        assert_eq!(entry(&table, 0), (Channel::Center, -20, Some(3)));
        assert_eq!(entry(&table, 3), (Channel::FrontLeft, 0, Some(3)));
        assert_eq!(entry(&table, 9), (Channel::SurroundBack, 0, Some(1)));
        assert_eq!(entry(&table, 16), (Channel::TopMiddleLeft, 0, Some(3)));
        let shown: Vec<_> = table
            .entries
            .iter()
            .filter(|e| e.is_shown())
            .map(|e| e.key)
            .collect();
        // The page has 13 channels.
        assert_eq!(shown.len(), 13);
        assert!(shown.contains(&Channel::FrontHeightRight));
        assert!(!shown.contains(&Channel::TopFrontLeft));
    }

    #[test]
    fn bass_page_of_the_a10h() {
        let bass = BassSettings::parse(BASS).unwrap();
        assert_eq!(bass.subwoofer_output, Some(SubwooferOutputMode::Lfe));
        assert_eq!(bass.subwoofer_output_display, Some(3));
        assert_eq!(bass.lpf_for_lfe, Some(120));
        assert_eq!(
            bass.lpf_choices,
            [70, 80, 90, 100, 110, 120, 150, 180, 200, 250]
        );
        assert_eq!(bass.lfe_distribution_display, Some(1));
        let groups: Vec<_> = bass.lfe_distribution.iter().map(|e| e.key).collect();
        assert_eq!(
            groups,
            [
                SpeakerGroup::Front,
                SpeakerGroup::Center,
                SpeakerGroup::Surround,
                SpeakerGroup::SurroundBack,
                SpeakerGroup::FrontWide,
            ]
        );
        assert!(
            bass.lfe_distribution
                .iter()
                .all(|e| e.value == LfeDistribution::Off)
        );
        assert!(bass.lfe_distribution[0].is_editable());
        assert!(!bass.lfe_distribution[1].is_shown());
    }

    #[test]
    fn a_bass_page_with_missing_parts_is_empty() {
        let bass = BassSettings::parse(
            b"<Bass><SubwooferOutput>2</SubwooferOutput><LPFforLFE>x</LPFforLFE></Bass>",
        )
        .unwrap();
        assert_eq!(bass.lpf_for_lfe, None);
        assert_eq!(bass.subwoofer_output, Some(SubwooferOutputMode::LfeAndMain));
        assert_eq!(bass.lpf_choices.len(), 0);
        assert_eq!(bass.lfe_distribution.len(), 0);
        assert!(BassSettings::parse(b"<html/>").is_err());
        assert_eq!(SubwooferOutputMode::from_code("0"), None);
    }

    #[test]
    fn lfe_distribution_of_a_page_number() {
        let read = LfeDistribution::from_page_value;
        assert_eq!(read(99), Some(LfeDistribution::Off));
        assert_eq!(read(0), Some(LfeDistribution::Db(0)));
        assert_eq!(read(-20), Some(LfeDistribution::Db(-20)));
        for other in [-21, 1, 98, 100] {
            assert_eq!(read(other), None, "{other}");
        }
    }

    #[test]
    fn distance_units() {
        assert_eq!(DistanceUnit::from_code(1), Some(DistanceUnit::Meters));
        assert_eq!(DistanceUnit::from_code(2), Some(DistanceUnit::Feet));
        assert_eq!(DistanceUnit::from_code(0), None);
        assert!((DistanceUnit::Meters.from_raw(250) - 2.5).abs() < 1e-6);
        assert!((DistanceUnit::Feet.from_raw(305) - 10.0).abs() < 0.01);
        assert_eq!(DistanceUnit::Feet.symbol(), "ft");
        let entry = |display| TableEntry {
            key: (),
            value: 0,
            display,
        };
        assert!(entry(Some(3)).is_shown() && entry(Some(3)).is_editable());
        assert!(entry(Some(2)).is_shown() && !entry(Some(2)).is_editable());
        assert!(!entry(Some(1)).is_shown() && !entry(None).is_shown());
    }

    #[test]
    fn crossovers_of_the_a10h() {
        let table = SpeakerTable::parse_crossovers(CROSSOVERS).unwrap();
        assert_eq!(table.entries.len(), 6);
        assert_eq!(entry(&table, 0), (SpeakerGroup::Front, 0, Some(3)));
        assert_eq!(entry(&table, 3), (SpeakerGroup::SurroundBack, 80, Some(3)));
        assert_eq!(entry(&table, 4), (SpeakerGroup::FrontHeight, 80, Some(3)));
        assert_eq!(entry(&table, 5), (SpeakerGroup::TopMiddle, 80, Some(3)));
        assert_eq!(table.choices.len(), 13);
        assert_eq!(table.choices[..3], [0, 40, 60]);
    }

    #[test]
    fn unknown_indexes_and_bad_values_are_skipped() {
        let xml = br#"<Distances><List><Speaker index="0">5</Speaker>
            <Speaker index="99">1</Speaker><Speaker index="1">x</Speaker>
            <Speaker>3</Speaker></List></Distances>"#;
        let table = SpeakerTable::parse_distances(xml).unwrap();
        assert_eq!(table.entries.len(), 1);
        assert_eq!(table.unit, None);
        assert_eq!(table.subwoofer_count, None);
        let page = |count: &str, list: &str| {
            let xml = format!(
                "<Distances><Unit>1</Unit><SubwooferType><CurrentNumber>{count}</CurrentNumber></SubwooferType>{list}</Distances>"
            );
            SpeakerTable::parse_distances(xml.as_bytes())
        };
        let list = r#"<List><Speaker index="0">5</Speaker></List>"#;
        for code in ["4", "10", "x"] {
            assert_eq!(page(code, list).unwrap().subwoofer_count, None, "{code}");
        }
        let table = page("7", list).unwrap();
        assert_eq!(table.subwoofer_count, Some(2));
        assert_eq!(table.unit, Some(DistanceUnit::Meters));
        // A page with a unit and a subwoofer count but no distance is refused.
        assert!(page("7", "").is_err());
        assert!(SpeakerTable::parse_distances(b"<Distances><Unit>1</Unit></Distances>").is_err());
    }

    #[test]
    fn foreign_and_empty_pages_are_errors() {
        // A page of another kind or without a value must not replace the state.
        for body in [
            &b"<Error/>"[..],
            b"<Audio><Other/></Audio>",
            b"<Distances/>",
            b"<Distances><List/></Distances>",
            b"<Distances><List><Speaker index=\"99\">1</Speaker></List></Distances>",
            // The page of another table.
            CROSSOVERS,
        ] {
            assert!(SpeakerTable::parse_distances(body).is_err());
        }
        assert!(SpeakerTable::parse_channel_levels(DISTANCES).is_err());
        assert!(SpeakerTable::parse_channel_levels(b"<ChannelLevel/>").is_err());
        assert!(SpeakerTable::parse_crossovers(DISTANCES).is_err());
        assert!(SpeakerTable::parse_crossovers(b"<Crossovers><Other/></Crossovers>").is_err());
        assert_eq!(
            SpeakerTable::parse_crossovers(b"<Error/>").unwrap_err(),
            Error::UnexpectedDocument {
                expected: "Crossovers"
            }
        );
        for body in [
            &b"<Error/>"[..],
            b"<Bass/>",
            b"<Bass><Other/></Bass>",
            DISTANCES,
        ] {
            assert!(BassSettings::parse(body).is_err());
        }
    }

    #[test]
    fn bad_bodies_are_errors() {
        assert!(SpeakerTable::parse_distances(b"").is_err());
        assert!(SpeakerTable::parse_distances(b"<html></html>").is_err());
        assert!(SpeakerTable::parse_crossovers(b"<a><b></a>").is_err());
    }

    #[test]
    fn a_speaker_is_listed_once_and_the_first_entry_counts() {
        let xml = br#"<Crossovers><List>
            <Speaker index="0">80</Speaker>
            <Speaker index="0">90</Speaker>
            <Speaker index="1">60</Speaker>
            <Speaker index="0">100</Speaker>
        </List></Crossovers>"#;
        let table = SpeakerTable::parse_crossovers(xml).unwrap();
        let entries: Vec<_> = table.entries.iter().map(|e| (e.key, e.value)).collect();
        assert_eq!(
            entries,
            [(SpeakerGroup::Front, 80), (SpeakerGroup::Center, 60)]
        );
    }

    #[test]
    fn the_number_of_entries_is_limited() {
        use std::fmt::Write as _;

        let mut xml = String::from("<List>");
        for index in 0..200 {
            write!(xml, r#"<Speaker index="{index}">80</Speaker>"#).unwrap();
        }
        xml.push_str("</List>");
        let list = named_root(xml.as_bytes(), "List").unwrap();
        let entries = read_entries(list.node(), Some, Some);
        assert_eq!(entries.len(), MAX_ENTRIES);
    }
}
