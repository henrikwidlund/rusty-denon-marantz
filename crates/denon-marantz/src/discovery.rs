//! Finding receivers on the network with SSDP, and with mDNS if the `mdns`
//! feature is on.

use std::collections::HashSet;
use std::net::{IpAddr, Ipv4Addr, SocketAddr, SocketAddrV4};
use std::time::Duration;

use denon_marantz_discovery::ssdp::{self, Location, Response, SearchTarget};
use denon_marantz_proto::{Brand, DeviceDescription, ReceiverType};
use denon_marantz_shared::time;
use socket2::{Domain, Protocol, Socket, Type};
use tokio::net::UdpSocket;
use tokio::sync::mpsc;
use tokio::task::JoinSet;

use crate::error::{ConfigRule, Error};
use crate::http::{HttpClient, HttpConfig};
use crate::identify::{Identified, TypeProof, identify, identify_on};
use crate::ids::ReceiverIds;

#[cfg(feature = "mdns")]
mod mdns;
#[cfg(feature = "mdns")]
pub use mdns::{discover_all, discover_all_until, discover_mdns};

/// Largest datagram that is read. SSDP answers are far smaller.
const DATAGRAM_BYTES: usize = 4096;

/// SSDP answers that can wait to be read.
const ANSWER_QUEUE: usize = 32;

/// The most locations whose description is fetched in one search. A device on
/// the network can answer with any number of locations.
const MAX_LOCATIONS: usize = 64;

/// Which location addresses in the answers of a search are used.
///
/// The location is where the client fetches the device description. A device
/// on the network can put any address in it, so the client must not follow it
/// blindly.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum LocationPolicy {
    /// The location is an IP address in a private range: a home or office
    /// network or link-local. This works with a router that relays SSDP
    /// between networks, because the answer then comes from the router and
    /// has the address of the receiver. A loopback address is used only if
    /// the answer came from a loopback address, so that a device on the
    /// network cannot make the client send requests to the loopback address
    /// of this computer.
    #[default]
    LocalNetwork,
    /// The location has the address that the answer came from. The strictest
    /// choice. A relay that sends the answer from its own address breaks it.
    SameHost,
}

impl LocationPolicy {
    fn allows(self, sender: IpAddr, location: &Location) -> bool {
        let Some(address) = location.ip() else {
            return false;
        };
        match self {
            Self::LocalNetwork => {
                is_local(address) && (!is_loopback(address) || is_loopback(sender))
            }
            Self::SameHost => address == sender,
        }
    }
}

/// An IPv4-mapped IPv6 address counts as its IPv4 address.
const fn is_loopback(address: IpAddr) -> bool {
    address.to_canonical().is_loopback()
}

/// An IPv4-mapped IPv6 address counts as its IPv4 address.
const fn is_local(address: IpAddr) -> bool {
    match address.to_canonical() {
        IpAddr::V4(v4) => v4.is_private() || v4.is_loopback() || v4.is_link_local(),
        IpAddr::V6(v6) => v6.is_loopback() || v6.is_unique_local() || v6.is_unicast_link_local(),
    }
}

/// Settings of [`discover`].
///
/// Start from `DiscoveryConfig::default()` and set the fields you need:
///
/// ```
/// use std::time::Duration;
/// use denon_marantz::DiscoveryConfig;
///
/// let mut config = DiscoveryConfig::default();
/// config.wait = Duration::from_secs(2);
/// assert!(config.check().is_ok());
/// ```
#[derive(Debug, Clone)]
#[non_exhaustive]
pub struct DiscoveryConfig {
    /// Time to wait for answers after the searches are sent. Devices answer
    /// within [`ssdp::MAX_WAIT_SECONDS`].
    pub wait: Duration,
    /// Local addresses to search from. `None` uses each IPv4 address of the
    /// computer, except loopback and link-local ones.
    pub interfaces: Option<Vec<Ipv4Addr>>,
    /// Where the searches go. This is the multicast address of SSDP. It can
    /// also be the address of one receiver with port 1900.
    pub target: SocketAddrV4,
    /// Which locations in the answers are used.
    pub locations: LocationPolicy,
    /// Settings for the requests that fetch the descriptions. The default is
    /// [`HttpConfig::description`]: start from it to change single fields.
    pub http: HttpConfig,
    /// How `Deviceinfo.xml` is asked for, to see that a device is an AV
    /// receiver.
    pub probes: Probes,
}

