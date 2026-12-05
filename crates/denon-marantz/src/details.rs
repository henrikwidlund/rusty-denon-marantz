//! What happened to each page of a read from the web interface.

use denon_marantz_proto::{GeneralPage, SettingsGroup, VideoMenuPage};

use crate::error::Error;

/// Why a page was not asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum SkipReason {
    /// A Dirac ART filter is active. The receiver does not answer the page
    /// while it is, so it is not asked.
    DiracArt,
    /// The source of the main zone does not report what plays.
    NoPlayingSource,
    /// The caller turned the page off.
    NotAsked,
    /// Another request already gave the values of the page, so it is not
    /// asked.
    AlreadyRead,
    /// The receiver does not have the page: it is in
    /// [`MissingSources::all_web_pages`](crate::MissingSources::all_web_pages),
    /// or [`MissingSources::web_interface`](crate::MissingSources::web_interface)
    /// is true.
    Missing,
}

/// The result for one page of the web interface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum PageStatus {
    /// The page was read and its values are in the state.
    Read,
    /// The page was not asked for.
    Skipped(SkipReason),
    /// The receiver does not have the page (HTTP status 404).
    NotFound,
    /// The receiver refused the page with this HTTP status. A receiver with a
    /// Dirac ART filter answers the channel level page with 500. A page that
    /// gives 500 can be missing, see
    /// [`MissingSources::all_web_pages`](crate::MissingSources::all_web_pages).
    Refused(u16),
    /// The receiver did not answer in time.
    NoAnswer,
    /// The receiver answered, but the answer is not a page that the library
    /// can read, or a TLS error came before the answer.
    Unreadable,
}

impl PageStatus {
    /// Returns true if the page was read.
    #[must_use]
    pub const fn is_read(self) -> bool {
        matches!(self, Self::Read)
    }

    /// Returns true if the receiver refused the page, did not answer, or
    /// gave a page that the library cannot read. A later read can work, but
    /// not always: see [`PageStatus::Refused`]. False for a page that the
    /// receiver does not have, and for a page that was read or skipped.
    #[must_use]
    pub const fn is_failed(self) -> bool {
        matches!(self, Self::Refused(_) | Self::NoAnswer | Self::Unreadable)
    }

    /// The status for a request that the receiver answered with `error`: a
    /// refusal or an answer that cannot be read.
    pub(crate) const fn of_answer_error(error: &Error) -> Self {
        match error {
            Error::Status { status: 404, .. } => Self::NotFound,
            Error::Status { status, .. } => Self::Refused(*status),
            Error::Forbidden { .. } => Self::Refused(403),
            _ => Self::Unreadable,
        }
    }

    /// Returns true if the state has the values of the page: it was read, or
    /// another request gave the values.
    #[must_use]
    pub const fn has_values(self) -> bool {
        matches!(self, Self::Read | Self::Skipped(SkipReason::AlreadyRead))
    }
}

/// The pages of [`Avr::update_speaker_details`](crate::Avr::update_speaker_details).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpeakerDetails {
    /// Speaker distances and the number of subwoofers.
    pub distances: PageStatus,
    /// Speaker crossovers.
    pub crossovers: PageStatus,
    /// The channel levels, the dials of the web interface.
    pub channel_levels: PageStatus,
    /// Subwoofer output, low pass filter and LFE distribution.
    pub bass: PageStatus,
    /// How two-channel sources are played.
    pub playback_2ch: PageStatus,
    /// What the XLR outputs of the subwoofers carry.
    pub xlr_assign: PageStatus,
}

impl SpeakerDetails {
    /// Returns true if at least one page was read.
    #[must_use]
    pub const fn any_read(&self) -> bool {
        self.distances.is_read()
            || self.crossovers.is_read()
            || self.channel_levels.is_read()
            || self.bass.is_read()
            || self.playback_2ch.is_read()
            || self.xlr_assign.is_read()
    }
}

/// The pages of [`Avr::update_source_details`](crate::Avr::update_source_details).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SourceDetails {
    /// The physical input of each source.
    pub assignments: PageStatus,
    /// The default and automatic names of the sources.
    pub names: PageStatus,
    /// The levels of the current source.
    pub levels: PageStatus,
}

impl SourceDetails {
    /// Returns true if at least one page was read.
    #[must_use]
    pub const fn any_read(&self) -> bool {
        self.assignments.is_read() || self.names.is_read() || self.levels.is_read()
    }
}

/// What happened to each page of a read of several pages. `P` names a page,
/// for example a [`SettingsGroup`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PageResults<P> {
    /// The result for each page, in the order that they were read.
    pub pages: Vec<(P, PageStatus)>,
}

impl<P: PartialEq + Copy> PageResults<P> {
    /// The result for a page.
    #[must_use]
    pub fn status(&self, page: P) -> Option<PageStatus> {
        self.pages
            .iter()
            .find(|(known, _)| *known == page)
            .map(|(_, status)| *status)
    }

    /// Returns true if at least one page was read.
    #[must_use]
    pub fn any_read(&self) -> bool {
        self.pages.iter().any(|(_, status)| status.is_read())
    }
}

/// The pages of [`Avr::update_settings_availability`](crate::Avr::update_settings_availability).
pub type SettingsAvailabilityDetails = PageResults<SettingsGroup>;

/// The pages of [`Avr::update_video_details`](crate::Avr::update_video_details).
pub type VideoMenuDetails = PageResults<VideoMenuPage>;

/// The pages of [`Avr::update_general_settings`](crate::Avr::update_general_settings).
pub type GeneralDetails = PageResults<GeneralPage>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_refused_unreadable_and_unanswered_pages_failed() {
        for (status, failed) in [
            (PageStatus::Read, false),
            (PageStatus::Skipped(SkipReason::DiracArt), false),
            (PageStatus::Skipped(SkipReason::NoPlayingSource), false),
            (PageStatus::Skipped(SkipReason::NotAsked), false),
            (PageStatus::Skipped(SkipReason::AlreadyRead), false),
            (PageStatus::Skipped(SkipReason::Missing), false),
            (PageStatus::NotFound, false),
            (PageStatus::Refused(500), true),
            (PageStatus::NoAnswer, true),
            (PageStatus::Unreadable, true),
        ] {
            assert_eq!(status.is_failed(), failed, "{status:?}");
        }
    }
}
