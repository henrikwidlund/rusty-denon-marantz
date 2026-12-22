//! The client of the web interface, its port, and the pages that the
//! receiver does not have.

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::task::Poll;

use denon_marantz_proto::{
    AUDIO_CHANNELS_PATH, BASS_PATH, CROSSOVERS_PATH, DISTANCES_PATH, GeneralPage,
    INPUT_ASSIGN_PATH, PLAYBACK_2CH_PATH, SOURCE_LEVELS_PATH, SOURCE_NAMES_PATH,
    SYSTEM_SETTINGS_PATH, SettingsGroup, VIDEO_SIGNAL_PATH, VideoMenuPage,
    WEB_INTERFACE_HTTPS_PORT, WEB_INTERFACE_PORT, XLR_ASSIGN_PATH,
};
use tokio::sync::OnceCell;
use tracing::Span;

use crate::error::{ConfigRule, Error};
use crate::http::{HttpClient, HttpConfig, web_interface_scheme};
use crate::priority::Priority;

/// The ports that are tried when the port of the web interface is not known.
pub(super) const PROBE_PORTS: [u16; 2] = [WEB_INTERFACE_PORT, WEB_INTERFACE_HTTPS_PORT];

/// The page that is asked to find the port. Receivers with the web interface
/// have it, and it is small.
const PROBE_PATH: &str = SettingsGroup::General.path();

/// The pages that [`WebPages`] can hold: the pages that are read with a second
/// try after a server error. The bit of a page is its index.
const PAGES: [&str; PAGE_COUNT] = {
    const FIXED: [&str; 11] = [
        VIDEO_SIGNAL_PATH,
        AUDIO_CHANNELS_PATH,
        DISTANCES_PATH,
        CROSSOVERS_PATH,
        BASS_PATH,
        PLAYBACK_2CH_PATH,
        XLR_ASSIGN_PATH,
        INPUT_ASSIGN_PATH,
        SOURCE_NAMES_PATH,
        SOURCE_LEVELS_PATH,
        SYSTEM_SETTINGS_PATH,
    ];
    let mut pages = [""; PAGE_COUNT];
    let mut index = 0;
    let mut i = 0;
    while i < FIXED.len() {
        pages[index] = FIXED[i];
        index += 1;
        i += 1;
    }
    i = 0;
    while i < SettingsGroup::ALL.len() {
        pages[index] = SettingsGroup::ALL[i].path();
        index += 1;
        i += 1;
    }
    i = 0;
    while i < SettingsGroup::DETAILS.len() {
        pages[index] = SettingsGroup::DETAILS[i].path();
        index += 1;
        i += 1;
    }
    i = 0;
    while i < GeneralPage::ALL.len() {
        pages[index] = GeneralPage::ALL[i].path();
        index += 1;
        i += 1;
    }
    i = 0;
    while i < VideoMenuPage::ALL.len() {
        pages[index] = VideoMenuPage::ALL[i].path();
        index += 1;
        i += 1;
    }
    assert!(index == PAGE_COUNT);
    pages
};

/// Number of [`PAGES`].
const PAGE_COUNT: usize = 11
    + SettingsGroup::ALL.len()
    + SettingsGroup::DETAILS.len()
    + GeneralPage::ALL.len()
    + VideoMenuPage::ALL.len();

const _: () = assert!(PAGE_COUNT <= u64::BITS as usize);

/// A set of web interface pages, named by their paths, for example
/// [`VIDEO_SIGNAL_PATH`]. See [`MissingSources::all_web_pages`].
///
/// The `serde` feature adds `Serialize` and `Deserialize`: the set is a list
/// of paths. A path that the library does not read with a second try, for
/// example the channel level page, is ignored. Combine two sets with `|`. Get
/// the pages that two sets share with `&`.
///
/// [`MissingSources::all_web_pages`]: crate::MissingSources::all_web_pages
#[derive(Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct WebPages(u64);

impl WebPages {
    /// No page.
    pub const EMPTY: Self = Self(0);

    /// All pages that the library reads with a second try.
    pub const ALL: Self = Self(u64::MAX >> (u64::BITS as usize - PAGE_COUNT));

    /// The set with the page of `path` only. Empty if the library does not
    /// read the page with a second try, for example the channel level page.
    #[must_use]
    pub fn of(path: &str) -> Self {
        PAGES
            .iter()
            .position(|&page| page == path)
            .map_or(Self::EMPTY, |index| Self(1 << index))
    }

