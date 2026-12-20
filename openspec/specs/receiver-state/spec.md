# receiver-state Specification

## Purpose

Gives a program one typed state of a receiver that telnet events and HTTP reads keep up to date, and
tells it each change, so that it can show what the receiver does without asking it again.

## Requirements

### Requirement: One state per receiver
An `Avr` (feature `http`) SHALL keep one `State` of the receiver: the values of each zone
(`ZoneState`) and of the whole receiver (`DeviceState`, with the signal, the sources, the sound
modes, what plays and the tuner). `Avr::snapshot` SHALL give a copy, `Avr::with_state` SHALL run a
function on it without a copy, and `Avr::state` SHALL give a watch of it.

#### Scenario: Read one value without a copy
- **GIVEN** a started `Avr` whose receiver has reported the main zone power as on
- **WHEN** the caller calls `avr.with_state(|state| state.zone(Zone::Main).power)`
- **THEN** it gets `Some(Power::On)`

### Requirement: A value is unknown until the receiver reports it
A value of the state SHALL be `None` until the receiver reports it: by a start, an update, a refresh
or telnet events. `None` SHALL also be the value
when the receiver does not have the value, or when it reports a text that is not a known
value in an `AppCommand` answer or for a signal value, as the doc of each field says.

#### Scenario: Before the first read
- **WHEN** the caller reads the state of an `Avr` before any start or update
- **THEN** every value is `None` or empty

#### Scenario: A zone that never reported
- **GIVEN** a receiver that has sent no line and no answer for zone 3
- **WHEN** the caller reads `state.zone(Zone::Zone3).volume`
- **THEN** it is `None`

### Requirement: Each change is told once
`Avr::changes` (feature `http`) SHALL give each change of the state as a `Change` with the zone
(`None` for a value of the whole receiver) and the `Setting` that changed, not the new value. A line
or an answer that does not change a value SHALL give no `Change`. A change that a line or an answer
causes in another value, for example cleared now playing after a new source, SHALL come after the
change of that line or answer.

#### Scenario: A volume event
- **GIVEN** a subscriber of `avr.changes()` and the main zone volume at -40.0 dB
- **WHEN** the receiver sends `MV395`
- **THEN** the subscriber gets one `Change` with zone `Main` and setting `Volume`
- **AND** the state has -40.5 dB

#### Scenario: The same value again
- **WHEN** the receiver sends `MV395` a second time
- **THEN** no `Change` is given

### Requirement: A slow subscriber reads the state again
With feature `http`, the changes SHALL be kept for each subscriber up to 256 changes. A subscriber
that has more changes it has not read SHALL get `RecvError::Lagged` and lose the oldest changes. The
state SHALL still be right, so the subscriber reads it again with `Avr::snapshot` and goes on
listening.

#### Scenario: A subscriber that does not read
- **GIVEN** a subscriber that does not read while 300 changes are made
- **WHEN** it reads again
- **THEN** it gets `RecvError::Lagged`, and `Avr::snapshot` has the latest values

### Requirement: Telnet and HTTP change the same state
Telnet events (feature `telnet`), `AppCommand` answers, status pages and web interface pages SHALL
all change the one state and SHALL all be told through `Avr::changes`. Which telnet lines reach the
state is in the telnet-connection capability.

#### Scenario: A source name over HTTP and a source over telnet
- **GIVEN** the source list names `SAT/CBL` as `Sat` from an `SSFUNSAT/CBL Sat` event
- **WHEN** an `AppCommand` answer gives `Sat` as the source of the main zone
- **THEN** the main zone source is `Source::SatCbl`

### Requirement: Unreadable text from telnet keeps the last value
A telnet event whose text is not a known value SHALL keep the last known value. The signal values
SHALL be the exception: an unreadable signal text SHALL make that value unknown. A source text of an
`SV` or `SR` event that is not a known source SHALL be kept as `Source::Other`, and so is one of an
`SI` event, as the requirement "A source from telnet is the source itself" says. A sound setting
that is not known is kept as text, as the requirement "Unknown sound settings are kept as text"
says.

#### Scenario: A volume line with garbage
- **GIVEN** the main zone volume at -36.5 dB
- **WHEN** the receiver sends `MVxyz`
- **THEN** the volume stays -36.5 dB and no `Change` is given

