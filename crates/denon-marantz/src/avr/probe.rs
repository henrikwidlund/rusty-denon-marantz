//! Which values a receiver has: the firmware id and the telnet probe.

#[cfg(feature = "telnet")]
use std::borrow::Cow;
#[cfg(feature = "telnet")]
use std::time::Duration;

use denon_marantz_proto::telnet::QuerySet;
#[cfg(feature = "telnet")]
use denon_marantz_proto::telnet::{ProbeConditions, Query, query_for_text};
#[cfg(feature = "telnet")]
use denon_marantz_proto::{Power, SoundModeUse, State, Zone};

use super::Avr;
#[cfg(feature = "telnet")]
use crate::error::Error;
#[cfg(feature = "telnet")]
use crate::telnet::{AskTexts, power_query};

/// The firmware of a receiver from each source that gives it.
///
/// It shows if a stored [`Probe`] is for the firmware that the receiver has
/// now. See [`Avr::firmware`]. The sources can give other forms for one
/// firmware, so only the values of one source are compared.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct FirmwareIds {
    /// The version of the HEOS player of the receiver. `None` if
    /// [`Avr::heos`] has no player, its state is not known, the version is
    /// blank, or the `heos` feature is off.
    pub heos: Option<String>,
    /// The firmware from the device description, see
    /// [`Info::firmware`](crate::Info::firmware).
    pub description: Option<String>,
}

impl FirmwareIds {
    /// Returns `Some(true)` if a source that both have gives another value,
    /// `Some(false)` if all such sources give the same value, and `None` if
    /// no source is known on both sides.
    #[must_use]
    pub fn differs_from(&self, other: &Self) -> Option<bool> {
        let differs = |a: &Option<String>, b: &Option<String>| {
            a.as_ref().zip(b.as_ref()).map(|(a, b)| a != b)
        };
        match (
            differs(&self.heos, &other.heos),
            differs(&self.description, &other.description),
        ) {
            (None, None) => None,
            (heos, description) => Some(heos == Some(true) || description == Some(true)),
        }
    }

    /// Returns true if no source gave a value.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.heos.is_none() && self.description.is_none()
    }
}

/// The result of [`Avr::telnet_probe`]. Each value that was asked is in
/// exactly one of the sets. Values that [`Info::offers`](crate::Info::offers)
/// gave false for (ignoring [`Info::absent`](crate::Info::absent)) were not
/// asked and are in no set.
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
#[cfg_attr(feature = "serde", serde(default))]
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Probe {
    /// The firmware at the time of the probe, see [`Avr::firmware`]. Without
    /// the HEOS version (HEOS not ready at the probe), a later firmware
    /// update may not show in [`Probe::firmware_changed`]: set it again from
    /// [`Avr::firmware`] when HEOS is ready.
    pub firmware: FirmwareIds,
    /// True if the power query was written after each other query, no other
    /// write of it waited for an answer then, the receiver answered it (a
    /// late answer to an older write without an answer does not count), and
    /// the time limit did not come first. The receiver handles the queries
    /// in the order of their writes, so it handled all of them. If false,
    /// every value without an answer is in [`Probe::unknown`]: probe again.
    /// A refresh during the probe, or a refresh or a power query that waits
    /// when the probe starts, can make it false. A query that was written
    /// again after the power query (for example by a refresh or a signal
    /// check) and got no answer is in [`Probe::unknown`] too.
    ///
    /// The answer is matched by its text. So a `ZM` or `PW` line that does
    /// not answer the last write can also count: a very late answer to an
    /// older write, the answer to a keep-alive `PW?`, a power command sent
    /// during the probe, or a power change of another client. Then a value
    /// can be in [`Probe::absent`] although the receiver did not handle its
    /// query yet. This is rare: probe again if a value looks wrong.
    pub complete: bool,
    /// Values that the receiver answered.
    pub answered: QuerySet,
    /// Values that the receiver does not have: no answer, the probe is
    /// [`Probe::complete`], the value was not written again after the power
    /// query, and the conditions of
    /// [`Query::silence_proves_absent`](denon_marantz_proto::telnet::Query::silence_proves_absent)
    /// held. To store them, use [`Probe::absent_after`].
    pub absent: QuerySet,
    /// Values without an answer that may still be there, for example values
    /// of the signal or of a zone that was off.
    pub unknown: QuerySet,
    /// The highest quick select (or SMART select) that the receiver has
    /// reported in its quick select names, also one with no name. The names
    /// in the state count, also those from before the probe. `None` if
    /// [`Query::QuickSelectNames`](denon_marantz_proto::telnet::Query::QuickSelectNames)
    /// is not in [`Probe::answered`].
    /// [`Info::reported_quick_selects`](crate::Info::reported_quick_selects)
    /// of [`Avr::info`] is at least this value. For a connect without stored
    /// [`Info`](crate::Info), pass it to
    /// [`AvrBuilder::quick_selects`](crate::AvrBuilder::quick_selects) if it
    /// is not `None`.
    pub quick_selects: Option<u8>,
}

