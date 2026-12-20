# appcommand-and-status-pages Specification

## Purpose

Reads the zones and the settings that a receiver gives over its `AppCommand` XML files or, on
receivers without `AppCommand`, over its status pages, sends only the requests that a receiver
answers, and tells a program which HTTP sources a receiver does not have.

Scenarios assume the default config, telnet not open and a build with the features that the
requirement names, unless a GIVEN says otherwise.

## Requirements

### Requirement: The zones are read with one AppCommand request
With the `http` feature, `Avr::update` on a receiver with `UpdateMethod::AppCommand` SHALL send one
`POST /goform/AppCommand.xml` with these queries: power, auto standby, dimmer, eco, source, volume,
mute, sound mode, renamed sources, deleted sources, zone names, friendly name, and tone control
unless it is left out. It SHALL put the values of the zones in `Info::zones` into the state, as the
receiver-state capability says.

#### Scenario: A receiver with two zones
- **GIVEN** a receiver with `UpdateMethod::AppCommand` whose `Info::zones` has the main zone and
  zone 2
- **WHEN** a program calls `Avr::update`
- **THEN** one request is sent, and the power, source, volume and mute of both zones are in the
  state

### Requirement: An AppCommand answer must have one item for each query
With the `http` feature, an answer to the `AppCommand.xml` request of `Avr::update` SHALL have
exactly one item for each query. An answer that is not XML, is an HTML page, has an unknown element
or another number of items SHALL give `Error::Protocol`, and the state SHALL NOT change. Values read
before an error stay in the state.

#### Scenario: A short answer
- **GIVEN** an `AvrX2016` receiver with `UpdateMethod::AppCommand` whose `Deviceinfo.xml` lists
  `GetToneControl`
- **WHEN** the receiver answers the update request with 12 items for 13 queries
- **THEN** `Avr::update` returns `Err(Error::Protocol { .. })` and the state keeps its values

### Requirement: Receivers without AppCommand are read over the status pages
With the `http` feature, on a receiver with `UpdateMethod::StatusPages`, `Avr::update` SHALL read
two pages for each zone in `Info::zones`: the status page (for example
`/goform/formMainZone_MainZoneXmlStatus.xml`) and the zone page. A page that the receiver does not
have, or that cannot be read, SHALL count as no page; only a receiver that cannot be reached SHALL
give an error. The source names SHALL come from the pages of the main zone.

#### Scenario: One page is missing
- **GIVEN** a receiver with `UpdateMethod::StatusPages`
- **WHEN** the receiver answers the status page of the main zone but answers 404 for its zone page
- **THEN** `Avr::update` succeeds and the values of the status page are in the state

### Requirement: Tone control is dropped when a receiver fails with it and works without it
With the `http` feature, on an `AvrX` receiver whose `Deviceinfo.xml` lists no queries, when the
update request with tone control fails for another reason than an unreachable receiver and the same
request without tone control is answered, tone control SHALL be left out of later reads, and
`MissingSources::tone_control` becomes true, as the requirement "The library tells which HTTP
sources a receiver does not have" says.

#### Scenario: An older `AvrX` receiver refuses tone control
- **GIVEN** an `AvrX` receiver whose `Deviceinfo.xml` lists no queries
- **WHEN** the update request fails with status 500 and the request without tone control is answered
- **THEN** the values are in the state and the next `Avr::update` sends no tone control query

### Requirement: Tone control is not asked when the list leaves it out
With the `http` feature, a receiver whose `Deviceinfo.xml` lists queries without `GetToneControl`
SHALL never be asked for tone control.

#### Scenario: A list without tone control
- **GIVEN** a receiver with `UpdateMethod::AppCommand` whose `Deviceinfo.xml` lists queries but not
  `GetToneControl`
- **WHEN** a program calls `Avr::update`
- **THEN** the request has no tone control query

### Requirement: The signal and the Audyssey settings are read with one AppCommand0300 request
With the `http` feature, `Avr::update_signal_and_settings` SHALL send one
`POST /goform/AppCommand0300.xml` with the queries for Audyssey, the video signal, the audio signal,
the input channels, the active speakers and the HDMI output, only those in `Info::queries`, the list
of `Deviceinfo.xml`. Without a list it SHALL send all but the HDMI output. It SHALL give
`PageStatus::NotFound` without a request for a receiver without `AppCommand` or with none of them
listed.