### Requirement: Unknown sound settings are kept as text
A main zone `PS` or `SSTTR` event whose name or value is not known SHALL be kept as text in
`SoundSettings::other`, for up to 256 names, except as the requirements "Some sound setting events
are not kept as text" and "The sound settings that the state reads are not kept as text" say. A new
or changed text SHALL give a `SoundSettings` change. A typed value of that name SHALL stay. A known
value SHALL remove the text; for `EFF`, `SWL` and `DIL` (on/off and a number), only a known number
SHALL.

#### Scenario: A setting of a newer receiver
- **WHEN** the receiver sends `PSXYZ HEV`
- **THEN** `SoundSettings::other` has `XYZ` with the text `HEV`, and a `SoundSettings` change is
  given

### Requirement: Some sound setting events are not kept as text
These events SHALL NOT be kept in `SoundSettings::other`: a name that is not 1 to 16 letters or
digits (also `SP:` of `PSSP:`), an event with no space after the name other than `PSMODE:`, `PSSB:`,
`PSFH:`, `PSSP:` and `PSMULTEQ:`, an empty value, the values `?`, `UP` and `DOWN`, an `SSTTR` event
with the value `END`, and zone 2 and 3 `PS` events.

#### Scenario: A colon form with no space
- **WHEN** the receiver sends `PSABC:ON`
- **THEN** `SoundSettings::other` has no `ABC`, and no change is given

### Requirement: The sound settings that the state reads are not kept as text
The main zone `PS` names that the state reads (`TONE`, `BAS`, `TRE`, `MULTEQ`, `DYNEQ`, `REFLEV`,
`DYNVOL`, `LFC`, `CNTAMT`, `DIRAC`) SHALL NOT be kept in `SoundSettings::other`. An unknown value of
such a name SHALL keep the last value, as the requirement "Unreadable text from telnet keeps the
last value" says.

#### Scenario: An unknown Dynamic EQ value
- **GIVEN** Dynamic EQ is on
- **WHEN** the receiver sends `PSDYNEQ XYZ`
- **THEN** Dynamic EQ stays on, and `SoundSettings::other` has no `DYNEQ`

### Requirement: An HTTP answer is a full snapshot of its values
An `AppCommand.xml` value, or an Audyssey, HDMI output or signal value of `AppCommand0300.xml`, that
is empty or not known SHALL make the value unknown (`None`). The exceptions are the requirements
"Some blank HTTP values change nothing" and "A source name from HTTP is searched in the source
names", and, while telnet is open, blank Audyssey and HDMI output values
(appcommand-and-status-pages capability). A value that the answer does not have SHALL keep its last
value.

#### Scenario: An unreadable volume in an answer
- **GIVEN** the zone 2 volume at -40.0 dB
- **WHEN** an `AppCommand` answer gives `loud` as the zone 2 volume
- **THEN** the zone 2 volume is `None` and a `Change` with setting `Volume` is given

### Requirement: Some blank HTTP values change nothing
A blank friendly name, blank tone control values and a missing sound mode category in an HTTP answer
SHALL change nothing. Settings values of `AppCommand0300.xml` follow the appcommand-and-status-pages
capability.

#### Scenario: A blank friendly name
- **GIVEN** the state has the friendly name `Living Room`
- **WHEN** an `AppCommand` answer has a blank friendly name
- **THEN** the friendly name stays `Living Room` and no `Change` is given

### Requirement: Power follows the zone events
On a receiver whose device information lists only the main zone, the `PW` events SHALL give the
power of the main zone. On all other receivers, also those without a zone count, the main zone SHALL
follow the `ZM` events and `PW` events SHALL not change it. Zone 2 and zone 3 SHALL follow their
`Z2` and `Z3` power events.

#### Scenario: A receiver with one zone
- **GIVEN** a receiver that lists one zone
- **WHEN** the receiver sends `PWSTANDBY`
- **THEN** the main zone power is standby

### Requirement: A zone 2 or zone 3 line changes only values of that zone
A telnet line of zone 2 or zone 3 SHALL change only values of that zone. A line of these zones
that names a value that only the main zone or the receiver has SHALL change nothing.

#### Scenario: A main zone setting on a zone 2 line
- **GIVEN** Dynamic EQ is off
- **WHEN** the receiver sends `Z2PSDYNEQ ON`
- **THEN** Dynamic EQ stays off and no `Change` is given

