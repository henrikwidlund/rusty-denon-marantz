//! How settings act on other settings: the values that the receiver changes
//! without sending them, and the settings that stop others from changing.

use crate::state::{DeviceState, Setting};
use crate::telnet::{Command, Query};
use crate::{DiracFilter, Zone};

/// Values that a speaker preset change sets again. The values after the
/// first two are the ones that a Dirac filter change sets again.
const AFTER_SPEAKER_PRESET: &[Query] = &[
    Query::DiracSlots,
    Query::DiracFilter,
    Query::ToneControl,
    Query::Bass,
    Query::Treble,
    Query::MultEq,
    Query::DynamicEq,
    Query::ReferenceLevel,
    Query::DynamicVolume,
];

/// Values that a Dirac filter change sets again: tone control and the
/// Audyssey values.
const AFTER_DIRAC_FILTER: &[Query] = AFTER_SPEAKER_PRESET.split_at(2).1;

impl Setting {
    /// The values that the receiver changes when this setting changes, but
    /// does not send. Ask for them after a short wait. `zone` is the zone of
    /// the [`Change`](crate::Change). Empty for most settings.
    ///
    /// For example, a new Dirac filter changes tone control and the Audyssey
    /// values, and a new source of the main zone changes the digital input
    /// mode. The list does not give the time to wait. It also has the values
    /// that change in turn. A source change that comes from new source names,
    /// see [`State::take_follow_ups`](crate::State::take_follow_ups), gives
    /// the same list.
    ///
    /// The first answer to a query, for example at connect, also gives a
    /// [`Change`](crate::Change). A receiver may not have all the values of
    /// the list; it does not answer queries for values that it does not have.
    #[must_use]
    pub const fn quiet_changes(self, zone: Option<Zone>) -> &'static [Query] {
        match self {
            Self::SpeakerPreset => AFTER_SPEAKER_PRESET,
            Self::DiracFilter => AFTER_DIRAC_FILTER,
            Self::DynamicEq => &[Query::ReferenceLevel],
            Self::MultiEq => &[
                Query::DynamicEq,
                Query::ReferenceLevel,
                Query::DynamicVolume,
            ],
            Self::Source if matches!(zone, Some(Zone::Main)) => &[Query::DigitalCodec],
            _ => &[],
        }
    }
}

/// A setting that stops other settings from changing while it does not have
/// a certain value. The receiver ignores changes of the blocked settings
/// then. It sends no answer and no error.
///
/// A blocked setting can block others in turn: a Dirac filter blocks tone
/// control, and tone control off blocks bass and treble. The rules are for
/// the main zone.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct BlockRule {
    /// The setting that blocks.
    pub by: Query,
    /// The command that sets the value of `by` that lets the blocked settings
    /// change.
    pub allow: Command<'static>,
    /// The settings that the receiver ignores while `by` does not have the
    /// value that `allow` sets.
    pub blocks: &'static [Query],
    /// Tells if `by` has the value that `allow` sets. `None` if the state
    /// does not have the value.
    allowed: fn(&DeviceState) -> Option<bool>,
}

impl BlockRule {
    /// Tells if the rule blocks now, as far as the state shows. `None` if the
    /// state does not have the value of `by` yet. A receiver without Dirac
    /// Live never sends a filter, so the Dirac filter rule stays `None` there.
    #[must_use]
    pub fn blocks_now(&self, device: &DeviceState) -> Option<bool> {
        (self.allowed)(device).map(|allowed| !allowed)
    }
}

impl Query {
    /// The rules of [`BLOCK_RULES`] that block this setting, in table order.
    /// Only the direct rules: the setting `by` of a rule can have rules of its
    /// own.
    pub fn block_rules(self) -> impl Iterator<Item = &'static BlockRule> {
        BLOCK_RULES
            .iter()
            .filter(move |rule| rule.blocks.contains(&self))
    }
}