    /// Returns true if the set has the page of `path`.
    #[must_use]
    pub fn contains(self, path: &str) -> bool {
        self.intersects(Self::of(path))
    }

    /// Returns true if the sets have a page in common.
    #[must_use]
    pub const fn intersects(self, other: Self) -> bool {
        self.0 & other.0 != 0
    }

    /// Returns true if the set has no page.
    #[must_use]
    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// The pages that are in one of the sets or in both.
    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }

    /// The pages that are in both sets.
    #[must_use]
    pub const fn intersection(self, other: Self) -> Self {
        Self(self.0 & other.0)
    }

    /// The paths of the pages in the set.
    pub fn paths(self) -> impl Iterator<Item = &'static str> {
        PAGES
            .iter()
            .enumerate()
            .filter(move |&(index, _)| self.0 & (1 << index) != 0)
            .map(|(_, &page)| page)
    }

    /// The bits of the set.
    pub(super) const fn bits(self) -> u64 {
        self.0
    }

    /// The set with these bits.
    pub(super) const fn from_bits(bits: u64) -> Self {
        Self(bits)
    }
}

impl std::ops::BitOr for WebPages {
    type Output = Self;

    fn bitor(self, other: Self) -> Self {
        self.union(other)
    }
}

impl std::ops::BitOrAssign for WebPages {
    fn bitor_assign(&mut self, other: Self) {
        *self = self.union(other);
    }
}

impl std::ops::BitAnd for WebPages {
    type Output = Self;

    fn bitand(self, other: Self) -> Self {
        self.intersection(other)
    }
}

impl std::ops::BitAndAssign for WebPages {
    fn bitand_assign(&mut self, other: Self) {
        *self = self.intersection(other);
    }
}

impl std::fmt::Debug for WebPages {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_set().entries(self.paths()).finish()
    }
}

#[cfg(feature = "serde")]
impl serde::Serialize for WebPages {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_seq(self.paths())
    }
}

#[cfg(feature = "serde")]
impl<'de> serde::Deserialize<'de> for WebPages {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let paths = Vec::<String>::deserialize(deserializer)?;
        Ok(paths
            .iter()
            .fold(Self::EMPTY, |set, path| set | Self::of(path)))
    }
}

/// The ports that a probe of the web interface tries, see [`probe_ports`].
#[derive(Debug)]
pub(super) struct ProbePorts {
    ports: Box<[u16]>,
    /// False if HTTPS ports were left out. Then a probe in which every port
    /// refused the connection does not show that the receiver has no web
    /// interface.
    complete: bool,
}

/// The ports to try for the web interface: `ports` without the HTTPS ports
/// when the `https` feature is off.
///
/// # Errors
///
/// [`ConfigRule::NoWebInterfacePorts`] if `ports` is empty, and
/// [`ConfigRule::HttpsFeatureOff`] if all ports use HTTPS and the feature is
/// off.
pub(super) fn probe_ports(ports: &[u16]) -> Result<ProbePorts, Error> {
    if ports.is_empty() {
        return Err(Error::InvalidConfig(ConfigRule::NoWebInterfacePorts));
    }
    let usable: Box<[u16]> = ports
        .iter()
        .copied()
        .filter(|&port| web_interface_scheme(port).is_ok())
        .collect();
    if usable.is_empty() {
        return Err(Error::InvalidConfig(ConfigRule::HttpsFeatureOff));
    }
    Ok(ProbePorts {
        complete: usable.len() == ports.len(),
        ports: usable,
    })
}

/// The client of the web interface. If the port is not known, the first read
/// finds it.
#[derive(Debug)]
pub(super) struct WebInterface {
    client: OnceCell<HttpClient>,
    /// The ports to try, see [`probe_ports`].
    ports: ProbePorts,
    host: String,
    config: HttpConfig,
    priority: Arc<Priority>,
    span: Span,
}

