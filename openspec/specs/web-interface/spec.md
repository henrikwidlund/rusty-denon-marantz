# web-interface Specification

## Purpose

Reads the pages of the receiver's web interface, which give values that telnet and `AppCommand`
do not give, finds the port of the web interface, remembers the pages that a receiver does not
have, and reports for each page what happened.

Scenarios assume the default config, telnet not open and a build with the features that the
requirement names, unless a GIVEN says otherwise.

## Requirements

### Requirement: Each group of pages has its own read
With the `http` feature, `update_speaker_details`, `update_source_details`,
`update_settings_availability`, `update_detailed_availability`, `update_video_details`,
`update_general_settings` and `update_system_settings` SHALL each read their pages of the web
interface (`/ajax/<menu>/get_config?type=N`) one after the other and put the values into the state.
The pages send no changes: a program calls the read again to see new values.

#### Scenario: Speaker details
- **GIVEN** no Dirac ART filter is active and no page is missing
- **WHEN** a program calls `update_speaker_details`
- **THEN** the distances, crossovers, channel levels, bass, two-channel playback and XLR output
  pages are asked, in this order

### Requirement: The port of the web interface is found by the first read
With the `http` feature, when the port is not known from `AvrBuilder::web_interface_port` or a
stored `Info::web_interface_port` that this build can use, the first read of the web interface SHALL
ask `/ajax/general/get_config?type=1` on all probe ports at the same time (11080, and 10443 with the
`https` feature), unless `MissingSources::web_interface` is set, as the requirement "A receiver
without the web interface is not asked" says.

#### Scenario: A receiver with the web interface on port 10443
- **GIVEN** the `https` feature is on
- **WHEN** port 11080 refuses the connection and port 10443 answers
- **THEN** the pages are read over HTTPS on port 10443, and `avr.info().web_interface_port` is
  `Some(10443)`

### Requirement: The first port that answers the probe is used
With the `http` feature, the first probe port that answers with HTTP, also with an error status,
SHALL be used and set in `Info::web_interface_port`.

#### Scenario: An error status
- **WHEN** port 11080 answers the probe with HTTP status 404
- **THEN** the pages are read on port 11080, and `avr.info().web_interface_port` is `Some(11080)`

### Requirement: A probe in which no port answers gives an error and is tried again
With the `http` feature, when no probe port answers, the read SHALL give an error, unless this probe
sets `MissingSources::web_interface` as the requirement "A receiver without the web interface is not
asked" says: the first error of a port that is unreachable for another reason than a refused
connection, for example a timeout, else a refused connection, else the error of the first port. The
next read SHALL probe again.

#### Scenario: One port refuses, one times out
- **GIVEN** the `https` feature is on and the default probe ports
- **WHEN** port 11080 refuses the connection and port 10443 times out
- **THEN** the read gives `Err(Error::Timeout { .. })`

### Requirement: Reads at the same time probe one after the other
With the `http` feature, reads of the web interface that run at the same time while the port is not
known SHALL probe one after the other, so that the ports get one probe at a time.

#### Scenario: Two reads at once
- **WHEN** a program calls two reads of the web interface at the same time and the first probe finds
  port 11080
- **THEN** the second read uses port 11080 and sends no probe

### Requirement: The probe ports can be set
With the `http` feature, `AvrBuilder::web_interface_probe_ports` SHALL set the ports of the probe.
Without the `https` feature, the ports that use HTTPS SHALL be left out, and a stored HTTPS port
SHALL NOT be used: the probe runs. A stored port is not probed again.

#### Scenario: One probe port
- **WHEN** a program calls `web_interface_probe_ports(&[11080])` and reads a page of the web
  interface
- **THEN** the probe asks port 11080 only

### Requirement: A probe list that cannot work is refused
With the `http` feature, `connect` SHALL fail with `ConfigRule::NoWebInterfacePorts` for an empty
list of probe ports, and with `ConfigRule::HttpsFeatureOff` when all ports use HTTPS and the
`https` feature is off.

#### Scenario: Only an HTTPS port without the feature
- **GIVEN** a build without the `https` feature
- **WHEN** a program calls `web_interface_probe_ports(&[10443])` and connects
- **THEN** `connect` returns `Err(Error::InvalidConfig(ConfigRule::HttpsFeatureOff))`

### Requirement: A receiver without the web interface is not asked
With the `http` feature, a probe in which every port refused the connection, with no HTTPS port left
out by the build, SHALL set `MissingSources::web_interface_refused`. If the stored value passed to
`AvrBuilder::missing` together with `AvrBuilder::known` already had it, the probe SHALL also set
`MissingSources::web_interface`, and then no page SHALL be asked: each page gives
`PageStatus::Skipped(SkipReason::Missing)`.

#### Scenario: Two connects without the web interface
- **GIVEN** the `https` feature is on, and the new `Avr` connected with `AvrBuilder::known` and
  `AvrBuilder::missing`, with `web_interface_refused` from an earlier connect
- **WHEN** the new `Avr` probes and every port refuses the connection
- **THEN** `web_interface` is true and the later reads send no request to the web interface

### Requirement: An answer of the web interface clears its missing flags
With the `http` feature, an answer of the web interface SHALL clear
`MissingSources::web_interface_refused`. A found port SHALL clear both web interface flags. A known
port SHALL drop a stored `MissingSources::web_interface`, and no probe runs then.

#### Scenario: The receiver was only starting
- **GIVEN** the new `Avr` connected with `AvrBuilder::known` and `AvrBuilder::missing`, with
  `web_interface_refused`, and no known web interface port
- **WHEN** the probe of the new `Avr` finds port 11080
- **THEN** both flags are false in `missing_sources()`

