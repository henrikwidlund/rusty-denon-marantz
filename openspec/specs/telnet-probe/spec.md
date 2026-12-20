# telnet-probe Specification

## Purpose

Lets a program find out on telnet which values a receiver does not have, with read-only queries and
only from proven silence, and store the result for later connects.

## Requirements

### Requirement: The probe needs an open connection and the main zone on
`Avr::telnet_probe(limit)` (feature `telnet`) SHALL give `Error::NotConnected` if the telnet
connection is not open or ends first. It SHALL first wait for the queries that wait already, as
`Avr::telnet_sync` does, with its errors, and then give `Error::MainZoneOff`, with nothing sent, if
the state does not show the main zone as on.

#### Scenario: No telnet connection
- **GIVEN** an `Avr` without an open telnet connection
- **WHEN** the caller calls `telnet_probe`
- **THEN** it gets `Error::NotConnected`

#### Scenario: The receiver is in standby
- **GIVEN** a connected `Avr` whose state shows the main zone in standby
- **WHEN** the caller calls `telnet_probe`
- **THEN** it gets `Error::MainZoneOff` and no probe query is sent

### Requirement: The probe asks each offered value once, with read queries
The probe (feature `telnet`) SHALL send the query text of the brand for each value that
`Info::offers` gives true for when `Info::absent` is ignored, and then the power query last: `ZM?`,
or `PW?` on a receiver whose device information lists only the main zone. It SHALL send only the
query texts of the library's query table and the power query.

#### Scenario: The order of the queries
- **WHEN** the probe runs on a receiver with three zones
- **THEN** the last line it writes is `ZM?`

### Requirement: Each asked value is in one set
The `Probe` (feature `telnet`) SHALL put each asked value in exactly one of `answered`, `absent` and
`unknown`. Values that were not asked SHALL be in no set. An answer from another client's query, or
a late answer before the end, SHALL count as an answer.

#### Scenario: A value that answers
- **WHEN** the receiver answers `PSDEL ?` during the probe
- **THEN** the delay time value is in `answered`

### Requirement: A complete probe proves the order
`Probe::complete` (feature `telnet`) SHALL be true only if the power query was written after each
other query, no other write of it waited for an answer then, the receiver answered it, and the time
limit did not come first. The answer SHALL be matched by its text.

#### Scenario: The time limit comes first
- **WHEN** the limit ends before the power query is answered
- **THEN** `complete` is false and every value without an answer is in `unknown`
- **AND** the queries that wait are still sent

### Requirement: Silence proves absence only under the right conditions
With feature `telnet`, a value without an answer SHALL be in `absent` only if the probe is complete,
the value was not written again after the power query, the main zone was on and the zone of the
value was on (not needed for `Z2?` and `Z3?`) at the start and at the end, and the sound mode at the
start and at the end surely answers the value. Any other value without an answer SHALL be in
`unknown`.

#### Scenario: A zone 2 value while zone 2 is off
- **GIVEN** zone 2 is off during a complete probe
- **WHEN** the receiver does not answer `Z2PSBAS ?`
- **THEN** the zone 2 bass value is in `unknown`

### Requirement: Values that silence never proves absent
A probe (feature `telnet`) SHALL never mark these values absent: the values of the signal query
group and of the query group of older receivers, except HDR, the FRL rate and the extended
colorimetry; the channel volumes (`CV?`); the quick select names; the IMAX subwoofer mode; the
picture mode (`PV?`); the digital codec (`DC?`); and both auto lip sync queries.

#### Scenario: The digital codec
- **WHEN** the receiver does not answer `DC?` during a complete probe with all zones on
- **THEN** the digital codec value is in `unknown`, not in `absent`

### Requirement: The stored set after a probe
`Probe::absent_after(stored)` (feature `telnet`) SHALL give the stored values that are not in
`answered`, joined with `absent`, without the values that a probe never marks absent. A value in
`unknown` SHALL keep what the stored set had.

#### Scenario: A value that was found again
- **GIVEN** a stored set with `PSDEL ?` and `Z2PSBAS ?`
- **WHEN** a probe has `PSDEL ?` in `answered` and `Z2PSBAS ?` in `unknown`
- **THEN** `absent_after` gives a set with only `Z2PSBAS ?`

### Requirement: The quick selects that the probe saw
`Probe::quick_selects` (feature `telnet`) SHALL give the highest quick select in the names of the
state after the probe, also from names of before the probe and from slots with no name, if the quick
select names query is in `answered`. Else it SHALL be `None`.

#### Scenario: No answer to the names
- **WHEN** the receiver does not answer the quick select names query
- **THEN** `quick_selects` is `None`

### Requirement: The firmware of the receiver
`Avr::firmware` (feature `http`) SHALL give the HEOS player version (feature `heos`, while the
player is known) and the firmware of the device description.

#### Scenario: A receiver without HEOS
- **WHEN** the caller calls `Avr::firmware` on a receiver without HEOS
- **THEN** `heos` is `None` and `description` is the firmware of the device description

### Requirement: The firmware of the probe
`Probe::firmware` (feature `http`) SHALL hold the firmware at the probe.
`Probe::firmware_changed(now)` SHALL give `Some(true)` if a source that both have differs,
`Some(false)` if all such sources are equal, and `None` if no source is known on both sides.

#### Scenario: A firmware update
- **GIVEN** a probe made with HEOS version `1.100.0`
- **WHEN** `Avr::firmware` now gives HEOS version `1.101.0`
- **THEN** `firmware_changed` gives `Some(true)`

### Requirement: Stored sets of queries
`QuerySet` SHALL be a copyable set of values. With feature `serde`, it SHALL be stored as a list of
query texts (the Denon text, or the Marantz text if Denon has none), and texts that the library does
not know SHALL be skipped when it is read.

#### Scenario: A text of a newer library version
- **WHEN** a stored set has the texts `PSDEL ?` and `XYZ ?`
- **THEN** the read set has only the delay time value

### Requirement: A probe result can be stored
`Probe` and `FirmwareIds` SHALL be serializable with features `http` and `serde`.

#### Scenario: A stored probe
- **WHEN** the caller stores a `Probe` with serde and reads it back
- **THEN** the read value is equal to the stored one