impl WebInterface {
    /// A client for `port`, or for the port that a probe of `ports` finds if
    /// `port` is `None`.
    ///
    /// # Errors
    ///
    /// The errors of [`HttpClient::web_interface`].
    pub(super) fn new(
        host: &str,
        port: Option<u16>,
        ports: ProbePorts,
        config: HttpConfig,
        priority: Arc<Priority>,
        span: Span,
    ) -> Result<Self, Error> {
        let mut web_interface = Self {
            client: OnceCell::new(),
            ports,
            host: host.to_owned(),
            config,
            priority,
            span,
        };
        if let Some(port) = port {
            web_interface.client = OnceCell::new_with(Some(web_interface.client_for(port)?));
        }
        Ok(web_interface)
    }

    fn client_for(&self, port: u16) -> Result<HttpClient, Error> {
        Ok(HttpClient::web_interface(&self.host, port, self.config)?
            .with_priority(self.priority.clone())
            .with_span(self.span.clone()))
    }

    /// The client. If the port is not known, [`WebInterface::probe`] finds
    /// it, and `found` gets it. `refused` is called if every port of the
    /// probe refused the connection and no port was left out, see
    /// [`ProbePorts`]. Calls that wait for a failed probe run their own
    /// probe, one after the other.
    ///
    /// # Errors
    ///
    /// The error of [`WebInterface::probe`].
    pub(super) async fn client(
        &self,
        found: impl FnOnce(u16),
        refused: impl FnOnce(),
    ) -> Result<&HttpClient, Error> {
        if let Some(client) = self.client.get() {
            return Ok(client);
        }
        self.client
            .get_or_try_init(|| async {
                match self.probe().await {
                    Ok((port, client)) => {
                        tracing::debug!(host = %self.host, port, "web interface port found");
                        found(port);
                        Ok(client)
                    }
                    Err((error, all_refused)) => {
                        if all_refused {
                            refused();
                        }
                        Err(error)
                    }
                }
            })
            .await
    }

    /// Asks [`PROBE_PATH`] on all ports at the same time. Gives the first
    /// port that answers with HTTP, also with an error status, and its
    /// client.
    ///
    /// # Errors
    ///
    /// If no port answers, the error of [`probe_error`], and true if every
    /// port refused the connection and no port was left out (see
    /// [`ProbePorts`]).
    async fn probe(&self) -> Result<(u16, HttpClient), (Error, bool)> {
        type Try = Pin<Box<dyn Future<Output = (HttpClient, Result<(), Error>)> + Send>>;
        let ports = &self.ports.ports;
        let mut tries = Vec::with_capacity(ports.len());
        for &port in ports {
            let client = self.client_for(port).map_err(|error| (error, false))?;
            let request: Try = Box::pin(async move {
                let result = client.get(PROBE_PATH).await.map(drop);
                (client, result)
            });
            tries.push(Some(request));
        }
        let mut errors: Vec<Option<Error>> =
            std::iter::repeat_with(|| None).take(tries.len()).collect();
        std::future::poll_fn(|cx| {
            for (index, slot) in tries.iter_mut().enumerate() {
                let Some(request) = slot else { continue };
                let Poll::Ready((client, result)) = request.as_mut().poll(cx) else {
                    continue;
                };
                *slot = None;
                match result {
                    Ok(()) => return Poll::Ready(Ok((ports[index], client))),
                    Err(error) if error.is_status() => {
                        return Poll::Ready(Ok((ports[index], client)));
                    }
                    Err(error) => {
                        tracing::debug!(host = %self.host, port = ports[index], %error, "no web interface on port");
                        errors[index] = Some(error);
                    }
                }
            }
            if tries.iter().any(Option::is_some) {
                return Poll::Pending;
            }
            let all_refused = self.ports.complete
                && errors
                    .iter()
                    .all(|error| error.as_ref().is_some_and(Error::is_connection_refused));
            Poll::Ready(Err((probe_error(&mut errors), all_refused)))
        })
        .await
    }
}

