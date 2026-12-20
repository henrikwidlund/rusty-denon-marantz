# receiver-identification Specification

## Purpose

Finds out which kind of receiver answers at a host and what it tells about itself, so that the
library knows how to read and control it, and gives the ids that a program stores to find the
receiver again.

Scenarios assume the default config, telnet not open and a build with the features that the
requirement names, unless a GIVEN says otherwise.

## Requirements

### Requirement: A host can be a name, an IPv4 address or an IPv6 address
With the `http` feature, `Avr::builder` SHALL accept a host name or an IP address. An IPv6 address
SHALL work with and without brackets; the brackets are removed, and `Info::host` has the address
without them. A link-local IPv6 address with a zone, for example `fe80::1%en0`, is not supported.

#### Scenario: An IPv6 address in brackets
- **WHEN** a program calls `Avr::builder("[2001:db8::20]")` and connects
- **THEN** the requests go to `http://[2001:db8::20]:<port>/...` and `Info::host` is `2001:db8::20`

### Requirement: The receiver type is found by asking all candidate ports at once
With the `http` feature, `AvrBuilder::connect` and `identify` SHALL ask `/goform/Deviceinfo.xml` on
all candidate ports at once, each port once. The default candidates are `AvrX2016` on port 8080
and `AvrX` and `Avr` on port 80. The first answer that shows an `AvrX` or `AvrX2016` receiver, by
its `CommApiVers` or model name, SHALL win with its port and the type that the list gives for that
port. Else the type SHALL be `Avr` on the port listed for `Avr`, or on port 80 when the list has no
`Avr`.

#### Scenario: A receiver from 2016 or later
- **WHEN** port 8080 answers a `Deviceinfo.xml` with `CommApiVers` 0301
- **THEN** the type is `AvrX2016` and the HTTP port is 8080

#### Scenario: An older receiver
- **WHEN** port 8080 does not answer and port 80 sends the HTML page "Form Deviceinfo.xml is not
  defined"
- **THEN** the type is `Avr` on port 80, with `TypeProof::OldModelPage`

### Requirement: The answer says what proves the receiver type
With the `http` feature, the identification SHALL give a `TypeProof`: `Read` if a port sent a usable
`Deviceinfo.xml`, `OldModelPage` if a port sent the error page of old receivers, and `Failed` if
nothing proves the type. With `Failed` the type is `Avr`, and the library SHALL log the warning
`nothing proves the receiver type, using avr`.

#### Scenario: Status 404 on each port
- **WHEN** each candidate port answers the request for `Deviceinfo.xml` with status 404
- **THEN** the type is `Avr` with `TypeProof::Failed`, and the log has the warning

### Requirement: The identification fails only when no port answers
With the `http` feature, `identify` and the identification step of `AvrBuilder::connect` SHALL
return an error only when no port answered; the error is the one of the port that failed last. A
host that is not valid SHALL be refused before any request with `Error::InvalidRequest`; a config as
the errors-and-config-checks capability says.

#### Scenario: Nothing answers
- **WHEN** no candidate port can be reached
- **THEN** `connect` returns `Err(..)` with the error of the last port, and `Error::is_unreachable`
  is true

### Requirement: The candidate list can be set
With the `http` feature, `identify_on` and `AvrBuilder::probes` SHALL ask only the given types and
ports. When several types share a port, the first of them in the list SHALL be used. An empty list
SHALL give `Error::InvalidConfig` with `ConfigRule::NoProbes` before any request, unless
`AvrBuilder::known` is used.

#### Scenario: One stored entry
- **WHEN** a program passes the stored type `AvrX2016` and port 8080 as the only probe
- **THEN** one request for `Deviceinfo.xml` is sent

### Requirement: The device description is optional and read with one more try
With the `http` feature, after the type is found, `connect` SHALL read the device description from
the description port (8080 for `Avr` and `AvrX`, 60006 for `AvrX2016`, or
`AvrBuilder::description_port`), with the HTTP settings of the builder and a request time of at most
2 s (not `HttpConfig::description()`). It SHALL try once more when the first try failed without a
timeout. A missing or unusable description SHALL NOT be an error: the library logs a warning, and
the model is not known.

#### Scenario: The description port does not answer in time
- **WHEN** the first request for the description times out
- **THEN** it is not asked again, `connect` succeeds, and `Info::model_name` is `None`

