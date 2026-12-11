//! The input sources of a receiver: their names, if they are in use and the
//! physical inputs that they use. Telnet reports the names and if a source is
//! in use. The other values come from the web interface.

use crate::MAX_SOURCES;
use crate::input_pages::{InputAssignment, SourceNameEntry, SourceNames};
use crate::shared::{set, set_text};
use crate::source::Source;

/// One input source.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SourceInfo {
    /// The source.
    pub source: Source,
    /// Name from the list of source names, for example `Apple TV`: the name
    /// that the user gave the source, or its default text if the user gave
    /// none. `None` if the receiver has not reported it, or reports an empty
    /// name.
    pub name: Option<String>,
    /// The source is in use. `false` if it is hidden. `None` if the receiver
    /// has not reported it.
    pub in_use: Option<bool>,
    /// The name of the source when nothing is changed, for example `Media
    /// Player`. `None` if the receiver has not reported it.
    pub default_name: Option<String>,
    /// The name that the device on the input reported itself, for example
    /// `UDP-203`. `None` if there is none or the receiver has not reported it.
    pub auto_name: Option<String>,
    /// The HDMI input of the source, for example `2`. `None` if it has none or
    /// the receiver has not reported it.
    pub hdmi_input: Option<String>,
    /// The digital input of the source, for example `COAX1` or `OPT2`.
    pub digital_input: Option<String>,
    /// The analog input of the source, for example `1`.
    pub analog_input: Option<String>,
    /// The video input of the source, for example `VIDEO1` or `COMP`.
    pub video_input: Option<String>,
}

impl SourceInfo {
    const fn new(source: Source) -> Self {
        Self {
            source,
            name: None,
            in_use: None,
            default_name: None,
            auto_name: None,
            hdmi_input: None,
            digital_input: None,
            analog_input: None,
            video_input: None,
        }
    }

    /// The name to show for the source: [`SourceInfo::name`], else
    /// [`SourceInfo::default_name`], else [`Source::display_name`].
    #[must_use]
    pub fn shown_name(&self) -> &str {
        self.name
            .as_deref()
            .or(self.default_name.as_deref())
            .unwrap_or_else(|| self.source.display_name())
    }
}

/// The sources of a receiver, in the order that the receiver reports them.
/// `SOURCE` ([`Source::MainSource`]) is not an input and is left out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceList {
    sources: Vec<SourceInfo>,
    max_name_length: Option<u8>,
}

impl SourceList {
    /// The sources, in the order that the receiver reports them.
    #[must_use]
    pub fn as_slice(&self) -> &[SourceInfo] {
        &self.sources
    }

    /// The entry of a source, see [`Source::is_same`].
    #[must_use]
    pub fn get(&self, source: &Source) -> Option<&SourceInfo> {
        self.sources.iter().find(|info| info.source.is_same(source))
    }

    /// The first source whose [`SourceInfo::name`] is this text. Spaces at
    /// the end are ignored.
    #[must_use]
    pub fn find_by_name(&self, name: &str) -> Option<&SourceInfo> {
        let name = name.trim_end();
        self.sources
            .iter()
            .find(|info| info.name.as_deref() == Some(name))
    }

    /// The longest name that the receiver accepts for a source, in characters.
    /// `None` if the receiver has not reported it.
    #[must_use]
    pub const fn max_name_length(&self) -> Option<u8> {
        self.max_name_length
    }

    /// The name to show for a source: [`SourceInfo::shown_name`] of its entry,
    /// else [`Source::display_name`].
    #[must_use]
    pub fn shown_name<'a>(&'a self, source: &'a Source) -> &'a str {
        self.get(source)
            .map_or_else(|| source.display_name(), SourceInfo::shown_name)
    }

    /// The [`SourceInfo::name`] of a source, if the receiver reported one.
    #[must_use]
    pub fn name(&self, source: &Source) -> Option<&str> {
        self.get(source)?.name.as_deref()
    }