/// The error of a probe in which no port answered, from the errors of the
/// ports in their order. A refused connection is usual on the ports that a
/// receiver does not use, so it is the error only if no port gave another
/// error that [`Error::is_unreachable`] accepts, for example a timeout.
/// Without such errors it is the error of the first port.
fn probe_error(errors: &mut [Option<Error>]) -> Error {
    let first_where = |errors: &[Option<Error>], test: fn(&Error) -> bool| {
        errors
            .iter()
            .position(|error| error.as_ref().is_some_and(test))
    };
    let index = first_where(errors, |error| {
        error.is_unreachable() && !error.is_connection_refused()
    })
    .or_else(|| first_where(errors, Error::is_unreachable))
    .unwrap_or(0);
    errors
        .get_mut(index)
        .and_then(Option::take)
        .unwrap_or(Error::NothingRead)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_page_has_its_own_bit() {
        for (index, page) in PAGES.iter().enumerate() {
            assert!(page.starts_with("/ajax/"), "{page}");
            assert_eq!(WebPages::of(page), WebPages(1 << index), "{page}");
        }
    }

    #[test]
    fn the_channel_level_page_is_not_in_the_set() {
        // It is read with one try: a Dirac ART filter makes it fail.
        assert!(WebPages::of(denon_marantz_proto::CHANNEL_LEVELS_PATH).is_empty());
        assert!(!WebPages(u64::MAX).contains(denon_marantz_proto::CHANNEL_LEVELS_PATH));
    }

    #[test]
    fn all_has_each_page() {
        assert_eq!(WebPages::ALL.paths().collect::<Vec<_>>(), PAGES);
    }

    #[test]
    fn paths_give_the_pages_back() {
        let set = WebPages::of(VIDEO_SIGNAL_PATH) | WebPages::of(SYSTEM_SETTINGS_PATH);
        assert_eq!(
            set.paths().collect::<Vec<_>>(),
            [VIDEO_SIGNAL_PATH, SYSTEM_SETTINGS_PATH]
        );
        assert!(set.contains(SYSTEM_SETTINGS_PATH));
        assert!(!set.contains(AUDIO_CHANNELS_PATH));
        assert!(!set.contains("/other"));
    }

    #[test]
    fn intersection_keeps_the_shared_pages() {
        let video = WebPages::of(VIDEO_SIGNAL_PATH);
        let system = WebPages::of(SYSTEM_SETTINGS_PATH);
        let audio = WebPages::of(AUDIO_CHANNELS_PATH);
        let set = video | system;
        assert_eq!(set.intersection(system | audio), system);
        assert_eq!(set & (system | audio), system);
        assert_eq!(set.intersection(audio), WebPages::EMPTY);
        assert_eq!(video & audio, WebPages::EMPTY);
        assert_eq!(set.intersection(WebPages::ALL), set);
        assert_eq!(set.intersection(WebPages::EMPTY), WebPages::EMPTY);
        let mut kept = set;
        kept &= video | audio;
        assert_eq!(kept, video);
    }

    #[test]
    fn a_refused_port_does_not_hide_a_timeout_of_another_port() {
        let refused = || Error::Network {
            request: "GET /".to_owned(),
            source: Box::new(std::io::Error::from(std::io::ErrorKind::ConnectionRefused)),
            sent: false,
        };
        let timeout = || Error::Timeout {
            request: "GET /".to_owned(),
            limit: std::time::Duration::from_secs(1),
            sent: true,
        };
        let bad = || Error::Stopped;
        let mut errors = [Some(refused()), Some(timeout())];
        assert!(matches!(probe_error(&mut errors), Error::Timeout { .. }));
        let mut errors = [Some(bad()), Some(refused())];
        assert!(probe_error(&mut errors).is_connection_refused());
        let mut errors = [Some(bad()), Some(timeout())];
        assert!(matches!(probe_error(&mut errors), Error::Timeout { .. }));
        let mut errors = [Some(bad()), Some(Error::NothingRead)];
        assert!(matches!(probe_error(&mut errors), Error::Stopped));
    }

    #[test]
    fn probe_ports_leave_out_https_without_the_feature() {
        assert!(matches!(
            probe_ports(&[]),
            Err(Error::InvalidConfig(ConfigRule::NoWebInterfacePorts))
        ));
        let ports = probe_ports(&PROBE_PORTS).unwrap();
        assert!(probe_ports(&[WEB_INTERFACE_PORT]).unwrap().complete);
        if cfg!(feature = "https") {
            assert_eq!(*ports.ports, PROBE_PORTS);
            assert!(ports.complete);
        } else {
            assert_eq!(*ports.ports, [WEB_INTERFACE_PORT]);
            assert!(!ports.complete);
            assert!(matches!(
                probe_ports(&[WEB_INTERFACE_HTTPS_PORT]),
                Err(Error::InvalidConfig(ConfigRule::HttpsFeatureOff))
            ));
        }
    }
}