### Requirement: The update method is found at connect
With the `http` feature, for the types `AvrX` and `AvrX2016`, `connect` SHALL send one
`AppCommand.xml` request for the friendly name. An answer SHALL select `UpdateMethod::AppCommand`,
and a failure other than an unreachable receiver `UpdateMethod::StatusPages`. The type `Avr` SHALL
always use the status pages. With the status pages, for any type, the friendly name SHALL come from
the main zone page. If the receiver cannot be reached for one of these requests, `connect` SHALL
fail.

#### Scenario: Firmware without AppCommand
- **WHEN** an `AvrX` receiver answers `AppCommand.xml` with status 404
- **THEN** `Info::update_method` is `StatusPages`

### Requirement: Brand and name have a fixed order of sources
With the `http` feature, `Info::brand` SHALL come from the manufacturer in the device description,
else from `BrandCode` in `Deviceinfo.xml` (`0` Denon, `1` Marantz), else from `AvrBuilder::brand`,
else Denon. `Info::friendly_name` SHALL be the name the receiver gives over HTTP, else the one in
the description, else the brand name followed by `AVR`.

#### Scenario: No description and no brand code
- **WHEN** a receiver gives no description, no `BrandCode` and no friendly name, and the program set
  no brand
- **THEN** `Info::brand` is Denon and `Info::friendly_name` is `Denon AVR`

### Requirement: Info has what Deviceinfo.xml and the description list
With the `http` feature, `Info` SHALL hold the type, HTTP port, type proof, update method, brand,
manufacturer, model, serial number, friendly name, `CommApiVers`, MAC address, Dirac Live support,
tuner, listed quick select count, listed queries, zones and zone count, listed features and value
ranges, and the firmware of the description. What these values mean for the offered values and
commands is in the receiver-capabilities capability.

#### Scenario: A receiver with two zones
- **WHEN** `Deviceinfo.xml` has `DeviceZones` 2
- **THEN** `Info::zone_count` is `Some(2)` and `Info::zones` has the main zone and zone 2

### Requirement: Blank ids are none
With the `http` feature, a serial number or MAC address from the receiver SHALL be trimmed, and
SHALL be `None` when it is missing or blank, in `Info`, in `DiscoveredReceiver` and in the device
information and description values.

#### Scenario: A MAC address with spaces
- **WHEN** `Deviceinfo.xml` has `<MacAddress> 0123456789AB </MacAddress>`
- **THEN** `Info::mac_address` is `Some("0123456789AB")`

### Requirement: The name to show skips blank names
`Info::display_name` (feature `http`) and `DiscoveredReceiver::display_name` (feature `discovery`)
SHALL give the first non-blank of the friendly name and the model name, trimmed, else the host.

#### Scenario: The name to show
- **WHEN** a found receiver has a blank friendly name and the model `Model X`
- **THEN** `display_name()` gives `Model X`

### Requirement: Stored values connect with no request
With the `http` feature, with `AvrBuilder::known`, `connect` SHALL send no request and SHALL use the
given `Info`, with the host of the builder in `Info::host`. The probes, the description port and the
brand of the builder SHALL NOT be used then. `AvrBuilder::absent` changes `Info::absent` as the
receiver-capabilities capability says, and so does `AvrBuilder::quick_selects` with
`Info::reported_quick_selects`. Commands work at once, over HTTP until telnet is open.

#### Scenario: Connect after a wake
- **GIVEN** a program stored `Info::clone(&avr.info())` before, for example with the `serde` feature
- **WHEN** it connects with `AvrBuilder::known(stored)`
- **THEN** `connect` returns without any request to the receiver

### Requirement: Verify compares the stored values with the receiver
With the `http` feature, `Avr::verify` SHALL ask `Deviceinfo.xml` only at the type and port of
`Avr::info`, and find the update method and the friendly name as connect does. It SHALL give `None`
when the values are the same and `Some` with the new `Info` when they differ. It SHALL keep the
brand, manufacturer, model, serial number and firmware (the description is not read), and keep
`Info::absent`, `web_interface_port`, `reported_quick_selects` and a name the receiver does not
give.

#### Scenario: A renamed receiver
- **WHEN** the user renamed the receiver since the values were stored, and the program calls
  `Avr::verify`
- **THEN** it gives `Ok(Some(info))` with the new friendly name