#### Scenario: A receiver from about 2015
- **GIVEN** a receiver with `UpdateMethod::AppCommand`
- **WHEN** `Deviceinfo.xml` lists `GetAudioInfo` and `GetVideoInfo` but not `GetOutputSettings`
- **THEN** the request has the listed queries only, and `Info::hdmi_output_over_http` is false

### Requirement: Only a 404 switches AppCommand0300.xml off
With the `http` feature, when `AppCommand0300.xml` answers status 404, the result SHALL be
`PageStatus::NotFound`, and `MissingSources::appcommand0300` becomes true, so the request is not
sent again, as the requirement "The library tells which HTTP sources a receiver does not have" says.
Another error status or an answer that cannot be read SHALL give `PageStatus::Refused` or
`PageStatus::Unreadable`, and the next call SHALL ask again. A receiver that cannot be reached SHALL
give an error.

#### Scenario: A server error
- **GIVEN** a receiver with `UpdateMethod::AppCommand` that gets some `AppCommand0300.xml` queries
- **WHEN** `AppCommand0300.xml` answers status 500
- **THEN** the result is `Ok(PageStatus::Refused(500))` and the next call sends the request again

### Requirement: AppCommand0300 items are matched by name
With the `http` feature, when an answer of `AppCommand0300.xml` has fewer items than queries, as a
busy receiver sends, the items that are there SHALL be used. An item with a name SHALL give the
first query with that name, and an item whose name no query has SHALL be skipped. An item without a
name SHALL count by its place only when the answer has an item for each query. An error item SHALL
leave the values as they are.

#### Scenario: An item of another request
- **WHEN** the answer has an item of another client's request with a name that this request did not
  ask
- **THEN** that item is skipped and the other items set their values

### Requirement: A blank value from HTTP does not clear a telnet value
With the `telnet` feature, while telnet is open, a blank Audyssey value or a blank HDMI output in an
`AppCommand0300.xml` answer SHALL NOT clear the value that telnet reported. A receiver that is not
calibrated with Audyssey answers blank Audyssey values; they count as unknown.

#### Scenario: Audyssey not calibrated
- **GIVEN** a receiver with `UpdateMethod::AppCommand` that gets `GetAudyssey`, and telnet is open
  and reported Dynamic EQ on
- **WHEN** the `AppCommand0300.xml` answer has a blank Dynamic EQ value
- **THEN** the state still shows Dynamic EQ on

### Requirement: Settings that only telnet reports are read over AppCommand0300 without telnet
With the `http` feature, on an `AppCommand` receiver whose `Deviceinfo.xml` lists version 2 of
`GetSurroundParameter`, the library SHALL read the settings queries that it lists from
`AppCommand0300.xml`, in a fast and a slow request. Only listed features, values with a telnet query
for the brand and zones the receiver has SHALL be asked. With the `telnet` feature, nothing SHALL be
sent while telnet is connected.

#### Scenario: Telnet is open
- **WHEN** telnet is connected and `Avr::refresh` runs
- **THEN** no settings request is sent to `AppCommand0300.xml`

#### Scenario: An older receiver
- **WHEN** `Deviceinfo.xml` lists only version 1 of `GetSurroundParameter`
- **THEN** no settings request is sent

### Requirement: A setting value that the mode does not use does not change the state
With the `http` feature, a settings value that the answer leaves blank, marks as not used in the
current sound mode (`control` 0), gives as a value that is not known, or gives out of range SHALL
NOT change the state. The old value stays until telnet or a later read gives it.

#### Scenario: Cinema EQ in a mode where it is not used
- **GIVEN** telnet is not open, and the receiver lists version 2 of `GetSurroundParameter` and
  cinema EQ
- **WHEN** the answer gives cinema EQ with `control` 0
- **THEN** the cinema EQ in the state keeps its value

### Requirement: Refresh without telnet reads the update and the settings
With the `http` feature, while telnet is not open, `Avr::refresh` SHALL run `Avr::update`, then read
the fast settings, then the slow ones. An error of `Avr::update` SHALL be returned, and the settings
are then not read. When the fast part fails, the slow part SHALL NOT be read. Of the settings
errors, only an unreachable error SHALL be returned.

#### Scenario: The update fails
- **GIVEN** telnet is not open
- **WHEN** the status read of `Avr::update` times out during `Avr::refresh`
- **THEN** `refresh` returns the timeout error and no settings request is sent