impl Probe {
    /// Returns `Some(true)` if the receiver has other firmware now: then
    /// probe again. `None` if no source is known on both sides: check again
    /// later, for example when HEOS is ready. See
    /// [`FirmwareIds::differs_from`].
    #[must_use]
    pub fn firmware_changed(&self, now: &FirmwareIds) -> Option<bool> {
        self.firmware.differs_from(now)
    }

    /// The absent values to store after this probe, from the `stored` ones
    /// (the current [`Info::absent`](crate::Info::absent): earlier probes and
    /// the values of [`Avr::watch_absent`](crate::Avr::watch_absent)):
    /// [`Probe::absent`], and each stored value that is not in
    /// [`Probe::answered`]. A value in [`Probe::unknown`] keeps what
    /// an earlier probe found, for example a value of a zone that was off.
    /// A value that a probe never marks absent is dropped, see
    /// [`Query::silence_can_prove_absent`][can_prove].
    /// Pass the result to [`AvrBuilder::absent`](crate::AvrBuilder::absent),
    /// to [`Avr::set_absent`](crate::Avr::set_absent), or store it in
    /// [`Info::absent`](crate::Info::absent).
    ///
    /// [can_prove]: denon_marantz_proto::telnet::Query::silence_can_prove_absent
    #[must_use]
    pub fn absent_after(&self, stored: QuerySet) -> QuerySet {
        stored
            .iter()
            .filter(|&query| !self.answered.contains(query))
            .chain(self.absent.iter())
            .filter(|&query| query.silence_can_prove_absent())
            .collect()
    }
}

impl Avr {
    /// The firmware of the receiver: the version of its HEOS player while
    /// [`Avr::heos`] has it, and [`Info::firmware`](crate::Info::firmware).
    /// Receivers with HEOS give both; others may give none.
    ///
    /// [`Info::firmware`](crate::Info::firmware) is read only by a connect
    /// without [`AvrBuilder::known`](crate::AvrBuilder::known), so the HEOS
    /// version shows an update sooner. Before a probe of a receiver with HEOS,
    /// wait until [`Avr::watch_heos_status`] is ready, so that the probe has
    /// the HEOS version. A receiver without a firmware id does not show a
    /// firmware update here. A firmware update can change the device
    /// information: [`Started::info_check`](crate::Started::info_check) and
    /// [`Avr::verify`] find that.
    #[must_use]
    pub fn firmware(&self) -> FirmwareIds {
        #[cfg(feature = "heos")]
        let heos = self.heos().and_then(|player| {
            player
                .with_state(|state| {
                    state
                        .player
                        .version
                        .as_deref()
                        .map(str::trim)
                        .filter(|version| !version.is_empty())
                        .map(str::to_owned)
                })
                .flatten()
        });
        #[cfg(not(feature = "heos"))]
        let heos = None;
        FirmwareIds {
            heos,
            description: self.info().firmware.clone(),
        }
    }