    /// Applies the text of an `SS` event, for example `FUNMPLAY Apple TV` or
    /// `SODTV DEL`.
    ///
    /// Returns `None` if the event is not about sources. Otherwise returns
    /// true if the list changed.
    pub(crate) fn apply_ss(&mut self, parameter: &str) -> Option<bool> {
        if let Some(rest) = parameter.strip_prefix("FUN") {
            // `FUNGDN` and `FUNGAR` are lists of other names, not sources.
            if rest.starts_with("GDN") || rest.starts_with("GAR") {
                return None;
            }
            let (code, name) = split_code(rest)?;
            Some(self.set_name(code, Some(name)))
        } else if let Some(rest) = parameter.strip_prefix("SOD") {
            let (code, value) = split_code(rest)?;
            Some(match value.trim_end() {
                "USE" => self.set_in_use(code, true),
                "DEL" => self.set_in_use(code, false),
                _ => false,
            })
        } else {
            None
        }
    }

    /// Sets the name of the source with the name `source`, see
    /// [`Source::from_name`]. Spaces at the end and an empty name mean no
    /// name. Returns true if the list changed.
    pub(crate) fn set_name(&mut self, source: &str, name: Option<&str>) -> bool {
        let name = name.map(str::trim_end).filter(|name| !name.is_empty());
        self.source_named(source, |info| set_text(&mut info.name, name))
    }

    /// Sets if the source with the name `source` is in use. Returns true if
    /// the list changed.
    pub(crate) fn set_in_use(&mut self, source: &str, in_use: bool) -> bool {
        self.source_named(source, |info| set(&mut info.in_use, Some(in_use)))
    }

    /// Stores the physical inputs of the sources of the input assign page.
    /// A source that the list does not know is added, except `SOURCE`. An
    /// assignment without a known source is ignored. Returns true if the list
    /// changed.
    pub(crate) fn set_assignments(&mut self, assignments: &[InputAssignment]) -> bool {
        let mut changed = false;
        for assignment in assignments {
            let Some(source) = &assignment.source else {
                continue;
            };
            changed |= self.source(source, |info| {
                let mut changed = set_text(&mut info.hdmi_input, assignment.hdmi.as_deref());
                changed |= set_text(&mut info.digital_input, assignment.digital.as_deref());
                changed |= set_text(&mut info.analog_input, assignment.analog.as_deref());
                changed |= set_text(&mut info.video_input, assignment.video.as_deref());
                changed
            });
        }
        changed
    }

    /// Stores the default and automatic names of the source names page, and
    /// the longest name. The names that the user gave are not used: telnet
    /// reports them. A value that the page does not have keeps the old value.
    /// Returns true if the list changed.
    pub(crate) fn set_name_details(&mut self, names: &SourceNames) -> bool {
        let mut changed = match names.max_length {
            Some(length) if self.max_name_length != Some(length) => {
                self.max_name_length = Some(length);
                true
            }
            _ => false,
        };
        for SourceNameEntry {
            source,
            default_name,
            auto_name,
            ..
        } in &names.entries
        {
            let Some(source) = source else {
                continue;
            };
            changed |= self.source(source, |info| {
                default_name.store_text(&mut info.default_name)
                    | auto_name.store_text(&mut info.auto_name)
            });
        }
        changed
    }

    /// Updates a source, and adds it first if the list does not have it.
    /// Returns true if the list changed. A new source is ignored when the list
    /// is full or when it is `SOURCE`.
    fn source(&mut self, source: &Source, update: impl FnOnce(&mut SourceInfo) -> bool) -> bool {
        let found = self
            .sources
            .iter()
            .position(|info| info.source.is_same(source));
        self.update_at(found, || Some(source.clone()), update)
    }