### Requirement: Bass, treble and sound mode of an AppCommand answer are of the main zone
The bass, the treble and the sound mode of an `AppCommand` answer SHALL change only the main zone,
because the answer has them for the main zone only.

#### Scenario: Bass in the zone 2 part of an AppCommand answer
- **WHEN** an `AppCommand` answer for zone 2 has a bass value
- **THEN** the bass of zone 2 does not change

### Requirement: Volume texts of all receiver ages
The state SHALL read a volume event in steps of 0.5 dB from -80.0 to +18.0 dB. The texts `--`, `99`,
`990` and `995` (the last three of receivers from before about 2013) SHALL be the lowest volume;
other texts that start with `99`, such as `991`, SHALL NOT be a volume. A higher number SHALL be the
highest volume. In an `AppCommand` answer, `--` SHALL be the lowest volume.

#### Scenario: The lowest volume of an older receiver
- **WHEN** the receiver sends `MV99`
- **THEN** the main zone volume is -80.0 dB

### Requirement: Sound mode text in one form
The sound mode SHALL be stored in upper case with single spaces and no spaces at the ends, so that
one mode from telnet and from HTTP compares equal. A blank mode SHALL not be stored. Only the main
zone SHALL have a sound mode.

#### Scenario: Mixed case and double spaces
- **WHEN** an `AppCommand` answer gives the sound mode `Dts  Surround`
- **THEN** the main zone sound mode is `DTS SURROUND`

### Requirement: A quick select line is not a sound mode
An `MS` line with `QUICK` or `SMART` SHALL change the quick select of the main zone, not the sound
mode.

#### Scenario: A quick select line
- **WHEN** the receiver sends `MSQUICK1`
- **THEN** the main zone quick select is 1 and the sound mode does not change

### Requirement: A source from telnet is the source itself
A telnet `SI` event SHALL set the source that its name stands for, read with `Source::from_name`: a
telnet name, a display name or another known name, in any ASCII case; any other text SHALL be kept
as `Source::Other`. An `SI` event with only spaces SHALL be ignored.

#### Scenario: A telnet name
- **WHEN** the receiver sends `SIIRADIO`
- **THEN** the main zone source is `Source::InternetRadio`, shown as `Internet Radio`

### Requirement: A source name from HTTP is searched in the source names
A source name from an `AppCommand` answer or a status page SHALL first be searched in the names that
the user gave the sources, then read with `Source::from_name`. A name that fits no source SHALL be
kept as `Source::Other`. A source from an `SI` event SHALL stay when the name is one of its own
names or fits no source. A name of only spaces SHALL clear the source.

#### Scenario: A renamed source
- **GIVEN** the source list has the name `CD` for the source `TUNER`
- **WHEN** an `AppCommand` answer gives `CD` as the source of the main zone
- **THEN** the main zone source is `Source::Tuner`

### Requirement: New source names can change the source of a zone
When the names of the sources change, a zone whose source came from an HTTP name, or whose `SI`
source was kept because its HTTP name fit no source, SHALL be searched again by that name. If an
entry now has the name, the zone SHALL get that source. The `Sources` change SHALL come first; if
what plays is cleared, its `NowPlaying` change SHALL come before the `Source` change. If no entry
has the name, the source SHALL stay.

#### Scenario: A rename after the answer
- **GIVEN** the main zone source came from the HTTP name `Apple TV`, which no entry had
- **WHEN** the receiver sends `SSFUNMPLAY Apple TV`
- **THEN** the main zone source is `Source::MediaPlayer`
- **AND** a `Sources` change comes before the `Source` change

### Requirement: The source list keeps the reported sources
The source list SHALL keep the sources in the order that the receiver reports them, with the name
that the user gave, whether each is in use, and the default and automatic names and inputs of the
web interface. The list SHALL hold at most 64 sources.

#### Scenario: A renamed source
- **WHEN** the receiver sends `SSFUNMPLAY Apple TV`
- **THEN** the source list has an entry for `MPLAY` with the name `Apple TV`

### Requirement: The source list leaves out SOURCE
`SOURCE`, which means the source of the main zone, SHALL not be in the source list.

#### Scenario: A SOURCE name event
- **WHEN** the receiver sends a source name event for `SOURCE`
- **THEN** the source list has no entry for `SOURCE`