    /// Asks the receiver on telnet for each value that
    /// [`Info::offers`](crate::Info::offers) gives, also those of
    /// [`Info::absent`](crate::Info::absent), and finds out which values the
    /// receiver does not have. Only queries that read are sent. Use it when
    /// setting up a receiver, and again when [`Probe::firmware_changed`]
    /// gives `Some(true)`. For a receiver with HEOS, probe after
    /// [`Avr::watch_heos_status`] is ready, see [`Probe::firmware`].
    ///
    /// It first waits for the queries that wait already
    /// ([`Avr::telnet_sync`], with its own time limit). Then it sends the
    /// queries and the power query last (`ZM?`, or `PW?` on a receiver with
    /// one zone), and waits for the answers as [`Avr::telnet_ask_wait`]
    /// does, until `limit`. A value without an answer is in
    /// [`Probe::absent`] only if the probe is [`Probe::complete`] (see there
    /// for the rules) and the conditions of
    /// [`Query::silence_proves_absent`](denon_marantz_proto::telnet::Query::silence_proves_absent)
    /// held at the start and at the end: the power and the sound mode come
    /// from the state. A change during the probe that is undone before its
    /// end is not seen. Else it is in [`Probe::unknown`]. Late answers and
    /// answers to other clients count as answers.
    ///
    /// It sends one query for each value, so it takes many seconds, and
    /// longer while the receiver sends many lines, because the queries wait
    /// for quiet. On a time limit, [`Probe::complete`] is false, and the
    /// queries that wait stay in the queue and are still sent: probe again
    /// with a larger `limit`.
    ///
    /// # Errors
    ///
    /// Returns [`Error::NotConnected`] if the telnet connection is not open
    /// or ends first, the errors of [`Avr::telnet_sync`], and
    /// [`Error::MainZoneOff`] if the state does not show the main zone as on
    /// after the wait for the queries that wait already.
    #[cfg(feature = "telnet")]
    pub async fn telnet_probe(&self, limit: Duration) -> Result<Probe, Error> {
        self.in_span(self.telnet_probe_in(limit)).await
    }

    /// See [`Avr::telnet_probe`].
    #[cfg(feature = "telnet")]
    async fn telnet_probe_in(&self, limit: Duration) -> Result<Probe, Error> {
        if !self.telnet.is_connected() {
            return Err(Error::NotConnected);
        }
        self.telnet.sync().await?;
        let before = self.channels.read(probe_state);
        if !before.zone_on(Zone::Main) {
            return Err(Error::MainZoneOff);
        }
        let info = self.info();
        let brand = info.brand;
        let offered = super::Offered {
            absent: QuerySet::EMPTY,
            ..info.offered()
        };
        let asked: QuerySet = Query::ALL
            .iter()
            .copied()
            .filter(|&query| offered.offers(query))
            .collect();
        let power = power_query(info.single_zone());
        let mut texts = AskTexts::with_capacity(asked.len() + 1);
        for query in asked.iter().filter_map(|query| query.text(brand)) {
            texts.push(Cow::Borrowed(query), true);
        }
        texts.push(Cow::Borrowed(power), true);
        let (wait, order) = self.telnet.ask_wait_in_order(texts, limit).await?;
        let after = self.channels.read(probe_state);
        let silent: QuerySet = wait
            .unanswered
            .iter()
            .filter(|text| *text != power)
            .filter_map(|text| query_for_text(text))
            .collect();
        let conditions = ProbeConditions {
            zones_on: Zone::ALL.map(|zone| before.zone_on(zone) && after.zone_on(zone)),
            sound_modes: [before.sound_modes[0], after.sound_modes[0]],
        };
        let complete = order.proven && !wait.timed_out;
        // A query that was written again after the power query is not
        // proven to be handled.
        let late: QuerySet = order
            .late
            .iter()
            .filter_map(|text| query_for_text(text))
            .collect();
        let mut probe = sort_values(asked, silent, late, complete, conditions);
        probe.firmware = self.firmware();
        let names = self
            .channels
            .read(|state| state.device().quick_select_names.len());
        probe.quick_selects = reported_quick_selects(probe.answered, names);
        tracing::debug!(absent = ?probe.absent, unknown = ?probe.unknown, "telnet probe");
        Ok(probe)
    }
}