impl DiscoveryConfig {
    /// Checks the settings. The discovery functions do this too.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidConfig`] if a setting is not valid. The
    /// [`ConfigRule`](crate::ConfigRule) in it names the broken rule.
    pub fn check(&self) -> Result<(), Error> {
        self.http.check()?;
        if matches!(&self.probes, Probes::List(list) if list.is_empty()) {
            return Err(Error::InvalidConfig(ConfigRule::NoProbes));
        }
        Ok(())
    }
}

/// How discovery asks a device for `Deviceinfo.xml`, to see that it is an AV
/// receiver, see [`DiscoveryConfig::probes`].
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
#[non_exhaustive]
pub enum Probes {
    /// With the same list of types and ports as [`identify`].
    #[default]
    Standard,
    /// `Deviceinfo.xml` is not asked. Each device whose description can be
    /// read is kept, with [`TypeProof::Failed`] and no MAC address.
    Skip,
    /// With these types and ports. The list must not be empty.
    List(Vec<(ReceiverType, u16)>),
}

impl Probes {
    /// Asks the device at `host` for its device information. `None` if it
    /// is not asked or the device does not answer it.
    async fn identify(&self, host: &str, http: HttpConfig) -> Option<Identified> {
        match self {
            Self::Standard => identify(host, http).await.ok(),
            Self::Skip => None,
            Self::List(probes) => identify_on(host, probes, http).await.ok(),
        }
    }
}

impl Default for DiscoveryConfig {
    fn default() -> Self {
        Self {
            wait: Duration::from_millis(u64::from(ssdp::MAX_WAIT_SECONDS) * 1000 + 500),
            interfaces: None,
            target: ssdp::MULTICAST,
            locations: LocationPolicy::default(),
            http: HttpConfig::description(),
            probes: Probes::default(),
        }
    }
}

/// A receiver that answered a search.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct DiscoveredReceiver {
    /// Address of the receiver, for [`Avr::builder`](crate::Avr::builder).
    /// An IPv6 address is without brackets. A link-local IPv6 address comes
    /// without its zone, so it does not work.
    pub host: String,
    /// Brand, from the manufacturer. Without a device description (mDNS
    /// only), from the device information or the model text of the mDNS
    /// announcement, else Denon.
    pub brand: Brand,
    /// Manufacturer from the device description. Without one, the name of
    /// the brand.
    pub manufacturer: String,
    /// Model from the device description. Without one, from the device
    /// information or the mDNS announcement.
    pub model_name: Option<String>,
    /// Name that the user gave the receiver. `None` without a device
    /// description.
    pub friendly_name: Option<String>,
    /// Serial number from the device description, or from the mDNS
    /// announcement (`did`) if it has none. Trimmed; `None` if the receiver
    /// gives none or only white space.
    pub serial_number: Option<String>,
    /// MAC address of the wired network from the device information, in the
    /// form the receiver gives it: usually 12 hexadecimal digits without
    /// separators. Trimmed; `None` if the receiver gives none or only white
    /// space. Compare it with [`ReceiverIds::same`].
    pub mac_address: Option<String>,
    /// Whether the answers proved the receiver type. [`TypeProof::Failed`]
    /// also if no port answered.
    pub type_proof: TypeProof,
}

/// Checks that code outside the crate cannot build a [`DiscoveredReceiver`]
/// with a struct literal.
///
/// ```compile_fail,E0639
/// use denon_marantz::DiscoveredReceiver;
///
/// fn copy(receiver: DiscoveredReceiver) -> DiscoveredReceiver {
///     DiscoveredReceiver { ..receiver }
/// }
/// ```
///
/// The same function without the struct literal compiles.
///
/// ```
/// use denon_marantz::DiscoveredReceiver;
///
/// fn copy(receiver: DiscoveredReceiver) -> DiscoveredReceiver {
///     receiver
/// }
/// ```
#[cfg(doctest)]
struct DiscoveredReceiverLiteral;