### Requirement: A new main source clears what plays
When the source of the main zone changes, the state SHALL clear what plays (`NowPlaying`) and give a
`NowPlaying` change after the `Source` change, if it was not empty. When new source names change the
source, the `NowPlaying` change comes before the `Source` change, as the requirement "New source
names can change the source of a zone" says.

#### Scenario: From the media player to a game console
- **GIVEN** the main zone source `MPLAY` and a title from an `NSE` line
- **WHEN** the receiver sends `SIGAME`
- **THEN** the subscriber gets a `Source` change and then a `NowPlaying` change
- **AND** now playing is empty

### Requirement: What plays
The state SHALL fill now playing from the `NSE` lines of network audio (line 0 status, 1 title, 2
artist, 4 album; other lines unused), from the `HD` events of HD radio (artist, title, album,
station) and from their status pages; a page SHALL replace all values. Control characters SHALL be
removed, and so SHALL spaces at the ends. A receiver that uses HEOS for network audio gives none.

#### Scenario: A title line
- **WHEN** the receiver sends `NSE1Song`
- **THEN** the now playing title is `Song` and a `NowPlaying` change is given

### Requirement: What the main source plays
`State::main_playing_kind` SHALL give what the source of the main zone plays: network audio, the
tuner or HD radio, as `Source::playing_kind` says, and `None` for another source or no source.

#### Scenario: The tuner
- **WHEN** the main zone source is `TUNER`
- **THEN** `main_playing_kind` gives `PlayingKind::Tuner`

### Requirement: The channel list ends with its END line
The levels of the `CV` events of the main zone SHALL be kept for each channel. The channels of a
`CV` list SHALL become the active channels only at its `CVEND` line. An empty list SHALL be ignored.

#### Scenario: A full list
- **WHEN** the receiver sends `CVFL 50`, `CVC 50` and `CVEND`
- **THEN** the active channels are the front left and the center channel

### Requirement: Unfinished lists are forgotten at a new connection
A `CV` list or a sound mode list that a telnet connection did not finish SHALL be forgotten when a
new connection starts (`State::connection_started`), so that it is not joined with the next list.

#### Scenario: A channel list cut by a reconnect
- **GIVEN** the receiver sent `CVFL 50` and the connection ended before `CVEND`
- **WHEN** a new connection starts and the receiver sends `CVC 50` and `CVEND`
- **THEN** the active channels are only the center channel

#### Scenario: A sound mode list cut by a reconnect
- **GIVEN** the receiver sent `OPSMLALL MOV011Stereo` and the connection ended before
  `OPSMLALL END`
- **WHEN** a new connection starts and the receiver sends `OPSMLALL MUS080Stereo` and
  `OPSMLALL END`
- **THEN** the sound mode list has one entry

### Requirement: Values that the receiver changes without telling
`Setting::quiet_changes` SHALL give the queries of the values that the receiver changes when a
setting changes but does not send, so that the caller can ask them. For example, a Dirac filter
changes tone control and the Audyssey values, a speaker preset also the Dirac slots and filter, and
a new main zone source the digital input mode. It SHALL be empty for most settings.

#### Scenario: A new Dirac filter
- **WHEN** a `Change` with setting `DiracFilter` comes
- **THEN** `quiet_changes` gives the queries of tone control, bass, treble and the Audyssey
  values

### Requirement: A source is stored as its name
With feature `serde`, a `Source` SHALL be stored as its display name and read back with
`Source::from_name`, so that stored data does not depend on Rust names. A blank text SHALL fail to
read.

#### Scenario: A stored source
- **WHEN** the caller stores `Source::InternetRadio` with serde
- **THEN** the stored text is `Internet Radio`, and reading it gives `Source::InternetRadio`

### Requirement: A copy of the state can hold sent commands
`State::apply_command` SHALL apply a command as if the receiver had sent back the line that the
command writes for the brand and zone. Queries, the volume steps and the sound mode steps SHALL
change nothing. On a receiver with only the main zone, a zone off command SHALL be stored as
standby.

#### Scenario: A toggle on a copy
- **GIVEN** a copy of the state with the main zone muted
- **WHEN** the caller applies `Command::Mute(false)` to the copy
- **THEN** the copy shows the main zone not muted, and the state of the `Avr` does not change
