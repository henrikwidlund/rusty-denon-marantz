# commands-over-http Specification

## Purpose

Sends commands to a receiver over HTTP (`Avr::http_send`, and `Avr::send` and the typed controls
while telnet is not connected), and after them reads the changed values that HTTP has, because the
receiver sends no events over HTTP.

Scenarios assume the default config, telnet not open and a build with the features that the
requirement names, unless a GIVEN says otherwise.

## Requirements

### Requirement: A command goes on telnet if it is open, else over HTTP
With the `http` feature, `Avr::send` and all typed controls SHALL send a command over HTTP; with the
`telnet` feature, they SHALL send it on telnet while telnet is connected. A program that never opens
telnet SHALL be able to use all commands that the receiver accepts over HTTP. How commands go on
telnet is in the telnet-queries-and-pacing capability.

#### Scenario: No telnet
- **GIVEN** a program that never opened telnet
- **WHEN** it calls `avr.zone(Zone::Main)?.set_volume(...)`
- **THEN** the command is sent over HTTP

### Requirement: A send fails when telnet ends during it
With the `telnet` feature, when telnet ends between the check of `Avr::send` and the write,
`Avr::send` SHALL NOT send the command over HTTP. It gives the `Error::NotConnected` of the telnet
send, as the telnet-connection and telnet-queries-and-pacing capabilities say.

#### Scenario: Telnet ends during a send
- **GIVEN** telnet is connected
- **WHEN** the connection ends after `Avr::send` checked it and before the line is written
- **THEN** the result is `Err(Error::NotConnected)` and the command is not sent over HTTP

### Requirement: The HTTP command is the telnet line in a URL
With the `http` feature, `Avr::http_send` SHALL send `GET /goform/formiPhoneAppDirect.xml?` with the
telnet line of the command, its end trimmed and percent-encoded except letters, digits and `-._~:`.

#### Scenario: A bass command
- **WHEN** a program sends a bass of 0 dB (`PSBAS 50`) over HTTP
- **THEN** the request path is `/goform/formiPhoneAppDirect.xml?PSBAS%2050`

### Requirement: An HTTP command that cannot be sent is refused
With the `http` feature, `Avr::http_send` SHALL give `Error::InvalidCommand` for a command with text
that cannot be sent, and `Error::Unsupported` for a remote key that the brand or the zone does not
have, or a setting that the zone does not have. Nothing SHALL be sent then. A value outside
`Info::ranges` gives `Error::NumberOutOfRange`, as the receiver-capabilities capability says.

#### Scenario: A raw command with a line break
- **WHEN** a program sends `Command::Raw("PWON\rMV80")` with `http_send`
- **THEN** the result is `Err(Error::InvalidCommand { .. })` and no request is sent

### Requirement: Queries need telnet
With the `http` feature, `Avr::http_send` SHALL return `Error::QueryNeedsTelnet` and send nothing
for a query, a command whose line ends with `?` (white space at the end is ignored), because the
receiver answers queries on telnet only. A line without `?` at the end is not refused this way, also
one that makes the receiver send values, such as `NSE`. `Avr::send` SHALL do the same whenever
telnet is not connected, also while it connects again.

#### Scenario: A query without telnet
- **WHEN** a program sends `Command::Raw("PW?")` while telnet is not connected
- **THEN** the result is `Err(Error::QueryNeedsTelnet)`

### Requirement: An HTTP command returns when the receiver answered the request
With the `http` feature, `Avr::http_send` SHALL return `Ok` when the receiver answered the request
with a success status. The answer does not say whether the receiver did the command. A failed
request SHALL return the HTTP error. Commands go before HTTP reads, as the
http-client-and-pacing capability says.

#### Scenario: A command the receiver ignores
- **WHEN** the receiver answers a command with status 200 and does not change the value
- **THEN** `http_send` returns `Ok(())`, and the state shows the old value after the next read

### Requirement: A command is followed by a read of what it changes
With the `http` feature and the default `AvrBuilder::follow_up_read`, after a typed HTTP command the
library SHALL read over HTTP the values that it sets and that HTTP reads, such as power, volume,
source, sound mode or the tuner band. With `AppCommand` the read SHALL ask for small query groups
that hold them (the tuner page for the tuner), not a full update. A value that changes only as a
side effect (`Command::AllZoneStereo`) can stay unread. Other requirements add reads and exceptions.