    /// Like [`SourceList::source`], for the source with a name, see
    /// [`Source::from_name`]. A source that is not known is made only when
    /// it is added. Returns false for an empty name.
    fn source_named(&mut self, name: &str, update: impl FnOnce(&mut SourceInfo) -> bool) -> bool {
        let name = name.trim_end();
        let known = Source::KNOWN.iter().find(|source| source.has_name(name));
        let found = self.sources.iter().position(|info| {
            known.map_or_else(
                || info.source.has_name(name),
                |known| info.source.is_same(known),
            )
        });
        let make = || known.cloned().or_else(|| Source::from_name(name));
        self.update_at(found, make, update)
    }

    /// Updates the source at `found`, or adds the source that `make` gives.
    /// Returns false if `make` gives none or a source with the select text
    /// `SOURCE`.
    fn update_at(
        &mut self,
        found: Option<usize>,
        make: impl FnOnce() -> Option<Source>,
        update: impl FnOnce(&mut SourceInfo) -> bool,
    ) -> bool {
        let is_new = found.is_none();
        let index = match found {
            Some(index) => index,
            None if self.sources.len() < MAX_SOURCES => {
                let Some(source) = make()
                    .filter(|source| source.select_text() != Source::MainSource.telnet_name())
                else {
                    return false;
                };
                self.sources.push(SourceInfo::new(source));
                self.sources.len() - 1
            }
            None => return false,
        };
        update(&mut self.sources[index]) || is_new
    }
}

