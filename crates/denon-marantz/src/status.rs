//! Tells if a setting can be changed now, without sending anything.

use denon_marantz_proto::State;
use denon_marantz_proto::telnet::Query;

use crate::avr::Avr;
use crate::error::Error;

/// A group of settings that the receiver can refuse in some states.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Feature {
    /// Turning tone control on, and bass and treble.
    ToneControl,
    /// The Audyssey settings, except the MultEQ mode.
    Audyssey,
    /// The reference level offset.
    ReferenceLevelOffset,
    /// Dirac Live.
    Dirac,
    /// The Auro-3D mode, and the Auro-Matic preset and strength.
    Auro,
    /// The tactile transducer channel (`CVTTR`).
    TactileChannel,
}

impl Feature {
    /// A setting of the group. The block rules of this setting decide the
    /// status of the group.
    const fn query(self) -> Query {
        match self {
            Self::ToneControl => Query::ToneControl,
            Self::Audyssey => Query::DynamicEq,
            Self::ReferenceLevelOffset => Query::ReferenceLevel,
            // Not used: `Avr::setting_status` checks Dirac first.
            Self::Dirac => Query::DiracFilter,
            Self::Auro => Query::AuroPreset,
            Self::TactileChannel => Query::TactileChannel,
        }
    }
}

/// What stops a setting from being changed now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Blocker {
    /// A Dirac Live filter is selected.
    DiracFilter,
    /// Dynamic EQ is off.
    DynamicEqOff,
    /// Tone control is off. [`Avr::setting_status`] does not give it: the
    /// tone controls turn tone control on first.
    ToneControlOff,
    /// The sound mode does not use the setting. The Auro settings work only
    /// in the Auro-3D and Auro 2D Surround modes.
    SoundMode,
    /// The tactile transducer is off. The tactile channel works only while
    /// it is on.
    TactileTransducerOff,
}

impl Blocker {
    /// The blocker of a block rule with this setting.
    const fn of(by: Query) -> Option<Self> {
        match by {
            Query::DiracFilter => Some(Self::DiracFilter),
            Query::DynamicEq => Some(Self::DynamicEqOff),
            Query::ToneControl => Some(Self::ToneControlOff),
            Query::SoundMode => Some(Self::SoundMode),
            Query::TactileTransducer => Some(Self::TactileTransducerOff),
            _ => None,
        }
    }
}

impl std::fmt::Display for Blocker {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::DiracFilter => "a Dirac filter is selected",
            Self::DynamicEqOff => "Dynamic EQ is off",
            Self::ToneControlOff => "tone control is off",
            Self::SoundMode => "the sound mode does not use it",
            Self::TactileTransducerOff => "the tactile transducer is off",
        })
    }
}

/// If a setting can be changed now, as far as the state shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SettingStatus {
    /// The setting can be changed.
    Available,
    /// The receiver has the setting, but ignores it in its state now.
    Blocked(Blocker),
    /// The receiver does not have the setting.
    Unsupported,
    /// The state does not have the values that decide it yet. The setters
    /// send the command then.
    Unknown,
}

impl SettingStatus {
    /// Returns true if the setting is not blocked or unsupported.
    #[must_use]
    pub const fn can_send(self) -> bool {
        matches!(self, Self::Available | Self::Unknown)
    }
}

impl Avr {
    /// Tells if a group of settings can be changed now, with the rules of
    /// [`BLOCK_RULES`](denon_marantz_proto::BLOCK_RULES). Most typed controls
    /// check them before they send. Nothing is sent. The answer comes from
    /// the state, so it is [`SettingStatus::Unknown`] until the values that
    /// decide it are read.
    ///
    /// A setting that is not covered, for example Dynamic Volume without
    /// Audyssey, is not checked by the controls either.
    ///
    /// [`Feature::Auro`] is [`SettingStatus::Unsupported`] when the device
    /// information does not offer the Auro-Matic preset, see
    /// [`Info::offers`](crate::Info::offers). The setters then send without
    /// this check. [`Feature::TactileChannel`] is
    /// [`SettingStatus::Unsupported`] when the device information does not
    /// offer the tactile channel or the tactile transducer. Its setters send
    /// without this check.
    #[must_use]
    pub fn setting_status(&self, feature: Feature) -> SettingStatus {
        match feature {
            Feature::Dirac if self.dirac().is_ok() => return SettingStatus::Available,
            Feature::Dirac => return SettingStatus::Unsupported,
            Feature::Auro if !self.info().offers(Query::AuroPreset) => {
                return SettingStatus::Unsupported;
            }
            Feature::TactileChannel => {
                let info = self.info();
                if !info.offers(Query::TactileChannel) || !info.offers(Query::TactileTransducer) {
                    return SettingStatus::Unsupported;
                }
            }
            _ => {}
        }
        let state = self.state();
        let state = state.borrow();
        status_of(feature.query(), &state, self.dirac().is_ok())
    }