impl DiscoveredReceiver {
    /// Makes a value by hand, for example for tests. Set the other fields
    /// after the call.
    ///
    /// They start like this: [`TypeProof::Failed`] and `None` for the rest.
    #[must_use]
    pub fn new(host: impl Into<String>, brand: Brand, manufacturer: impl Into<String>) -> Self {
        Self {
            host: host.into(),
            brand,
            manufacturer: manufacturer.into(),
            model_name: None,
            friendly_name: None,
            serial_number: None,
            mac_address: None,
            type_proof: TypeProof::Failed,
        }
    }

    /// The MAC address and the serial number, to compare receivers with
    /// [`ReceiverIds::same`].
    #[must_use]
    pub fn ids(&self) -> ReceiverIds<'_> {
        ReceiverIds {
            mac_address: self.mac_address.as_deref(),
            serial_number: self.serial_number.as_deref(),
        }
    }

    /// The name to show for the receiver: [`DiscoveredReceiver::friendly_name`],
    /// else [`DiscoveredReceiver::model_name`], else
    /// [`DiscoveredReceiver::host`]. A blank name is skipped. White space at
    /// the start and the end is removed. The same rule as
    /// [`Info::display_name`](crate::Info::display_name).
    #[must_use]
    pub fn display_name(&self) -> &str {
        crate::avr::display_name(
            self.friendly_name.as_deref(),
            self.model_name.as_deref(),
            &self.host,
        )
    }
}

/// Looks for receivers with SSDP.
///
/// It sends the searches from each local address and waits for the answers
/// for [`DiscoveryConfig::wait`]. It fetches the device description of each
/// device as soon as it answers, and keeps the Denon and Marantz AV
/// receivers. Other devices from the same makers, for example speakers, are
/// left out when they say that they are not an AV receiver. A receiver is in
/// the result once, also if it answered several times. The result is sorted
/// by address. At most 64 locations are fetched in one search, counted over
/// all devices that answer; a new location after that is skipped.
///
/// A local address that cannot send is skipped. A device whose description
/// cannot be read is skipped. If there is no local address to search from,
/// nothing is sent and the result is empty at once, not an error: an empty
/// [`DiscoveryConfig::interfaces`], or a computer with no IPv4 address
/// other than loopback and link-local ones.
///
/// On macOS a program needs the Local Network permission to send multicast.
/// Without it every send fails with "No route to host" and this returns
/// [`Error::Network`]. Give the permission to the terminal or the app that
/// starts the program. To search without multicast, set
/// [`DiscoveryConfig::target`] to the address of the receiver and port 1900.
/// A receiver answers a search that is sent to it.
///
/// # Errors
///
/// Returns [`Error::InvalidConfig`] if [`DiscoveryConfig::check`] fails;
/// nothing is sent then. Returns [`Error::Network`] if the local addresses
/// cannot be read, or if there are local addresses and no search could be
/// sent from any of them.
pub async fn discover(config: &DiscoveryConfig) -> Result<Vec<DiscoveredReceiver>, Error> {
    discover_until(config, |_| false).await
}

/// As [`discover`], but ends as soon as `until` gives true for a receiver.
///
/// The result then has the receivers that were found until then, the one that
/// matched included. If no receiver matches, the result is the same as that
/// of [`discover`]: the search waits for answers for
/// [`DiscoveryConfig::wait`], and then for the descriptions that are still
/// being read.
///
/// For example, to find a receiver by its MAC address:
///
/// ```no_run
/// # async fn example() -> Result<(), denon_marantz::Error> {
/// use denon_marantz::{DiscoveryConfig, ReceiverIds, discover_until};
///
/// let stored = ReceiverIds {
///     mac_address: Some("01:23:45:67:89:AB"),
///     serial_number: None,
/// };
/// let found = discover_until(&DiscoveryConfig::default(), |r| {
///     stored.same(r.ids()) == Some(true)
/// })
/// .await?;
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// As [`discover`].
pub async fn discover_until(
    config: &DiscoveryConfig,
    until: impl Fn(&DiscoveredReceiver) -> bool + Sync,
) -> Result<Vec<DiscoveredReceiver>, Error> {
    config.check()?;
    let mut receivers = Vec::new();
    search_ssdp(config, &until, &mut receivers).await?;
    sort_by_address(&mut receivers);
    Ok(receivers)
}