#### Scenario: A volume command
- **WHEN** a program sends a main zone volume command over HTTP to an `AppCommand` receiver
- **THEN** a request that reads the volume and mute of all zones follows

### Requirement: Other HTTP commands read only the settings that their line matches
With the `http` feature, a typed command that changes none of the values of the requirement "A
command is followed by a read of what it changes", `Command::Raw` and key commands SHALL cause no
read, except the settings reads that their line matches, as the requirements "A source command also
reads the sound mode and the settings" and "Sound mode and setting commands read their settings"
say.

#### Scenario: A menu cursor command
- **WHEN** a program sends `Command::CursorUp` over HTTP
- **THEN** no read follows

### Requirement: Commands close in time can share one read
With the `http` feature, commands that come close in time can share one read after commands, which
reads the values of all of them. With the default `FollowUpRead`, a held key SHALL NOT cause one
read per command. The exact timing is in the doc of `FollowUpRead`.

#### Scenario: A held volume key
- **GIVEN** the receiver answers each request within 50 ms
- **WHEN** a program sends a volume command every 100 ms for 3 s
- **THEN** fewer reads of the volume follow than commands were sent

### Requirement: A read after commands runs between the commands
With the `http` feature, the requests of a read after commands SHALL wait while an HTTP command
waits or runs, and for the pacing of the http-client-and-pacing capability. They SHALL NOT wait for
the background pause after commands that other HTTP reads wait for, so that a read can run between
the commands of a held key.

#### Scenario: A command while the read is due
- **WHEN** a read after commands is due while a volume command over HTTP runs
- **THEN** the request of the read starts only after the command ended, and does not wait for the
  250 ms pause after it

### Requirement: Late values are read again
With the `http` feature, the receiver shows a new power state, source or sound mode late. When a
read after a command for one of these does not show a change, the library can read the value again,
until a read shows a change, but SHALL NOT read it again more than `FollowUpRead::retries` times
after the read for its last command. Reads for other commands, such as the sound mode that a
source command reads, come on top.

#### Scenario: A source that does not change
- **GIVEN** `Info::zones` has zone 2, and the receiver keeps the old source
- **WHEN** a program selects another source of zone 2 over HTTP
- **THEN** the reads after commands read the source at most 4 times: once for the command and at
  most 3 times again

### Requirement: A source command also reads the sound mode and the settings
With the `http` feature, a source command or a quick select of the main zone SHALL also read the
sound mode with the source, until a read shows the new source, and SHALL read all settings of
`AppCommand0300.xml` again. While telnet is open, the settings reads are not sent, as the
appcommand-and-status-pages capability says.

#### Scenario: A new source
- **GIVEN** telnet is not open, and an `AppCommand` receiver lists version 2 of
  `GetSurroundParameter`
- **WHEN** a program selects another source of the main zone over HTTP
- **THEN** the reads that follow have the source, the sound mode and the settings

### Requirement: Sound mode and setting commands read their settings
With the `http` feature, a sound mode command SHALL read the fast settings of `AppCommand0300.xml`
again. A command for one of these settings SHALL read its part. While telnet is open, these reads
are not sent, as the appcommand-and-status-pages capability says.

#### Scenario: A new sound mode
- **GIVEN** telnet is not open, and an `AppCommand` receiver that gets the settings queries
- **WHEN** a program selects another sound mode of the main zone over HTTP
- **THEN** the read that follows has the fast settings of `AppCommand0300.xml`

### Requirement: A failed request that may have run is also followed by a read
With the `http` feature, the read SHALL also follow a request that failed after it was sent: a
timeout or a network error for which `Error::is_not_sent` is false, or an answer that cannot be
read. No read SHALL follow a request that was not sent, a command that was refused before it was
sent, or a call whose future was dropped before the request ended. An answer with an error status
(`Error::Status`, `Error::Forbidden`) gets no read.

#### Scenario: A timeout
- **WHEN** a power command over HTTP times out after the request was sent
- **THEN** `http_send` returns `Err(Error::Timeout { .. })`, and the power state is read after it

### Requirement: Zones that HTTP does not read cause no read
With the `http` feature, no read SHALL follow a power, volume or source command, or an auto standby
command, for a zone that is not in `Info::zones`, because the HTTP reads do not have that zone. A
device power command (`DevicePowerOn`, `DevicePowerStandby`) SHALL still read the power, because it
is the power of all zones.

#### Scenario: Zone 3 on a two-zone list
- **GIVEN** `Info::zones` has the main zone and zone 2 only
- **WHEN** a program sends a zone 3 volume command over HTTP
- **THEN** no read follows