/// Puts each asked value into one set of a [`Probe`]: answered if it is not
/// `silent`, absent if the probe is complete, the value was not written
/// again after the last query (`late`) and the conditions prove it, else
/// unknown.
#[cfg(feature = "telnet")]
fn sort_values(
    asked: QuerySet,
    silent: QuerySet,
    late: QuerySet,
    complete: bool,
    conditions: ProbeConditions,
) -> Probe {
    let mut probe = Probe {
        complete,
        ..Probe::default()
    };
    for query in asked.iter() {
        let set = if !silent.contains(query) {
            &mut probe.answered
        } else if complete && !late.contains(query) && query.silence_proves_absent(conditions) {
            &mut probe.absent
        } else {
            &mut probe.unknown
        };
        set.insert(query);
    }
    probe
}

/// The value of [`Probe::quick_selects`]: `names`, the length of the list of
/// quick select names in the state, if the receiver answered the query of
/// the names.
#[cfg(feature = "telnet")]
fn reported_quick_selects(answered: QuerySet, names: usize) -> Option<u8> {
    answered
        .contains(Query::QuickSelectNames)
        .then(|| u8::try_from(names).unwrap_or(u8::MAX))
}

/// The conditions that `state` shows at one time: the power of each zone,
/// and the use of the sound mode of the main zone in both entries of
/// `sound_modes`.
#[cfg(feature = "telnet")]
fn probe_state(state: &State) -> ProbeConditions {
    let mode = SoundModeUse::of(state.zone(Zone::Main).sound_mode.as_deref());
    ProbeConditions {
        zones_on: Zone::ALL.map(|zone| state.zone(zone).power == Some(Power::On)),
        sound_modes: [mode; 2],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn firmware_changes_only_within_one_source() {
        let ids = |heos: Option<&str>, description: Option<&str>| FirmwareIds {
            heos: heos.map(str::to_owned),
            description: description.map(str::to_owned),
        };
        let probe = Probe {
            firmware: ids(Some("3.139.175"), None),
            ..Probe::default()
        };
        assert_eq!(
            probe.firmware_changed(&ids(Some("3.139.175"), Some("1.0"))),
            Some(false)
        );
        assert_eq!(
            probe.firmware_changed(&ids(Some("3.140.0"), None)),
            Some(true)
        );
        assert_eq!(probe.firmware_changed(&ids(None, Some("153951"))), None);
        assert_eq!(probe.firmware_changed(&FirmwareIds::default()), None);
        assert_eq!(
            Probe::default().firmware_changed(&ids(Some("3.140.0"), Some("2.0"))),
            None
        );
        let described = Probe {
            firmware: ids(None, Some("1.0")),
            ..Probe::default()
        };
        assert_eq!(
            described.firmware_changed(&ids(Some("3.140.0"), Some("2.0"))),
            Some(true)
        );
        let both = Probe {
            firmware: ids(Some("3.139.175"), Some("1.0")),
            ..Probe::default()
        };
        assert_eq!(
            both.firmware_changed(&ids(Some("3.139.175"), Some("2.0"))),
            Some(true)
        );
        assert!(FirmwareIds::default().is_empty());
        assert!(!ids(None, Some("1.0")).is_empty());
    }

    #[cfg(feature = "telnet")]
    #[test]
    fn quick_selects_need_an_answer_to_the_names() {
        use denon_marantz_proto::telnet::Query;
        let names = QuerySet::EMPTY.with(Query::QuickSelectNames);
        assert_eq!(reported_quick_selects(names, 5), Some(5));
        assert_eq!(reported_quick_selects(names, 0), Some(0));
        assert_eq!(reported_quick_selects(names, usize::MAX), Some(u8::MAX));
        let other = QuerySet::EMPTY.with(Query::Mute);
        assert_eq!(reported_quick_selects(other, 5), None);
    }

    #[cfg(feature = "telnet")]
    #[test]
    fn values_are_sorted_by_answer_order_and_conditions() {
        let asked: QuerySet = [
            Query::Mute,
            Query::DelayTime,
            Query::AudioDelay,
            Query::ChannelVolume,
            Query::Zone2Bass,
        ]
        .into_iter()
        .collect();
        let silent: QuerySet = [
            Query::DelayTime,
            Query::AudioDelay,
            Query::ChannelVolume,
            Query::Zone2Bass,
        ]
        .into_iter()
        .collect();
        let late = QuerySet::EMPTY.with(Query::AudioDelay);
        let conditions = ProbeConditions {
            zones_on: [true, false, true],
            sound_modes: [SoundModeUse::of(Some("STEREO")); 2],
        };
        let probe = sort_values(asked, silent, late, true, conditions);
        assert!(probe.complete);
        assert_eq!(probe.answered, QuerySet::EMPTY.with(Query::Mute));
        assert_eq!(probe.absent, QuerySet::EMPTY.with(Query::DelayTime));
        let unknown: QuerySet = [Query::AudioDelay, Query::ChannelVolume, Query::Zone2Bass]
            .into_iter()
            .collect();
        assert_eq!(probe.unknown, unknown);
        // Not complete: no value is absent.
        let probe = sort_values(asked, silent, late, false, conditions);
        assert!(!probe.complete);
        assert_eq!(probe.answered, QuerySet::EMPTY.with(Query::Mute));
        assert!(probe.absent.is_empty());
        assert_eq!(probe.unknown, silent);
        // A value that was not asked is in no set.
        let probe = sort_values(QuerySet::EMPTY, silent, late, true, conditions);
        assert_eq!(
            probe,
            Probe {
                complete: true,
                ..Probe::default()
            }
        );
    }

    #[test]
    fn stored_absent_values_stay_until_answered() {
        use denon_marantz_proto::telnet::Query;
        let probe = Probe {
            complete: true,
            answered: QuerySet::EMPTY.with(Query::Mute),
            absent: QuerySet::EMPTY.with(Query::DelayTime),
            unknown: QuerySet::EMPTY.with(Query::Zone2Bass),
            ..Probe::default()
        };
        let stored: QuerySet = [Query::Mute, Query::Zone2Bass, Query::Mdax]
            .into_iter()
            .collect();
        let after: QuerySet = [Query::Zone2Bass, Query::Mdax, Query::DelayTime]
            .into_iter()
            .collect();
        assert_eq!(probe.absent_after(stored), after);
        assert_eq!(probe.absent_after(QuerySet::EMPTY), probe.absent);
    }

    #[test]
    fn stored_values_a_probe_never_marks_are_dropped() {
        use denon_marantz_proto::telnet::Query;
        let probe = Probe {
            complete: true,
            absent: QuerySet::EMPTY.with(Query::PictureMode),
            unknown: [Query::HdrFormat, Query::DigitalCodec]
                .into_iter()
                .collect(),
            ..Probe::default()
        };
        let stored: QuerySet = [Query::HdrFormat, Query::DigitalCodec, Query::ChannelVolume]
            .into_iter()
            .collect();
        assert_eq!(
            probe.absent_after(stored),
            QuerySet::EMPTY.with(Query::HdrFormat)
        );
    }

    #[cfg(feature = "serde")]
    #[test]
    fn probes_survive_serde() {
        use denon_marantz_proto::telnet::Query;
        let probe = Probe {
            firmware: FirmwareIds {
                heos: Some("3.139.175".to_owned()),
                description: None,
            },
            complete: true,
            answered: QuerySet::EMPTY.with(Query::Mute),
            absent: QuerySet::EMPTY.with(Query::DelayTime),
            unknown: QuerySet::EMPTY.with(Query::ChannelVolume),
            quick_selects: Some(5),
        };
        let text = serde_json::to_string(&probe).unwrap();
        assert_eq!(
            text,
            r#"{"firmware":{"heos":"3.139.175","description":null},"complete":true,"answered":["MU?"],"absent":["PSDEL ?"],"unknown":["CV?"],"quick_selects":5}"#
        );
        assert_eq!(serde_json::from_str::<Probe>(&text).unwrap(), probe);
        // Fields that a stored value does not have get their default.
        assert_eq!(
            serde_json::from_str::<Probe>("{}").unwrap(),
            Probe::default()
        );
    }
}