### Requirement: A failed page is asked once more
With the `http` feature, a page that answers a server error (HTTP 500 or higher) or an answer that
cannot be read SHALL be asked once more, and the second result SHALL count. The channel level page
SHALL be asked once only, because a Dirac ART filter makes it fail each time, and SHALL never be
added to the missing pages.

#### Scenario: A random server error
- **WHEN** the crossovers page answers status 500 once and then the page
- **THEN** the result for the page is `PageStatus::Read`

### Requirement: Missing pages are not asked again
With the `http` feature, a web interface page that answers 404 SHALL give `PageStatus::NotFound`
and, except the channel level page, be added to `MissingSources::web_pages`. A page that answers
HTTP 500 to both tries of one read, and was never read by this `Avr`, SHALL be added to
`MissingSources::web_pages_failed`. A page in either set, or in `MissingSources::all_web_pages` of
stored values, SHALL NOT be asked and SHALL give `PageStatus::Skipped(SkipReason::Missing)`.

#### Scenario: A page that the model does not have
- **WHEN** the XLR output page answers 404
- **THEN** the next `update_speaker_details` does not ask it and reports `Skipped(Missing)` for it

### Requirement: Each page has a result and a failed page is not an error
With the `http` feature, each read SHALL give a `PageStatus` for each page (`SpeakerDetails`,
`SourceDetails` or `PageResults` in read order, or one `PageStatus` for `update_system_settings`):
`Read`, `Skipped` with a reason, `NotFound`, `Refused` with the status (403 for a forbidden page) or
`Unreadable`. Such a page SHALL NOT be an error. A read SHALL give an error only when the receiver
cannot be reached or no probe port answers; pages read before stay in the state.

#### Scenario: One page cannot be read
- **WHEN** the system settings page is an HTML page
- **THEN** `update_system_settings` returns `Ok(PageStatus::Unreadable)`

### Requirement: Foreign or empty pages do not change the state
With the `http` feature, a well-formed XML page whose root element is not the one of the asked page
(the pages of `update_settings_availability` and `update_detailed_availability` accept any root
element), a page with no value, an HTML page or a body that is not valid XML SHALL be
`PageStatus::Unreadable` and SHALL NOT change the state. With the `https` feature, a TLS error on a
page SHALL also give `PageStatus::Unreadable`.

#### Scenario: The receiver sends the page of another table
- **WHEN** the distances page answers with the content of the crossovers page
- **THEN** the result is `Unreadable` and the distances in the state keep their values

### Requirement: A value that a signal page leaves out keeps its value
With the `http` feature, a value that the video signal page or the channels page does not mention
SHALL keep its value in the state. A value that such a page has as empty, or as no signal, SHALL
clear it.

#### Scenario: A partial video page
- **GIVEN** the state has an output resolution from an earlier read
- **WHEN** the video signal page has the input values but no output element
- **THEN** the output resolution keeps its value

### Requirement: The channel level page is skipped while a Dirac ART filter is on
With the `http` feature, `update_speaker_details` SHALL NOT ask the channel level page while the
state shows that a Dirac ART filter is active, and SHALL give
`PageStatus::Skipped(SkipReason::DiracArt)` for it.

#### Scenario: Dirac ART active
- **GIVEN** the state shows the Dirac ART filter on
- **WHEN** a program calls `update_speaker_details`
- **THEN** the channel level page is not asked

### Requirement: The signal pages give the video signal and the channels
With the `http` feature, the video signal page (`/ajax/info/get_config?type=3`) SHALL give the
resolution, HDR, color space, BT.2020, pixel depth and FRL rate of the input and the output, and
auto low latency mode and quick frame transport. The channels page (`type=2`) SHALL give the
channels of the signal and of the speakers. When they are read is in the start and signal-tracking
capabilities.

#### Scenario: BT.2020 on the input
- **WHEN** the video signal page has the input colorimetry `BT.2020`
- **THEN** the signal state shows BT.2020 for the input

### Requirement: The library only reads from the web interface
With the `http` feature, the library SHALL send only `GET` requests to the web interface. It SHALL
never change a setting through it.

#### Scenario: All reads of a start
- **WHEN** a start reads all pages of the web interface
- **THEN** every request to the web interface port is a `GET`

### Requirement: Web interface requests have their own limits
With the `http` feature, the requests to the web interface SHALL use
`AvrBuilder::web_interface_config`, by default `HttpConfig::web_interface()`, whose values the
http-client-and-pacing capability gives. They wait for commands over HTTP, as that capability says.

#### Scenario: A receiver without the web interface port
- **WHEN** the web interface port does not answer the connect
- **THEN** the read ends after one second with a timeout

### Requirement: A settings page keeps at most 64 settings
With the `http` feature, a settings availability page SHALL keep at most 64 settings of its group,
and a trigger page at most 64 items (the things that switch its trigger). Settings and items after
these SHALL be left out.

#### Scenario: A long settings page
- **WHEN** a settings availability page lists 70 settings
- **THEN** the state keeps the first 64 of them

### Requirement: Two sets of pages give the pages that both have
With the `http` feature, `WebPages::intersection` and the `&` operator SHALL give the set of the
pages that are in both sets, and `&=` SHALL keep in a set only the pages that the other set has
too. Two sets with no page in common SHALL give the empty set.

#### Scenario: One shared page
- **WHEN** one set has the video signal page and the system settings page, and the other has the
  system settings page and the audio channels page
- **THEN** the result has only the system settings page

#### Scenario: No shared page
- **WHEN** one set has the video signal page and the other has the audio channels page
- **THEN** the result is empty