/// Runs the SSDP search and adds each receiver to `receivers` as soon as its
/// description is read. Returns true if `until` matched a receiver. The list
/// is not sorted.
async fn search_ssdp(
    config: &DiscoveryConfig,
    until: &(dyn Fn(&DiscoveredReceiver) -> bool + Sync),
    receivers: &mut Vec<DiscoveredReceiver>,
) -> Result<bool, Error> {
    let interfaces = match &config.interfaces {
        Some(interfaces) => interfaces.clone(),
        None => local_addresses()?,
    };
    let (answers, mut answered) = mpsc::channel(ANSWER_QUEUE);
    let mut searches = JoinSet::new();
    for local in interfaces {
        let (target, wait, answers) = (config.target, config.wait, answers.clone());
        searches.spawn(async move { (local, search(local, target, wait, answers).await) });
    }
    // The channel closes when every search has ended.
    drop(answers);
    let mut seen = HashSet::new();
    let mut fetches = JoinSet::new();
    let mut last_error = None;
    let mut sent = false;
    loop {
        tokio::select! {
            Some((sender, text)) = answered.recv() => {
                let Some(location) = Location::parse(&text) else {
                    tracing::debug!(location = %text, "SSDP answer with a location that is not used");
                    continue;
                };
                if !config.locations.allows(sender, &location) {
                    tracing::debug!(%sender, location = %text, "SSDP answer with a location that is not allowed");
                    continue;
                }
                let key = (location.host.clone(), location.port, location.path.clone());
                if seen.contains(&key) {
                    continue;
                }
                if seen.len() >= MAX_LOCATIONS {
                    tracing::debug!(location = %text, "SSDP answer skipped: too many locations");
                    continue;
                }
                seen.insert(key);
                let (http, probes) = (config.http, config.probes.clone());
                fetches.spawn(async move { describe(&location, http, &probes).await });
            }
            Some(result) = searches.join_next() => {
                let Ok((local, result)) = result else {
                    continue;
                };
                match result {
                    Ok(()) => sent = true,
                    Err(error) => {
                        tracing::debug!(%local, %error, "SSDP search failed on this address");
                        last_error = Some(error);
                    }
                }
            }
            Some(result) = fetches.join_next() => {
                if let Ok(Described::Receiver(receiver)) = result
                    && !receivers.iter().any(|r| r.host == receiver.host)
                {
                    let matched = until(&receiver);
                    receivers.push(receiver);
                    if matched {
                        return Ok(true);
                    }
                }
            }
            else => break,
        }
    }
    if !sent && let Some(error) = last_error {
        return Err(Error::Network {
            request: "SSDP search".to_owned(),
            source: Box::new(error),
            sent: false,
        });
    }
    Ok(false)
}

/// Sorts by the address as a number, so `192.0.2.3` comes before
/// `192.0.2.20`. A host that is not an address comes last.
pub(crate) fn sort_by_address(receivers: &mut [DiscoveredReceiver]) {
    receivers.sort_by_cached_key(|r| {
        let address = r.host.parse::<IpAddr>().ok();
        (address.is_none(), address, r.host.clone())
    });
}

/// The IPv4 addresses that a search is sent from.
fn local_addresses() -> Result<Vec<Ipv4Addr>, Error> {
    let interfaces = if_addrs::get_if_addrs().map_err(|source| Error::Network {
        request: "reading the local addresses".to_owned(),
        source: Box::new(source),
        sent: false,
    })?;
    let mut addresses: Vec<Ipv4Addr> = interfaces
        .iter()
        .filter_map(|interface| match interface.ip() {
            IpAddr::V4(v4) if !v4.is_loopback() && !v4.is_link_local() => Some(v4),
            _ => None,
        })
        .collect();
    addresses.sort();
    addresses.dedup();
    Ok(addresses)
}

