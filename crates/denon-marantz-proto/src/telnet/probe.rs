//! When a query without an answer shows that a receiver does not have the
//! value.

use super::query::{Query, QueryGroup};
use crate::brand::Brand;
use crate::sound_mode::SoundModeUse;
use crate::zone::Zone;

/// The state of the receiver during a probe: the state at its start and at
/// its end must both hold. A change during the probe that is undone before
/// its end is not seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeConditions {
    /// The power of the main zone, zone 2 and zone 3, in the order of
    /// [`Zone::ALL`]. True only if the zone was on at the start and at the
    /// end.
    pub zones_on: [bool; 3],
    /// The use of the sound mode of the main zone at the start and at the
    /// end.
    pub sound_modes: [SoundModeUse; 2],
}

impl ProbeConditions {
    /// Returns true if the zone was on at the start and at the end.
    #[must_use]
    pub const fn zone_on(self, zone: Zone) -> bool {
        self.zones_on[zone as usize]
    }
}

impl Query {
    /// Returns true if a query that got no answer shows that the receiver
    /// does not have the value. The receiver must have answered a query that
    /// was written later, so that it has handled this one.
    ///
    /// False if the main zone was not on, and for a value of zone 2 or zone 3
    /// while that zone was not on (the power queries `Z2?` and `Z3?` need
    /// only the main zone). False for a value that depends on the sound mode
    /// if a sound mode does not answer it or is not known
    /// ([`SoundModeUse::surely_answers`]), and for these values, which some
    /// receivers do not answer although they have them, or answer only with
    /// a signal or in some sound modes:
    ///
    /// - the values of [`QueryGroup::Signal`] and [`QueryGroup::Older`],
    /// - `CV?` (the channel volumes), `SSQS ?` (the quick select names,
    ///   Marantz `SSQSNZMA ?`), `PSIMAXSWM ?` (IMAX subwoofer mode) and `PV?`
    ///   (picture mode),
    /// - auto lip sync: some Marantz receivers answer only one of its two
    ///   queries.
    #[must_use]
    pub fn silence_proves_absent(self, conditions: ProbeConditions) -> bool {
        let zone_on = match self {
            Self::Zone2Power | Self::Zone3Power => true,
            _ => conditions.zone_on(self.zone()),
        };
        zone_on
            && conditions.zone_on(Zone::Main)
            && conditions
                .sound_modes
                .iter()
                .all(|mode| mode.surely_answers(self))
            && !self.silent_while_present()
    }

    /// The values that [`Query::silence_proves_absent`] never counts as
    /// absent, besides the sound mode values.
    fn silent_while_present(self) -> bool {
        let group = self
            .group(Brand::Denon)
            .or_else(|| self.group(Brand::Marantz));
        matches!(group, Some(QueryGroup::Signal | QueryGroup::Older))
            || matches!(
                self,
                Self::ChannelVolume
                    | Self::QuickSelectNames
                    | Self::ImaxSubwooferMode
                    | Self::PictureMode
                    | Self::AutoLipSync
                    | Self::AutoLipSyncAls
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn all_on() -> ProbeConditions {
        ProbeConditions {
            zones_on: [true; 3],
            sound_modes: [SoundModeUse::of(None); 2],
        }
    }

    #[test]
    fn values_that_some_receivers_do_not_answer_are_never_absent() {
        for &query in Query::ALL {
            let group = query
                .group(Brand::Denon)
                .or_else(|| query.group(Brand::Marantz));
            if matches!(group, Some(QueryGroup::Signal | QueryGroup::Older)) {
                assert!(!query.silence_proves_absent(all_on()), "{query:?}");
            }
        }
        assert!(!Query::VideoResolution.silence_proves_absent(all_on()));
        assert!(!Query::InstaPrevue.silence_proves_absent(all_on()));
        assert!(Query::DelayTime.silence_proves_absent(all_on()));
        assert!(Query::Mdax.silence_proves_absent(all_on()));
        for query in [
            Query::ChannelVolume,
            Query::QuickSelectNames,
            Query::ImaxSubwooferMode,
            Query::PictureMode,
            Query::AutoLipSync,
            Query::AutoLipSyncAls,
        ] {
            assert!(!query.silence_proves_absent(all_on()), "{query:?}");
        }
    }

    #[test]
    fn zones_must_be_on() {
        let zone2_off = ProbeConditions {
            zones_on: [true, false, true],
            ..all_on()
        };
        assert!(!Query::Zone2Bass.silence_proves_absent(zone2_off));
        assert!(Query::Zone2Power.silence_proves_absent(zone2_off));
        assert!(Query::Zone3Bass.silence_proves_absent(zone2_off));
        let main_off = ProbeConditions {
            zones_on: [false, true, true],
            ..all_on()
        };
        assert!(!Query::Zone2Power.silence_proves_absent(main_off));
        assert!(!Query::DelayTime.silence_proves_absent(main_off));
    }

    #[test]
    fn both_sound_modes_must_answer() {
        let stereo = SoundModeUse::of(Some("STEREO"));
        let rock = SoundModeUse::of(Some("ROCK ARENA"));
        let changed = ProbeConditions {
            sound_modes: [rock, stereo],
            ..all_on()
        };
        assert!(!Query::RoomSize.silence_proves_absent(changed));
        let rock_only = ProbeConditions {
            sound_modes: [rock, rock],
            ..all_on()
        };
        assert!(Query::RoomSize.silence_proves_absent(rock_only));
        // A mode that is not known proves nothing for room size.
        let unknown = ProbeConditions {
            sound_modes: [SoundModeUse::of(Some("NEW MODE")), rock],
            ..all_on()
        };
        assert!(!Query::RoomSize.silence_proves_absent(unknown));
        assert!(Query::DelayTime.silence_proves_absent(unknown));
    }
}