    /// Returns [`Error::AudysseyBlockedByDirac`] if a Dirac Live filter in
    /// `state` blocks the Audyssey settings.
    pub(crate) fn check_no_dirac_in(&self, state: &State) -> Result<(), Error> {
        match status_of(Feature::Audyssey.query(), state, self.dirac().is_ok()) {
            SettingStatus::Blocked(Blocker::DiracFilter) => Err(Error::AudysseyBlockedByDirac),
            _ => Ok(()),
        }
    }

    /// Returns [`Error::AuroBlockedBySoundMode`] if the sound mode in the
    /// state blocks the Auro settings.
    pub(crate) fn check_auro_sound_mode(&self) -> Result<(), Error> {
        match self.setting_status(Feature::Auro) {
            SettingStatus::Blocked(Blocker::SoundMode) => Err(Error::AuroBlockedBySoundMode),
            _ => Ok(()),
        }
    }
}

/// The status of a setting from the state. `has_dirac` tells if the receiver
/// has Dirac Live.
fn status_of(query: Query, state: &State, has_dirac: bool) -> SettingStatus {
    let mut unknown = false;
    for rule in query.block_rules() {
        match rule.blocks_now(state) {
            Some(true) => {
                if let Some(blocker) = Blocker::of(rule.by) {
                    return SettingStatus::Blocked(blocker);
                }
            }
            Some(false) => {}
            // A receiver without Dirac Live never reports a filter.
            None => unknown |= rule.by != Query::DiracFilter || has_dirac,
        }
    }
    if unknown {
        SettingStatus::Unknown
    } else {
        SettingStatus::Available
    }
}

#[cfg(test)]
mod tests {
    use denon_marantz_proto::telnet::Message;
    use denon_marantz_proto::{BLOCK_RULES, DiracFilter};

    use super::*;

    /// A state with the values of the telnet lines.
    fn state_of(lines: &[&str]) -> State {
        let mut state = State::new(false);
        for line in lines {
            state.apply_message(&Message::parse(line).unwrap());
        }
        state
    }

    #[test]
    fn every_block_rule_has_a_blocker() {
        for rule in BLOCK_RULES {
            assert!(Blocker::of(rule.by).is_some(), "{:?}", rule.by);
        }
    }

    #[test]
    fn each_feature_query_has_the_rules_of_all_its_setters() {
        let rules =
            |query: Query| -> Vec<Query> { query.block_rules().map(|rule| rule.by).collect() };
        let cases: [(Feature, &[Query]); 5] = [
            // Bass and treble turn tone control on first, so only the rules
            // of tone control count.
            (Feature::ToneControl, &[Query::ToneControl]),
            (
                Feature::Audyssey,
                &[
                    Query::DynamicEq,
                    Query::DynamicVolume,
                    Query::Lfc,
                    Query::ContainmentAmount,
                ],
            ),
            (Feature::ReferenceLevelOffset, &[Query::ReferenceLevel]),
            (
                Feature::Auro,
                &[Query::AuroMode, Query::AuroPreset, Query::AuroStrength],
            ),
            (Feature::TactileChannel, &[Query::TactileChannel]),
        ];
        for (feature, setters) in cases {
            for setter in setters {
                assert_eq!(rules(*setter), rules(feature.query()), "{setter:?}");
            }
        }
    }