/// Sends the searches from `local` and passes each answer on: who sent it and
/// the location. Ends at the end of the wait, or when nobody reads the
/// answers.
async fn search(
    local: Ipv4Addr,
    target: SocketAddrV4,
    wait: Duration,
    answers: mpsc::Sender<(IpAddr, String)>,
) -> std::io::Result<()> {
    let socket = Socket::new(Domain::IPV4, Type::DGRAM, Some(Protocol::UDP))?;
    // The outgoing interface for multicast. Binding to the address is not
    // enough on every system.
    socket.set_multicast_if_v4(&local)?;
    socket.bind(&SocketAddr::V4(SocketAddrV4::new(local, 0)).into())?;
    socket.set_nonblocking(true)?;
    let socket = UdpSocket::from_std(socket.into())?;
    for search_target in SearchTarget::ALL {
        socket.send_to(search_target.request(), target).await?;
    }

    let deadline = time::from_now(wait);
    let mut buffer = [0_u8; DATAGRAM_BYTES];
    // Windows reports an ICMP "port unreachable" for an earlier send as a
    // reset. A few of them are skipped.
    let mut resets = 0_u8;
    while let Ok(received) = tokio::time::timeout_at(deadline, socket.recv_from(&mut buffer)).await
    {
        let (length, sender) = match received {
            Ok(received) => received,
            Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset && resets < 8 => {
                resets += 1;
                continue;
            }
            // The answers that came before the error are already passed on.
            Err(error) => {
                tracing::debug!(%local, %error, "SSDP receive failed on this address");
                break;
            }
        };
        if let Some(response) = Response::parse(&buffer[..length])
            && answers
                .send((sender.ip(), response.location.to_owned()))
                .await
                .is_err()
        {
            break;
        }
    }
    Ok(())
}

/// Result of [`describe`].
enum Described {
    /// A Denon or Marantz AV receiver.
    Receiver(DiscoveredReceiver),
    /// The device information says that the device is not an AV receiver.
    NotReceiver,
    /// The description cannot be read or is not from a Denon or Marantz
    /// receiver.
    Unusable,
}