### Requirement: A short failure is not a change
With the `http` feature, `Avr::verify` SHALL return `Error::NothingRead` when `Avr::info` has a
proven type and the receiver answers, but not with a usable `Deviceinfo.xml` or the error page of
old receivers, and when `Avr::info` has `UpdateMethod::AppCommand` and `AppCommand.xml` fails with
an answer other than status 404. It SHALL return the timeout or network error when the receiver
cannot be reached. A receiver that moved to another port SHALL give an error.

#### Scenario: AppCommand fails once
- **WHEN** `AppCommand.xml` answers status 500 during `Avr::verify` of a stored `AppCommand`
  receiver
- **THEN** the result is `Err(Error::NothingRead)`, not a changed `Info`

### Requirement: The start reports the check of stored values early
With the `http` feature, with `AvrBuilder::known`, `Avr::start` SHALL check the stored values as
`Avr::verify` does after it read the zones and before it reads the pages. `Started::info_check`
SHALL give `InfoCheck::Same`, `Changed` with the new `Info`, or `Failed` with the error, and
`InfoCheck::NotNeeded` at once without stored values. It SHALL NOT report a web interface port that
the start found or a higher `reported_quick_selects`.

#### Scenario: The start is stopped first
- **GIVEN** the `Avr` was connected with `AvrBuilder::known`
- **WHEN** `Started::stop` ends the start before the check ended
- **THEN** `info_check` gives `InfoCheck::Failed(Error::Stopped)`

### Requirement: A value made by hand starts from known defaults
With the `http` feature, `Info::new(host, receiver_type, port)` SHALL give `TypeProof::Failed`,
`UpdateMethod::StatusPages` for the type `Avr` and `UpdateMethod::AppCommand` for the other types,
Denon, an empty name, the main zone only, an unknown tuner, default ranges, no absent values, 0
reported quick selects, and `None` or `false` for the rest.

#### Scenario: A value for an older receiver
- **WHEN** a program calls `Info::new(host, ReceiverType::Avr, 80)`
- **THEN** `update_method` is `UpdateMethod::StatusPages`, `type_proof` is `TypeProof::Failed`,
  and `zones` has the main zone only

### Requirement: The zone count sets the zones
With the `http` feature, `Info::set_zone_count` SHALL set the zone count and the zones together:
the main zone and the next zones up to the count. `None` and `0` SHALL give the main zone only, and
a count above three all three zones. The count SHALL be kept as given.

#### Scenario: A count above three
- **WHEN** a program calls `info.set_zone_count(Some(4))`
- **THEN** `info.zones` has the main zone, zone 2 and zone 3, and `info.zone_count` is `Some(4)`

### Requirement: Two id sets tell if they are of the same receiver
`ReceiverIds::same` SHALL compare the MAC addresses when both are valid, else the non-blank serial
numbers, and SHALL give `None` when neither can be compared.

#### Scenario: Two forms of one MAC address
- **WHEN** a stored id has `01:23:45:67:89:ab` and a found receiver has `0123456789AB`
- **THEN** `same` gives `Some(true)`

### Requirement: A MAC address is read in any common form
`MacAddress::parse` SHALL read 12 hexadecimal digits in any case and ignore `:` and `-`; a MAC
address SHALL show as 12 uppercase digits without separators.

#### Scenario: A MAC address with dashes
- **WHEN** a program parses `01-23-45-67-89-ab`
- **THEN** the MAC address shows as `0123456789AB`

### Requirement: A stable id is given only when it cannot change
With the `http` feature, `Info::stable_id` SHALL give the MAC address if it is valid, else, for the
type `Avr`, the serial number. It SHALL give `MissingId::TypeNotProven` when the type is not proven,
`MissingId::MacAddress` for another type without a valid MAC address, and `MissingId::SerialNumber`
for an `Avr` without both.

#### Scenario: An `AvrX` receiver without a MAC address
- **WHEN** a proven `AvrX2016` receiver gives no valid MAC address but a serial number
- **THEN** `stable_id` gives `Err(MissingId::MacAddress)`, so the stored id never changes from a
  serial number to a MAC address

### Requirement: A stable id compares only its own kind
`StableId::same` SHALL compare a MAC address only with the MAC address of the ids, and a serial
number only with the serial number. It SHALL give `None` when the ids have no valid value of that
kind, and for a serial number id that is blank.

#### Scenario: A serial number id and ids with only a MAC address
- **WHEN** a stored serial number id is compared with ids that have only a MAC address
- **THEN** `same` gives `None`