    #[test]
    fn the_status_follows_the_dirac_filter_and_dynamic_eq() {
        use DiracFilter::{Off, Slot1};
        use SettingStatus::{Available, Blocked, Unknown};
        let dirac = Blocked(Blocker::DiracFilter);
        let dyn_eq_off = Blocked(Blocker::DynamicEqOff);
        // Dirac Live, filter, Dynamic EQ, then the status of tone control and
        // Audyssey, and of the reference level offset.
        let cases = [
            (true, None, None, Unknown, Unknown),
            (true, None, Some(true), Unknown, Unknown),
            (true, None, Some(false), Unknown, dyn_eq_off),
            (true, Some(Off), None, Available, Unknown),
            (true, Some(Off), Some(true), Available, Available),
            (true, Some(Off), Some(false), Available, dyn_eq_off),
            (true, Some(Slot1), None, dirac, dirac),
            (true, Some(Slot1), Some(true), dirac, dirac),
            (true, Some(Slot1), Some(false), dirac, dirac),
            (false, None, None, Available, Unknown),
            (false, None, Some(true), Available, Available),
            (false, None, Some(false), Available, dyn_eq_off),
            (false, Some(Off), None, Available, Unknown),
            (false, Some(Off), Some(true), Available, Available),
            (false, Some(Off), Some(false), Available, dyn_eq_off),
            (false, Some(Slot1), None, dirac, dirac),
            (false, Some(Slot1), Some(true), dirac, dirac),
            (false, Some(Slot1), Some(false), dirac, dirac),
        ];
        for (has_dirac, filter, dynamic_eq, other, offset) in cases {
            let filter_line = filter.map(|filter| format!("PSDIRAC {}", filter.code()));
            let dynamic_eq_line =
                dynamic_eq.map(|on| if on { "PSDYNEQ ON" } else { "PSDYNEQ OFF" });
            let lines: Vec<&str> = filter_line
                .as_deref()
                .into_iter()
                .chain(dynamic_eq_line)
                .collect();
            let state = state_of(&lines);
            assert_eq!(state.device().dirac_filter, filter);
            assert_eq!(state.device().dynamic_eq, dynamic_eq);
            let case = format!("{has_dirac} {filter:?} {dynamic_eq:?}");
            for feature in [Feature::ToneControl, Feature::Audyssey] {
                assert_eq!(
                    status_of(feature.query(), &state, has_dirac),
                    other,
                    "{case}"
                );
            }
            let status = status_of(Feature::ReferenceLevelOffset.query(), &state, has_dirac);
            assert_eq!(status, offset, "{case}");
        }
    }

    #[test]
    fn tone_control_off_does_not_block_the_tone_controls() {
        let state = state_of(&["PSDIRAC OFF", "PSTONE CTRL OFF"]);
        assert_eq!(state.device().tone_control, Some(false));
        let status = status_of(Feature::ToneControl.query(), &state, true);
        assert_eq!(status, SettingStatus::Available);
    }

    #[test]
    fn the_auro_status_follows_the_sound_mode() {
        use SettingStatus::{Available, Blocked, Unknown};
        for (lines, expected) in [
            (&[][..], Unknown),
            (&["MSNEW MODE"][..], Unknown),
            (&["MSAURO3D"][..], Available),
            (&["MSAURO2DSURR"][..], Available),
            (&["MSSTEREO"][..], Blocked(Blocker::SoundMode)),
            (&["MSNEURAL:X"][..], Blocked(Blocker::SoundMode)),
            // A Dirac filter does not block the Auro settings.
            (&["PSDIRAC 1", "MSAURO3D"][..], Available),
        ] {
            let state = state_of(lines);
            for has_dirac in [false, true] {
                let status = status_of(Feature::Auro.query(), &state, has_dirac);
                assert_eq!(status, expected, "{lines:?} {has_dirac}");
            }
        }
    }

    #[test]
    fn the_tactile_transducer_blocks_the_tactile_channel() {
        use SettingStatus::{Available, Blocked, Unknown};
        for (lines, expected) in [
            (&[][..], Unknown),
            (&["SSTTR ON"][..], Available),
            (&["SSTTR OFF"][..], Blocked(Blocker::TactileTransducerOff)),
        ] {
            let state = state_of(lines);
            let status = status_of(Feature::TactileChannel.query(), &state, false);
            assert_eq!(status, expected, "{lines:?}");
        }
    }
}