/// Fetches the description at the location and identifies the receiver.
async fn describe(location: &Location, http: HttpConfig, probes: &Probes) -> Described {
    let Ok(client) = HttpClient::new(&location.host, location.port, http) else {
        return Described::Unusable;
    };
    let description = match client
        .get_parsed(&location.path, |body| {
            DeviceDescription::parse(body).map(DeviceDescription::into_owned)
        })
        .await
    {
        Ok(description) => description,
        Err(error) => {
            tracing::debug!(%error, "description not used");
            return Described::Unusable;
        }
    };
    // A device that does not answer the device information is kept: older
    // receivers have no such page.
    let (device_info, type_proof) = match probes.identify(&location.host, http).await {
        Some(identified) => (Some(identified.device_info), identified.type_proof),
        None => (None, TypeProof::Failed),
    };
    if device_info
        .as_ref()
        .is_some_and(|device_info| !device_info.is_av_receiver())
    {
        tracing::debug!(host = %location.host, "device is not an AV receiver");
        return Described::NotReceiver;
    }
    Described::Receiver(DiscoveredReceiver {
        host: location.host.clone(),
        brand: description.brand(),
        manufacturer: description.manufacturer.to_string(),
        model_name: description.model_name.map(|v| v.to_string()),
        friendly_name: description.friendly_name.map(|v| v.to_string()),
        serial_number: description.serial_number.map(|v| v.to_string()),
        mac_address: device_info.and_then(|d| d.mac_address.map(std::borrow::Cow::into_owned)),
        type_proof,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn location(text: &str) -> Location {
        Location::parse(text).unwrap()
    }

    #[test]
    fn the_policy_decides_which_locations_are_used() {
        let sender: IpAddr = "192.168.1.1".parse().unwrap();
        let from_receiver = location("http://192.168.1.10:8080/description.xml");
        let from_sender = location("http://192.168.1.1:80/d.xml");
        let public = location("http://93.184.216.34/d.xml");
        let name = location("http://receiver.local/d.xml");
        let ipv6 = location("http://[fd00::1]/d.xml");
        let link_local = location("http://169.254.1.5/d.xml");
        let mapped = location("http://[::ffff:192.168.1.1]/d.xml");

        // A relay answers from the router. The local network is accepted.
        let local = LocationPolicy::LocalNetwork;
        assert!(local.allows(sender, &from_receiver));
        assert!(local.allows(sender, &from_sender));
        assert!(local.allows(sender, &ipv6));
        assert!(local.allows(sender, &link_local));
        assert!(local.allows(sender, &mapped));
        assert!(!local.allows(sender, &public));
        // A name needs a lookup, and the answer could point anywhere.
        assert!(!local.allows(sender, &name));

        // Only an answer from this computer can name this computer.
        let loopback: IpAddr = "127.0.0.1".parse().unwrap();
        for own in [
            "http://127.0.0.1:8080/d.xml",
            "http://[::1]/d.xml",
            "http://[::ffff:127.0.0.1]/d.xml",
        ] {
            let own = location(own);
            assert!(!local.allows(sender, &own), "{own:?}");
            assert!(local.allows(loopback, &own), "{own:?}");
            assert!(local.allows("::1".parse().unwrap(), &own), "{own:?}");
        }
        assert!(local.allows(loopback, &from_receiver));

        let strict = LocationPolicy::SameHost;
        assert!(strict.allows(sender, &from_sender));
        assert!(strict.allows(sender, &mapped));
        assert!(!strict.allows(sender, &from_receiver));
        assert!(!strict.allows(sender, &name));
    }

    fn receiver(host: &str) -> DiscoveredReceiver {
        DiscoveredReceiver {
            type_proof: TypeProof::Read,
            ..DiscoveredReceiver::new(host, Brand::Denon, "Denon")
        }
    }

    #[test]
    fn an_empty_probe_list_is_refused() {
        let mut config = DiscoveryConfig::default();
        assert!(config.check().is_ok());
        config.probes = Probes::Skip;
        assert!(config.check().is_ok());
        config.probes = Probes::List(vec![(ReceiverType::AvrX, 80)]);
        assert!(config.check().is_ok());
        config.probes = Probes::List(Vec::new());
        assert!(matches!(
            config.check(),
            Err(Error::InvalidConfig(ConfigRule::NoProbes))
        ));
    }

    #[test]
    fn new_sets_the_given_values_and_no_proof() {
        let r = DiscoveredReceiver::new("host", Brand::Marantz, "Marantz");
        assert_eq!(r.host, "host");
        assert_eq!(r.brand, Brand::Marantz);
        assert_eq!(r.manufacturer, "Marantz");
        assert_eq!(r.type_proof, TypeProof::Failed);
        assert_eq!(r.model_name, None);
        assert_eq!(r.friendly_name, None);
        assert_eq!(r.serial_number, None);
        assert_eq!(r.mac_address, None);
    }

    #[test]
    fn ids_have_the_mac_address_and_the_serial_number() {
        let mut r = receiver("host");
        r.mac_address = Some("0123456789AB".to_owned());
        r.serial_number = Some("S1".to_owned());
        let ids = r.ids();
        assert_eq!(ids.mac_address, Some("0123456789AB"));
        assert_eq!(ids.serial_number, Some("S1"));
    }

    #[test]
    fn display_name_is_the_first_name_that_is_not_blank() {
        let mut r = receiver("10.0.0.5");
        assert_eq!(r.display_name(), "10.0.0.5");
        r.model_name = Some(" AVR-X1000 ".to_owned());
        assert_eq!(r.display_name(), "AVR-X1000");
        r.friendly_name = Some("  ".to_owned());
        assert_eq!(r.display_name(), "AVR-X1000");
        r.friendly_name = Some(" Living room ".to_owned());
        assert_eq!(r.display_name(), "Living room");
    }

    #[test]
    fn receivers_are_sorted_by_the_address_as_a_number() {
        let mut receivers = [
            "192.168.1.20",
            "name.local",
            "192.168.1.3",
            "fd00::1",
            "10.0.0.9",
        ]
        .map(receiver)
        .to_vec();
        sort_by_address(&mut receivers);
        let hosts: Vec<_> = receivers.iter().map(|r| r.host.as_str()).collect();
        assert_eq!(
            hosts,
            [
                "10.0.0.9",
                "192.168.1.3",
                "192.168.1.20",
                "fd00::1",
                "name.local"
            ]
        );
    }

    #[test]
    fn local_addresses_have_private_ranges_only() {
        for local in [
            "10.1.2.3",
            "172.16.0.1",
            "192.168.1.1",
            "127.0.0.1",
            "169.254.0.1",
            "::1",
            "fe80::1",
            "fc00::1",
            "::ffff:192.168.1.5",
        ] {
            assert!(is_local(local.parse().unwrap()), "{local}");
        }
        for public in [
            "8.8.8.8",
            "172.32.0.1",
            "192.169.0.1",
            "2001:db8::1",
            "0.0.0.0",
            "::ffff:8.8.8.8",
        ] {
            assert!(!is_local(public.parse().unwrap()), "{public}");
        }
    }
}
