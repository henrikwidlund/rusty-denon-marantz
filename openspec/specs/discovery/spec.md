# discovery Specification

## Purpose

Finds Denon and Marantz AV receivers on the local network with SSDP and, with the `mdns`
feature, with mDNS, and gives for each one the values that a program needs to connect to it and
to find it again.

Scenarios assume the default config, telnet not open and a build with the features that the
requirement names, unless a GIVEN says otherwise.

## Requirements

### Requirement: An SSDP search goes out from each local IPv4 address
With the `discovery` feature, `discover` SHALL send three SSDP `M-SEARCH` requests (`ST` of
`ssdp:all`, `upnp:rootdevice` and `urn:schemas-upnp-org:device:MediaRenderer:1`, `MX: 2`) to
`DiscoveryConfig::target`, by default 239.255.255.250:1900. It SHALL send them from each IPv4
address of the computer except loopback and link-local ones, or from the addresses in
`DiscoveryConfig::interfaces`, and read answers of up to 4096 bytes for `DiscoveryConfig::wait`
(default 2.5 s).

#### Scenario: Two network addresses
- **GIVEN** the computer has the IPv4 addresses 192.0.2.10 and 198.51.100.10
- **WHEN** a program calls `discover` with the default config
- **THEN** the three search requests are sent from each of the two addresses

#### Scenario: The search goes to one receiver
- **WHEN** `DiscoveryConfig::target` is 192.0.2.20:1900
- **THEN** the search requests go to that address only

### Requirement: A search with nowhere to send from is empty
With the `discovery` feature, `discover` SHALL return an empty result at once, without an error and
without sending, when there is no local address to send from.

#### Scenario: No address to send from
- **WHEN** `DiscoveryConfig::interfaces` is an empty list
- **THEN** `discover` returns `Ok(vec![])` and sends nothing

### Requirement: A search that cannot send fails
With the `discovery` feature, `discover` SHALL skip a local address on which the socket cannot be
set up or one of the three requests cannot be sent. It SHALL return `Error::Network` when the local
addresses cannot be read, or when the search failed on every address. When
`DiscoveryConfig::check` fails, it returns `Error::InvalidConfig` and sends nothing, as the
errors-and-config-checks capability says.

#### Scenario: Multicast is not allowed
- **GIVEN** a macOS program without the Local Network permission
- **WHEN** it calls `discover`
- **THEN** every send fails and the result is `Err(Error::Network { .. })`

#### Scenario: An empty probe list
- **WHEN** `DiscoveryConfig::probes` is `Probes::List` with no entry
- **THEN** `discover` returns `Err(Error::InvalidConfig(ConfigRule::NoProbes))` and sends nothing

### Requirement: Only safe description locations are fetched
With the `discovery` feature, the search SHALL fetch a description only from an answer whose
`LOCATION` is an `http` URL with an IP address that `DiscoveryConfig::locations` allows. With
`LocationPolicy::LocalNetwork` (the default) the address SHALL be private, link-local or unique
local, and a loopback address only in an answer that came from a loopback address. With
`LocationPolicy::SameHost` it SHALL be the address the answer came from. A host name is never
fetched.

#### Scenario: A location with a public address
- **WHEN** a device answers with the location `http://203.0.113.5/description.xml`
- **THEN** nothing is fetched from that location

#### Scenario: A relay answers for the receiver
- **GIVEN** the default policy
- **WHEN** an answer comes from one private address of the local network, with a location at another
  private address
- **THEN** the description is fetched from the address of the location

### Requirement: Each description location is fetched once, and at most 64 per search
With the `discovery` feature, the search SHALL fetch the description of each distinct location once,
as soon as the first answer with it arrives, while it still reads more answers. It SHALL fetch at
most 64 locations in one search, counted over all devices, and skip new locations after that.

#### Scenario: A receiver answers three times
- **WHEN** a receiver answers each of the three search requests with the same location
- **THEN** its description is fetched once

### Requirement: Description reads use the HTTP settings of the search
With the `discovery` feature (and `mdns` for mDNS), the description reads and the `Deviceinfo.xml`
reads of SSDP and mDNS SHALL use the HTTP settings `DiscoveryConfig::http`.