### Requirement: Reads that would undo telnet values or that the receiver lacks are skipped
With the `http` feature, the read of Audyssey or the HDMI output SHALL be skipped (with the `telnet`
feature) while telnet is open, or when `MissingSources::appcommand0300` is true, and is sent only to
receivers that get these queries.

#### Scenario: Telnet opens
- **GIVEN** telnet is open
- **WHEN** a program sends a Dynamic EQ command with `http_send`
- **THEN** no `AppCommand0300.xml` request follows

### Requirement: The tone control read is skipped when the receiver lacks tone control
With the `http` feature, the tone control read after a command SHALL be skipped when
`MissingSources::tone_control` is true.

#### Scenario: A bass command on a receiver without tone control
- **GIVEN** `MissingSources::tone_control` is true
- **WHEN** a program sends a bass command over HTTP
- **THEN** no tone control read follows

### Requirement: The tuner page is read only while the tuner plays
With the `http` feature, the read after a tuner band or frequency command SHALL read the tuner page
only while the main zone plays the tuner.

#### Scenario: A tuner command with another source
- **GIVEN** the main zone plays `GAME`
- **WHEN** a program sends a tuner frequency command over HTTP
- **THEN** the tuner page is not read

### Requirement: The read after a command uses the status pages without AppCommand
With the `http` feature, on a receiver with `UpdateMethod::StatusPages`, the read after a power,
volume, source, sound mode or device command SHALL read the status pages of the zones. Tone control,
Audyssey, the HDMI output and the settings SHALL NOT be read for them.

#### Scenario: An older receiver
- **WHEN** a program sends a mute command over HTTP to a receiver with status pages
- **THEN** the status and zone pages of the zones in `Info::zones` are read after it

### Requirement: A read after a command can find missing sources
With the `http` feature, the Audyssey, HDMI output and tone control reads after a command SHALL
set `MissingSources::appcommand0300` and `MissingSources::tone_control` by the rules of the
appcommand-and-status-pages capability. For tone control, the power read SHALL take the place of
the request without tone control.

#### Scenario: Tone control fails after a bass command
- **GIVEN** an `AvrX` receiver whose `Deviceinfo.xml` lists no queries
- **WHEN** the tone control read fails with status 500 and the power read is answered
- **THEN** `missing_sources().tone_control` is true and tone control is no longer read

### Requirement: The reads after commands can be set or turned off
With the `http` feature, `AvrBuilder::follow_up_read(None)` SHALL turn the reads after commands off.
`FollowUpRead::default()` SHALL give `quiet` 500 ms, `longest_wait` 2 s, `retry_every` 1.5 s and
`retries` 3; the doc of `FollowUpRead` says how they set the timing. After the `Avr` is dropped, no
new read SHALL start; a read that already runs is finished first.

#### Scenario: Reads turned off
- **WHEN** a program connects with `follow_up_read(None)` and sends a volume command over HTTP
- **THEN** no read follows

### Requirement: The settings of the reads after commands are checked
With the `http` feature, `FollowUpRead::check` SHALL refuse a zero `quiet`, `longest_wait` or
`retry_every` with `ConfigRule::FollowUpZeroTime`. `AvrBuilder::connect` checks it first, as the
errors-and-config-checks capability says.

#### Scenario: A zero quiet time
- **WHEN** a program connects with a `FollowUpRead` whose `quiet` is zero
- **THEN** `connect` returns `Err(Error::InvalidConfig(ConfigRule::FollowUpZeroTime))`

### Requirement: Analog tuner tuning commands read the tuner page
With the `http` feature and the default `AvrBuilder::follow_up_read`, `TunerCommand::Frequency`,
`FrequencyUp`, `FrequencyDown`, `Band`, `Preset`, `PresetUp`, `PresetDown` and `LetteredPreset`
sent over HTTP SHALL cause a read of the tuner band and frequency while the main zone plays the
tuner. The other tuner commands (tuning mode, leaving or storing a preset, DAB settings, HD Radio)
SHALL NOT cause one.

#### Scenario: A set frequency
- **GIVEN** the main zone plays the tuner
- **WHEN** a program sets a tuner frequency over HTTP
- **THEN** a read of the tuner page follows the command

#### Scenario: A stored preset
- **GIVEN** the main zone plays the tuner
- **WHEN** a program stores a tuner preset over HTTP
- **THEN** no read of the tuner page follows the command