/// Splits `MPLAY Apple TV` into the telnet name and the rest. A telnet name
/// with a space, for example `USB DIRECT`, is kept whole, also with nothing
/// after it, so the source `USB` with the name `DIRECT` is read as
/// `USB DIRECT` without a name. `None` for the end of a list (`FUN END`) and
/// for text that has no telnet name.
fn split_code(text: &str) -> Option<(&str, &str)> {
    let long = Source::KNOWN
        .iter()
        .filter_map(Source::telnet_name)
        .filter(|code| code.contains(' '))
        .find_map(|code| {
            let rest = text.strip_prefix(code)?;
            if rest.is_empty() {
                Some((code, rest))
            } else {
                rest.strip_prefix(' ').map(|rest| (code, rest))
            }
        });
    let (code, rest) = match long {
        Some(found) => found,
        None => text.split_once(' ')?,
    };
    (!code.is_empty()).then_some((code, rest))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::source::src;

    #[test]
    fn shown_name_falls_back_to_default_name_and_display_name() {
        let mut source = SourceInfo::new(Source::MediaPlayer);
        assert_eq!(source.shown_name(), "MPLAY");
        source.default_name = Some("Media Player".to_owned());
        assert_eq!(source.shown_name(), "Media Player");
        source.name = Some("Apple TV".to_owned());
        assert_eq!(source.shown_name(), "Apple TV");
        let mut list = SourceList::default();
        assert_eq!(list.shown_name(&Source::Bluray), "BD");
        list.set_name("BD", Some("Player"));
        assert_eq!(list.shown_name(&Source::Bluray), "Player");
    }

    #[test]
    fn names_follow_events() {
        let mut list = SourceList::default();
        assert_eq!(list.apply_ss("FUNMPLAY Apple TV        "), Some(true));
        assert_eq!(list.apply_ss("FUNMPLAY Apple TV        "), Some(false));
        assert_eq!(list.apply_ss("FUNSAT/CBL TV"), Some(true));
        assert_eq!(list.name(&src("MPLAY")), Some("Apple TV"));
        assert_eq!(list.name(&src("SAT/CBL")), Some("TV"));
        assert_eq!(list.name(&src("CD")), None);
        assert_eq!(list.apply_ss("FUNMPLAY Media"), Some(true));
        assert_eq!(list.name(&src("MPLAY")), Some("Media"));
    }

    #[test]
    fn order_is_the_order_of_the_receiver() {
        let mut list = SourceList::default();
        for line in ["FUNBD Player", "SODTV DEL", "FUNTV TV Audio", "SODBD USE"] {
            list.apply_ss(line);
        }
        let codes: Vec<_> = list
            .as_slice()
            .iter()
            .map(|s| s.source.display_name())
            .collect();
        assert_eq!(codes, ["BD", "TV"]);
    }

    #[test]
    fn telnet_names_with_a_space_are_kept_whole() {
        let mut list = SourceList::default();
        assert_eq!(list.apply_ss("FUNUSB DIRECT Stick"), Some(true));
        assert_eq!(list.apply_ss("FUNUSB Old"), Some(true));
        assert_eq!(list.name(&Source::UsbDirect), Some("Stick"));
        assert_eq!(list.name(&Source::Usb), Some("Old"));
        // A name that is not known is kept as it is.
        assert_eq!(list.apply_ss("FUNNEWONE New"), Some(true));
        assert_eq!(list.name(&src("NEWONE")), Some("New"));
        assert_eq!(list.apply_ss("FUN END"), None);
        assert_eq!(list.apply_ss("FUNIPOD DIRECT"), Some(true));
        assert_eq!(list.name(&Source::IpodDirect), None);
        assert_eq!(list.as_slice().len(), 4);
    }

    #[test]
    fn xml_names_find_the_same_entry() {
        let mut list = SourceList::default();
        assert!(list.set_name("Blu-ray", Some("Player")));
        assert!(!list.set_name("BD", Some("Player")));
        assert!(list.set_in_use("M-XPORT", true));
        assert_eq!(list.name(&Source::Bluray), Some("Player"));
        assert_eq!(list.get(&Source::MxPort).unwrap().in_use, Some(true));
        assert!(!list.set_name("  ", Some("X")));
        // The two telnet names of internet radio give one entry.
        assert!(list.set_name("Internet Radio", Some("Radio")));
        assert!(list.set_name("IRP", Some("Web")));
        assert_eq!(list.name(&Source::InternetRadio), Some("Web"));
        assert_eq!(list.as_slice().len(), 3);
    }

    #[test]
    fn use_flag_follows_events() {
        let mut list = SourceList::default();
        assert_eq!(list.apply_ss("SODTV DEL"), Some(true));
        assert_eq!(list.apply_ss("SODTV DEL"), Some(false));
        assert_eq!(list.get(&src("TV")).unwrap().in_use, Some(false));
        assert_eq!(list.apply_ss("SODTV USE"), Some(true));
        assert_eq!(list.get(&src("TV")).unwrap().in_use, Some(true));
        // A flag that is not known changes nothing.
        assert_eq!(list.apply_ss("SODTV ???"), Some(false));
        assert_eq!(list.get(&src("TV")).unwrap().in_use, Some(true));
    }

    #[test]
    fn details_of_the_web_pages_join_the_sources() {
        let assignments = InputAssignment::parse(
            br#"<InputAssign><Source index="5"><Name>Apple TV</Name><HDMI>4</HDMI></Source>
            <Source index="2"><Name>Unknown</Name><HDMI>4</HDMI></Source>
            <SelectionList><HDMI><List><Item index="4">2</Item></List></HDMI></SelectionList>
            </InputAssign>"#,
        )
        .unwrap();
        let names = SourceNames::parse(
            br#"<SourceRename><CharacterMax>16</CharacterMax><Source index="5">
            <Default>Media Player</Default><Rename>Apple TV</Rename><Auto>Apple TV 4K</Auto>
            </Source></SourceRename>"#,
        )
        .unwrap();
        let mut list = SourceList::default();
        list.apply_ss("FUNMPLAY Apple TV");
        assert!(list.set_assignments(&assignments));
        assert!(!list.set_assignments(&assignments));
        assert!(list.set_name_details(&names));
        assert!(!list.set_name_details(&names));
        let source = list.get(&src("MPLAY")).unwrap();
        assert_eq!(source.name.as_deref(), Some("Apple TV"));
        assert_eq!(source.hdmi_input.as_deref(), Some("2"));
        assert_eq!(source.digital_input, None);
        assert_eq!(source.default_name.as_deref(), Some("Media Player"));
        assert_eq!(source.auto_name.as_deref(), Some("Apple TV 4K"));
        assert_eq!(list.max_name_length(), Some(16));
        // The source with an unknown index is left out.
        assert_eq!(list.as_slice().len(), 1);
        // A change on the page is a change of the list.
        let moved = InputAssignment::parse(
            br#"<InputAssign><Source index="5"><HDMI>5</HDMI></Source>
            <SelectionList><HDMI><List><Item index="5">3</Item></List></HDMI></SelectionList>
            </InputAssign>"#,
        )
        .unwrap();
        assert!(list.set_assignments(&moved));
        assert_eq!(
            list.get(&src("MPLAY")).unwrap().hdmi_input.as_deref(),
            Some("3")
        );
    }

    #[test]
    fn the_main_source_is_left_out() {
        let mut list = SourceList::default();
        assert_eq!(list.apply_ss("FUNSOURCE Source"), Some(false));
        assert_eq!(list.apply_ss("SODSOURCE USE"), Some(false));
        assert!(!list.set_name("SOURCE", Some("Source")));
        assert!(!list.set_in_use("SOURCE", true));
        assert!(!list.set_name("Source", Some("X")));
        for source in [Source::MainSource, Source::Other("SOURCE".into())] {
            let assignment = InputAssignment {
                index: 0,
                source: Some(source),
                name: "Source".to_owned(),
                hdmi: Some("1".to_owned()),
                digital: None,
                analog: None,
                video: None,
            };
            assert!(!list.set_assignments(&[assignment]));
        }
        assert_eq!(list.as_slice(), []);
    }

    #[test]
    fn the_list_is_limited() {
        let mut list = SourceList::default();
        for index in 0..MAX_SOURCES + 10 {
            let changed = list.apply_ss(&format!("FUNX{index} Name"));
            assert_eq!(changed, Some(index < MAX_SOURCES), "{index}");
        }
        assert_eq!(list.as_slice().len(), MAX_SOURCES);
        // A source that is in the list can still change.
        assert_eq!(list.apply_ss("FUNX0 Other"), Some(true));
        assert_eq!(list.name(&src("X0")), Some("Other"));
        assert_eq!(list.get(&src("X70")), None);
    }

    #[test]
    fn a_names_page_keeps_what_it_does_not_have() {
        let mut list = SourceList::default();
        let full = SourceNames::parse(
            br#"<SourceRename><CharacterMax>16</CharacterMax><Source index="5">
            <Default>Media Player</Default><Rename>A</Rename><Auto>Box</Auto>
            </Source></SourceRename>"#,
        )
        .unwrap();
        assert!(list.set_name_details(&full));
        // The page has no length and no `Default`, and an empty `Auto`.
        let partial = SourceNames::parse(
            br#"<SourceRename><Source index="5"><Rename>A</Rename><Auto/></Source></SourceRename>"#,
        )
        .unwrap();
        assert!(list.set_name_details(&partial));
        let source = list.get(&src("MPLAY")).unwrap();
        assert_eq!(list.max_name_length(), Some(16));
        assert_eq!(source.default_name.as_deref(), Some("Media Player"));
        assert_eq!(source.auto_name, None);
    }

    #[test]
    fn empty_name_is_no_name() {
        let mut list = SourceList::default();
        list.apply_ss("FUNCD CD");
        assert_eq!(list.apply_ss("FUNCD      "), Some(true));
        assert_eq!(list.name(&src("CD")), None);
        assert!(list.get(&src("CD")).is_some());
    }

    #[test]
    fn other_lines_are_not_sources() {
        let mut list = SourceList::default();
        assert_eq!(list.apply_ss("FUN END"), None);
        assert_eq!(list.apply_ss("SOD END"), None);
        assert_eq!(list.apply_ss("FUNGDNBD Blu-ray"), None);
        assert_eq!(list.apply_ss("FUNGARBD UDP-203"), None);
        assert_eq!(list.apply_ss("INFSIGRES I4K50"), None);
        assert_eq!(list.apply_ss("FUNBD"), None);
        assert_eq!(list.as_slice(), []);
    }
}