#### Scenario: A short request time
- **WHEN** `DiscoveryConfig::http` has a `request_timeout` of 1 s and a description does not come
- **THEN** that read ends after about 1 s

### Requirement: Only Denon and Marantz AV receivers are kept
Except as the requirement "mDNS keeps a receiver without a description only with proof" says, with
the `discovery` feature, a device SHALL be kept only if its description is readable, as the
requirement "The receiver part of a description" says. Unless `Probes::Skip` is set, it SHALL also
read `Deviceinfo.xml` and leave out a device whose category is set and is not `AV RECEIVER`.

#### Scenario: A speaker of the same maker
- **WHEN** a Denon device answers whose `Deviceinfo.xml` has the category `SPEAKER`
- **THEN** it is not in the result

#### Scenario: An older receiver without device information
- **WHEN** a Denon receiver has a description but answers status 404 for `Deviceinfo.xml` on every
  port
- **THEN** it is in the result with `TypeProof::Failed` and no MAC address

### Requirement: The receiver part of a description
With the `discovery` feature, the receiver part of a description SHALL be the device itself if it is
a media renderer or server, else the first part in its device list that is one of these and has a
`serialNumber`. A description without such a part or without the manufacturer Denon, DENON
PROFESSIONAL or Marantz (case is ignored) SHALL count as unreadable.

#### Scenario: A part without a serial number
- **WHEN** a Denon description is not itself a media renderer, and its only media renderer part has
  no `serialNumber` element
- **THEN** the device is not in the result

### Requirement: The device information request can be turned off or changed
With the `discovery` feature, with `Probes::Skip` the search SHALL NOT ask `Deviceinfo.xml` and
SHALL keep each Denon or Marantz device whose description can be read, with `TypeProof::Failed` and
no MAC address. With `Probes::List` it SHALL ask on the given types and ports as `identify_on` does.

#### Scenario: Probes are skipped
- **WHEN** a program searches with `Probes::Skip`
- **THEN** no request for `Deviceinfo.xml` is sent, and each found receiver has `TypeProof::Failed`

### Requirement: Each receiver is in the result once, sorted by address
With the `discovery` feature, a receiver SHALL be in the result of `discover` once, also if it
answered several times. The result SHALL be sorted by the address as a number, so an address that
ends in `.3` comes before one that ends in `.20`, and a host that is not an IP address comes last.

#### Scenario: Sort order
- **WHEN** two receivers answer whose addresses differ only in the last number, 20 and 3
- **THEN** the result lists the receiver with 3 first

### Requirement: A found receiver has the values to connect to it and find it again
With the `discovery` feature, each `DiscoveredReceiver` SHALL have the host for `Avr::builder` (an
IPv6 address without brackets and without a zone), the brand, the manufacturer, the model, the
friendly name, the serial number, the MAC address from `Deviceinfo.xml`, and the `TypeProof`. A
serial number or MAC address is trimmed or `None`, as the receiver-identification capability says.
`ids()` gives both for `ReceiverIds::same`.

#### Scenario: A blank serial number
- **WHEN** the description of a receiver has a `serialNumber` of only spaces
- **THEN** `serial_number` of the found receiver is `None`

### Requirement: A search can stop at the first match
With the `discovery` feature, `discover_until` SHALL end as soon as its function gives true for a
found receiver. Its result SHALL then have the receivers found until then, the matching one
included, sorted by address. If no receiver matches, its result SHALL be the same as that of
`discover`.

#### Scenario: Find a stored receiver
- **WHEN** a program calls `discover_until` with a function that compares the MAC address with a
  stored one
- **THEN** the call returns as soon as the description and the device information of that receiver
  are read, without waiting for the end of `DiscoveryConfig::wait`

### Requirement: mDNS browses for the receiver service
With the `mdns` feature, `discover_mdns` SHALL browse for the service `_heos-audio._tcp.local.` on
every interface for `DiscoveryConfig::wait`, and use only `wait`, `http` and `probes` of the config.
It SHALL use the values of the first announcement for an address, leave out a service that is
removed before the wait ends, and use at most 64 services and 64 addresses in one call.