/// All block rules. When several rules block a setting, the first one is the
/// one to report.
pub const BLOCK_RULES: &[BlockRule] = &[
    BlockRule {
        by: Query::DiracFilter,
        allow: Command::SetDiracFilter(DiracFilter::Off),
        blocks: &[
            Query::ToneControl,
            Query::DynamicEq,
            Query::ReferenceLevel,
            Query::DynamicVolume,
            Query::Lfc,
            Query::ContainmentAmount,
        ],
        allowed: |device| device.dirac_filter.map(|filter| filter == DiracFilter::Off),
    },
    BlockRule {
        by: Query::DynamicEq,
        allow: Command::DynamicEq(true),
        blocks: &[Query::ReferenceLevel],
        allowed: |device| device.dynamic_eq,
    },
    BlockRule {
        by: Query::ToneControl,
        allow: Command::ToneControl(true),
        blocks: &[Query::Bass, Query::Treble],
        allowed: |device| device.tone_control,
    },
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::State;
    use crate::brand::Brand;
    use crate::telnet::{Message, query_for_command};

    fn apply(state: &mut State, line: &str) -> Option<crate::Change> {
        state.apply_message(&Message::parse(line).unwrap())
    }

    #[test]
    fn the_changes_of_events_find_their_quiet_changes() {
        let mut state = State::new(false);
        for (line, expected) in [
            ("SPPR 2", AFTER_SPEAKER_PRESET),
            ("PSDIRAC 2", AFTER_DIRAC_FILTER),
            ("PSDYNEQ ON", &[Query::ReferenceLevel]),
            (
                "PSMULTEQ:AUDYSSEY",
                &[
                    Query::DynamicEq,
                    Query::ReferenceLevel,
                    Query::DynamicVolume,
                ],
            ),
            ("SICD", &[Query::DigitalCodec]),
            ("Z2CD", &[]),
            ("Z3CD", &[]),
            ("PSBAS 52", &[]),
        ] {
            let change = apply(&mut state, line).unwrap();
            assert_eq!(
                change.setting.quiet_changes(change.zone),
                expected,
                "{line}"
            );
        }
    }

    #[test]
    fn a_dirac_filter_sets_tone_and_audyssey_again() {
        assert_eq!(
            AFTER_DIRAC_FILTER,
            [
                Query::ToneControl,
                Query::Bass,
                Query::Treble,
                Query::MultEq,
                Query::DynamicEq,
                Query::ReferenceLevel,
                Query::DynamicVolume,
            ]
        );
    }

    #[test]
    fn each_list_has_the_values_that_change_in_turn() {
        let causes = [
            (Query::DiracFilter, Setting::DiracFilter),
            (Query::MultEq, Setting::MultiEq),
            (Query::DynamicEq, Setting::DynamicEq),
        ];
        for setting in [
            Setting::SpeakerPreset,
            Setting::DiracFilter,
            Setting::MultiEq,
            Setting::DynamicEq,
        ] {
            let list = setting.quiet_changes(None);
            for (query, cause) in causes {
                if list.contains(&query) {
                    for value in cause.quiet_changes(None) {
                        assert!(list.contains(value), "{setting:?} {value:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn source_changes_only_count_for_the_main_zone() {
        assert_eq!(
            Setting::Source.quiet_changes(Some(Zone::Main)),
            [Query::DigitalCodec]
        );
        assert_eq!(Setting::Source.quiet_changes(Some(Zone::Zone2)), []);
        assert_eq!(Setting::Source.quiet_changes(None), []);
    }

    #[test]
    fn every_query_of_the_tables_has_a_text_for_both_brands() {
        let quiet = [
            Setting::SpeakerPreset,
            Setting::DiracFilter,
            Setting::DynamicEq,
            Setting::MultiEq,
        ]
        .into_iter()
        .flat_map(|setting| setting.quiet_changes(None))
        .chain(Setting::Source.quiet_changes(Some(Zone::Main)));
        let blocked = BLOCK_RULES
            .iter()
            .flat_map(|rule| rule.blocks.iter().chain([&rule.by]));
        for query in quiet.chain(blocked) {
            for brand in [Brand::Denon, Brand::Marantz] {
                assert!(query.text(brand).is_some(), "{query:?} {brand:?}");
            }
        }
    }

    #[test]
    fn rules_are_unknown_until_the_state_has_the_value() {
        let state = State::new(false);
        for rule in BLOCK_RULES {
            assert_eq!(rule.blocks_now(state.device()), None, "{:?}", rule.by);
        }
    }

    #[test]
    fn the_allow_command_ends_the_block() {
        for rule in BLOCK_RULES {
            for brand in [Brand::Denon, Brand::Marantz] {
                let mut line = String::new();
                rule.allow.write_line(brand, Zone::Main, &mut line).unwrap();
                let line = line.trim_end_matches('\r');
                assert_eq!(query_for_command(line), Some(rule.by), "{line}");
                let mut state = State::new(false);
                apply(&mut state, line);
                assert_eq!(rule.blocks_now(state.device()), Some(false), "{line}");
            }
        }
    }

    #[test]
    fn other_values_block() {
        for (line, by) in [
            ("PSDIRAC 1", Query::DiracFilter),
            ("PSDIRAC 3", Query::DiracFilter),
            ("PSDYNEQ OFF", Query::DynamicEq),
            ("PSTONE CTRL OFF", Query::ToneControl),
        ] {
            let mut state = State::new(false);
            apply(&mut state, line);
            let rule = BLOCK_RULES.iter().find(|rule| rule.by == by).unwrap();
            assert_eq!(rule.blocks_now(state.device()), Some(true), "{line}");
        }
    }

    #[test]
    fn a_dirac_filter_is_reported_before_dynamic_eq_off() {
        let rules: Vec<_> = Query::ReferenceLevel
            .block_rules()
            .map(|rule| rule.by)
            .collect();
        assert_eq!(rules, [Query::DiracFilter, Query::DynamicEq]);
    }
}
