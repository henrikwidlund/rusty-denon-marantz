//! When a query without an answer shows that a receiver does not have the
//! value.

use super::answers::answer_prefix;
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
        self.zones_on[zone.index()]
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
    ///   except the values of [`Query::is_optional_signal`],
    /// - `CV?` (the channel volumes), `SSQS ?` (the quick select names,
    ///   Marantz `SSQSNZMA ?`), `PSIMAXSWM ?` (IMAX subwoofer mode), `PV?`
    ///   (picture mode) and `DC?` (digital codec),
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

    /// Returns false for the values in the list of
    /// [`Query::silence_proves_absent`]: a probe never marks them absent.
    /// True for all other values, also for zone values and the values that
    /// depend on the sound mode.
    #[must_use]
    pub fn silence_can_prove_absent(self) -> bool {
        !self.silent_while_present()
    }

    /// The values that [`Query::silence_proves_absent`] never counts as
    /// absent, besides the sound mode values.
    fn silent_while_present(self) -> bool {
        let group = self
            .group(Brand::Denon)
            .or_else(|| self.group(Brand::Marantz));
        (matches!(group, Some(QueryGroup::Signal | QueryGroup::Older))
            && !self.is_optional_signal())
            || matches!(
                self,
                Self::ChannelVolume
                    | Self::QuickSelectNames
                    | Self::ImaxSubwooferMode
                    | Self::PictureMode
                    | Self::DigitalCodec
                    | Self::AutoLipSync
                    | Self::AutoLipSyncAls
            )
    }
}

/// The values of [`Query::is_optional_signal`].
const OPTIONAL_SIGNAL: [Query; 3] = [Query::HdrFormat, Query::MaxFrl, Query::ExtendedColorimetry];

impl Query {
    /// Returns true for the signal values that some receivers do not have:
    /// HDR (`SSINFSIGHDR ?`), the FRL rate (`SSINFSIGFRL ?`) and the extended
    /// colorimetry (`SSINFSIGECI ?`). A receiver that has them answers also
    /// without a signal, so a receiver that does not answer them does not
    /// have them. See [`SignalMisses`].
    #[must_use]
    pub fn is_optional_signal(self) -> bool {
        OPTIONAL_SIGNAL.contains(&self)
    }

    /// The value of [`Query::is_optional_signal`] that `line` belongs to.
    /// `None` for other lines.
    #[must_use]
    pub fn optional_signal_of_line(line: &str) -> Option<Self> {
        OPTIONAL_SIGNAL.into_iter().find(|query| {
            query
                .text(Brand::Denon)
                .is_some_and(|text| line.starts_with(answer_prefix(text)))
        })
    }
}

/// Counts the misses in a row of the values of [`Query::is_optional_signal`].
///
/// A miss is a query that the receiver handled and did not answer. A query
/// counts as handled when the receiver answered a query that was written
/// after it, and answered no older query after that. A line of a list does
/// not count as an answer to an older query. At [`SignalMisses::LIMIT`]
/// misses in a row the receiver does not have the value. Any line of the
/// value starts the count again.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SignalMisses {
    counts: [u8; OPTIONAL_SIGNAL.len()],
}

impl SignalMisses {
    /// The number of misses in a row that shows that the receiver does not
    /// have the value.
    pub const LIMIT: u8 = 3;

    /// Counts a miss of `query`. Returns true if the count is at
    /// [`SignalMisses::LIMIT`] after this miss. Other queries are ignored.
    pub fn miss(&mut self, query: Query) -> bool {
        self.count(query).is_some_and(|count| {
            *count = count.saturating_add(1).min(Self::LIMIT);
            *count == Self::LIMIT
        })
    }

    /// A line of `query` came: its count starts again.
    pub fn line(&mut self, query: Query) {
        if let Some(count) = self.count(query) {
            *count = 0;
        }
    }

    fn count(&mut self, query: Query) -> Option<&mut u8> {
        let index = OPTIONAL_SIGNAL.iter().position(|&value| value == query)?;
        self.counts.get_mut(index)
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
                assert_eq!(
                    query.silence_proves_absent(all_on()),
                    query.is_optional_signal(),
                    "{query:?}"
                );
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
            Query::DigitalCodec,
            Query::AutoLipSync,
            Query::AutoLipSyncAls,
        ] {
            assert!(!query.silence_proves_absent(all_on()), "{query:?}");
            assert!(!query.silence_can_prove_absent(), "{query:?}");
        }
        assert!(Query::DelayTime.silence_can_prove_absent());
        assert!(Query::HdrFormat.silence_can_prove_absent());
        assert!(!Query::VideoResolution.silence_can_prove_absent());
        for &query in Query::ALL {
            if query.silence_proves_absent(all_on()) {
                assert!(query.silence_can_prove_absent(), "{query:?}");
            }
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

    #[test]
    fn only_hdr_frl_and_colorimetry_are_optional() {
        let optional: Vec<_> = Query::ALL
            .iter()
            .copied()
            .filter(|query| query.is_optional_signal())
            .collect();
        assert_eq!(
            optional,
            [Query::HdrFormat, Query::MaxFrl, Query::ExtendedColorimetry]
        );
        for query in &optional {
            assert_eq!(query.group(Brand::Denon), Some(QueryGroup::Signal));
            assert_eq!(query.text(Brand::Denon), query.text(Brand::Marantz));
        }
    }

    #[test]
    fn lines_of_the_optional_values() {
        let of = Query::optional_signal_of_line;
        assert_eq!(of("SSINFSIGHDR I---"), Some(Query::HdrFormat));
        assert_eq!(of("SSINFSIGHDR O---"), Some(Query::HdrFormat));
        assert_eq!(of("SSINFSIGFRL I---"), Some(Query::MaxFrl));
        assert_eq!(of("SSINFSIGECI 00"), Some(Query::ExtendedColorimetry));
        assert_eq!(of("SSINFSIGRES I---"), None);
        assert_eq!(of("SSINFSIGPIX 00"), None);
        assert_eq!(of("SSINFSIGCOS 00"), None);
    }

    #[test]
    fn misses_in_a_row_reach_the_limit() {
        let mut misses = SignalMisses::default();
        assert!(!misses.miss(Query::HdrFormat));
        assert!(!misses.miss(Query::HdrFormat));
        // A line starts the count again.
        misses.line(Query::HdrFormat);
        assert!(!misses.miss(Query::HdrFormat));
        assert!(!misses.miss(Query::HdrFormat));
        assert!(misses.miss(Query::HdrFormat));
        // More misses stay at the limit.
        assert!(misses.miss(Query::HdrFormat));
        // Each value counts by itself.
        assert!(!misses.miss(Query::MaxFrl));
        // Other values are never counted.
        for _ in 0..5 {
            assert!(!misses.miss(Query::VideoResolution));
            assert!(!misses.miss(Query::DigitalCodec));
        }
    }
}