#### Scenario: The fast settings fail
- **GIVEN** telnet is not open
- **WHEN** the fast settings request answers status 500 during `Avr::refresh`
- **THEN** the slow settings are not read and `refresh` returns `Ok(())`

### Requirement: Refresh with telnet open asks on telnet
With the `telnet` feature, while telnet is open, `Avr::refresh` SHALL instead ask on telnet and, on
an `AppCommand` receiver, read over HTTP the zone names, and the dimmer, eco and auto standby when
the telnet query groups have no `Device` group, and return the first error. If telnet closes before
the queries are sent, it SHALL read over HTTP as without telnet.

#### Scenario: Telnet is open on an AppCommand receiver
- **GIVEN** telnet is open with the default query groups, on a receiver with
  `UpdateMethod::AppCommand`
- **WHEN** a program calls `Avr::refresh`
- **THEN** the queries are written on telnet, and HTTP reads the zone names, the dimmer, eco and
  auto standby, because the default groups have no `Device` group

### Requirement: What plays is read from the status page of the source
With the `http` feature, `Avr::update_now_playing` SHALL read the network audio page
(`/goform/formNetAudio_StatusXml.xml`) for network audio, the HD radio page for HD radio and the
tuner page for the tuner, as the source of the main zone shows. For another source it SHALL ask no
page, give `PageStatus::Skipped(SkipReason::NoPlayingSource)` and clear what plays. Only an
unreachable receiver SHALL give an error.

#### Scenario: A Blu-ray source
- **WHEN** the main zone plays an HDMI source and a program calls `update_now_playing`
- **THEN** no request is sent and the result is
  `Ok(PageStatus::Skipped(SkipReason::NoPlayingSource))`

### Requirement: Info tells which HTTP reads give a value
With the `http` feature, `Info::http_reads(query)` SHALL give the `HttpReads` methods (`UPDATE`,
`REFRESH`, `SIGNAL_AND_SETTINGS`, `SIGNAL_PAGES`) that read the value of the query over HTTP, from
what the receiver lists. It SHALL be empty when the receiver does not offer the value or its zone is
not in `Info::zones`. `Avr::http_reads` and `Info::http_reads_without` SHALL also leave out the
sources of `MissingSources`.

#### Scenario: A value that only telnet gives
- **WHEN** a program asks `info.http_reads(Query::QuickSelectNames)`
- **THEN** the result is empty

### Requirement: The library tells which HTTP sources a receiver does not have
With the `http` feature, `Avr::missing_sources` SHALL give `appcommand0300` after a 404 or when none
of its queries is listed, `tone_control` after tone control was dropped or is not listed, and the
web interface flags and pages of the web-interface capability. This `Avr` SHALL NOT ask these
sources again (the settings requests to `AppCommand0300.xml` are still sent), and SHALL NOT remove a
source once found, except the web interface flags by their rules.

#### Scenario: After the start
- **WHEN** `AppCommand0300.xml` answered 404 during the start
- **THEN** `missing_sources().appcommand0300` is true, and a later `update_signal_and_settings`
  gives `Ok(PageStatus::NotFound)` without a request

### Requirement: Stored missing sources are used with stored values only
With the `http` feature, `AvrBuilder::missing` SHALL make a new `Avr` start with the given missing
sources only together with `AvrBuilder::known`; without it a connect SHALL start with none and log
this at debug level.

#### Scenario: Missing sources without known values
- **WHEN** a program calls `AvrBuilder::missing(stored)` without `AvrBuilder::known`
- **THEN** the stored sources are not used: `missing_sources()` has only what the new connect found
  itself

### Requirement: Stored missing sources load from other versions
With the `http` and `serde` features, `MissingSources` SHALL load a stored value with a field
missing as false or empty and SHALL ignore an unknown field.

#### Scenario: A value stored without the web interface fields
- **WHEN** a program loads a stored `MissingSources` that has only `appcommand0300` and
  `tone_control`
- **THEN** the load works and the web interface flags are false and its page sets empty

### Requirement: Two missing sources values can be combined
With the `http` feature, `|` SHALL combine two `MissingSources` values: a flag is set when it is set
in either value, and each page set holds the pages of both.

#### Scenario: Two stored values
- **WHEN** a program combines a value with `tone_control` and a value with `appcommand0300`
- **THEN** the result has both flags set