#### Scenario: A service is removed
- **WHEN** a receiver announces its service and removes it before the wait ends
- **THEN** it is not in the result

### Requirement: mDNS uses one reachable local address per receiver
With the `mdns` feature, for each announced service, the library SHALL use only local addresses
(private, link-local or unique local). Of these it SHALL choose the lowest IPv4 address, with a
link-local IPv4 address after the others, and else the lowest IPv6 address. It SHALL leave out
unspecified, multicast, broadcast, loopback and IPv6 link-local addresses. A service with no usable
address SHALL be left out.

#### Scenario: Two IPv4 addresses
- **WHEN** a service is announced with a link-local IPv4 address and a private IPv4 address
- **THEN** the receiver is read at the private address

### Requirement: mDNS reads the description of each announced receiver
With the `mdns` feature, for an announced address, the library SHALL read the description at port
8080 `/description.xml`, then at port 60006 `/upnp/desc/aios_device/aios_device.xml`. The serial
number SHALL come from the description, else from the `did` record.

#### Scenario: A receiver with a description on port 60006
- **WHEN** port 8080 has no description and port 60006 has one
- **THEN** the receiver has the values of the description from port 60006

### Requirement: mDNS keeps a receiver without a description only with proof
With the `mdns` feature, a device without a readable description SHALL be kept only if its type is
proven (a usable `Deviceinfo.xml` or the error page of old receivers) and `Deviceinfo.xml` names no
category other than `AV RECEIVER`. It then has the brand from `BrandCode`, else from the announced
model, else Denon; the brand name as manufacturer; the model of `Deviceinfo.xml`, else the announced
model; the `did` record as serial number; the MAC address of `Deviceinfo.xml`; and no friendly name.

#### Scenario: A HEOS speaker
- **WHEN** a HEOS speaker announces the same service and has no receiver description
- **THEN** it is not in the result

### Requirement: mDNS problems do not hide receivers
With the `mdns` feature, `discover_mdns` SHALL return an empty result, not an error, when its
sockets cannot open, for example without the Local Network permission on macOS. It SHALL return
`Error::Network` only when the mDNS service cannot be created or cannot browse.

#### Scenario: No permission
- **GIVEN** a macOS program without the Local Network permission
- **WHEN** it calls `discover_mdns`
- **THEN** the result is `Ok(vec![])`

### Requirement: mDNS gives one entry per serial number
With the `mdns` feature, two addresses of one receiver with the same non-blank serial number SHALL
give one entry in the result of `discover_mdns`.

#### Scenario: IPv4 and IPv6 of one receiver
- **WHEN** a receiver is announced at two addresses with the same serial number
- **THEN** the result has one entry for it

### Requirement: SSDP and mDNS results are joined
With the `mdns` feature, `discover_all` SHALL run the SSDP and the mDNS search at the same time and
join the results: a receiver that both find is in the result once, with the values of SSDP. Two
entries are the same receiver if the address or a non-blank serial number is the same. The result
SHALL be sorted by address.

#### Scenario: Both searches find a receiver
- **WHEN** SSDP and mDNS both find a receiver at the same address
- **THEN** the result has it once, with the friendly name from the SSDP description

### Requirement: A joined search can stop at the first match
With the `mdns` feature, `discover_all_until` SHALL end as soon as its function gives true for a
receiver that either search found, with the receivers found until then. If no receiver matches, its
result SHALL be the same as that of `discover_all`.

#### Scenario: mDNS finds the receiver first
- **WHEN** mDNS finds the receiver that the function looks for before SSDP does
- **THEN** `discover_all_until` returns without waiting for the end of `DiscoveryConfig::wait`

### Requirement: A failed SSDP search is not hidden by an empty mDNS result
With the `mdns` feature, `discover_all` SHALL return the error of the SSDP search when that search
failed and mDNS found nothing. When SSDP failed and mDNS found receivers, it SHALL return those. An
mDNS error SHALL only be logged.

#### Scenario: No multicast permission at all
- **WHEN** the SSDP search fails with `Error::Network` and mDNS finds nothing
- **THEN** `discover_all` returns `Err(Error::Network { .. })`
