# device-video-tuner-controls Specification

## Purpose

Gives a program typed setters for the settings of the whole receiver, the video settings and the
tuner, with range and brand checks, a guarded factory reset, and a way to find out if a receiver has
a tuner.

## Requirements

### Requirement: Device setters check numbers
The device control (feature `http`) sends each setting as the zone-and-sound-controls requirement
"Setters return when the command is written" says. It SHALL give `Error::NumberOutOfRange`, with
nothing sent, for a Bluetooth output level outside 30 to 90 and a favorite outside 1 to 4.

#### Scenario: Favorite 5
- **WHEN** the caller calls `avr.device().select_favorite(5)`
- **THEN** the call gives `Error::NumberOutOfRange` and nothing is sent

### Requirement: Device setters of one brand
The illumination setters (feature `http`) SHALL give `Error::Unsupported`, with nothing sent, on a
Denon receiver, and the status display setter SHALL give it on a Marantz receiver.

#### Scenario: Illumination on a Denon receiver
- **WHEN** the caller calls `avr.device().set_illumination(mode)` on a Denon receiver
- **THEN** the call gives `Error::Unsupported` and nothing is sent

### Requirement: Source texts of the device setters
`select_video_source` and `select_record_source` (feature `http`) SHALL give
`Error::InvalidCommand`, with nothing sent, for a source without a telnet name. A `Source::Other`
whose text is empty or has a control character gives the same error, as the telnet-protocol
capability says.

#### Scenario: A source text with a control character
- **WHEN** the caller calls `select_video_source` with a `Source::Other` text that has a tab
- **THEN** the call gives `Error::InvalidCommand` and nothing is sent

### Requirement: A factory reset needs a fresh key
`DeviceControl::factory_reset` (feature `http`) SHALL need a `ResetKey` from
`DeviceControl::reset_key`. The key SHALL be valid for one reset, for 60 seconds, and only while it
is the last key given out. A key that is used, too old or replaced SHALL give
`Error::ResetKeyInvalid`, and nothing SHALL be sent. The key SHALL not be copyable.

#### Scenario: A key after 61 seconds
- **GIVEN** a key from `reset_key` 61 seconds ago
- **WHEN** the caller calls `factory_reset(key)`
- **THEN** the call gives `Error::ResetKeyInvalid` and the receiver is not reset

#### Scenario: A newer key exists
- **GIVEN** the caller got key one and then key two
- **WHEN** the caller calls `factory_reset` with key one
- **THEN** the call gives `Error::ResetKeyInvalid`

### Requirement: Video setters
The video control (feature `http`) sends each video setting as the zone-and-sound-controls
requirement "Setters return when the command is written" says. The receiver sends no error for a
setting that it does not have, so the state SHALL keep the old value then.

#### Scenario: A setting the receiver lacks
- **GIVEN** a receiver that does not have a video setting
- **WHEN** the caller sets it
- **THEN** the call returns when the line is written and the state does not change

### Requirement: Video numbers are checked
The video control (feature `http`) SHALL give `Error::NumberOutOfRange`, and send nothing, for a
contrast, brightness or saturation outside -50 to +50, or an enhancer above 12.

#### Scenario: Contrast out of range
- **WHEN** the caller calls `avr.video().set_contrast(60)`
- **THEN** the call gives `Error::NumberOutOfRange` and nothing is sent

### Requirement: Network audio commands of older receivers
`Avr::send` (feature `http`) with a network audio preset command SHALL give
`Error::NumberOutOfRange`, with nothing sent, for a preset outside 1 to 56. The receiver numbers
presets from `00`, so preset 1 SHALL be sent as `NSB00`. `Info::offers_command` tells which
receivers accept these commands, as the receiver-capabilities capability says.

#### Scenario: Preset 57
- **WHEN** the caller sends the network audio command for preset 57
- **THEN** the call gives `Error::NumberOutOfRange` and nothing is sent

### Requirement: Send does not check the preset count of the spec generation
`Avr::send` (feature `http`) SHALL NOT check the preset count of the spec generation: on a receiver
of the 2014 to 2016 specs, presets 37 to 56 are sent, and on a receiver of the current specs, all
presets. `Info::offers_command` gives false for them, as the receiver-capabilities capability says.

#### Scenario: Preset 40 on a receiver of the 2014 to 2016 specs
- **GIVEN** a receiver with the spec generation `Denon2015`
- **WHEN** the caller sends the network audio command for preset 40
- **THEN** the line `NSB39` is sent, and `offers_command` for it gives false

### Requirement: Tuner numbers are checked
The tuner control (feature `http`) SHALL give `Error::NumberOutOfRange`, with nothing sent, for a
preset outside 1 to 56 and for a multicast channel above 8. In `select_preset`, `store_preset`,
`select_hd_preset` and `store_hd_preset`, the form rule of the requirement "The form of the preset
numbers" comes first, as the receiver-capabilities requirement "Setter checks come in a fixed order"
says, so a number without a known form gives `Error::PresetFormUnknown`.

#### Scenario: Preset 57
- **GIVEN** a receiver with `CommApiVers` `0301`
- **WHEN** the caller calls `avr.tuner().select_preset(57, None)`
- **THEN** the call gives `Error::NumberOutOfRange` and nothing is sent

### Requirement: Lettered presets map to letters and numbers
The tuner control (feature `http`) SHALL map lettered presets 1 to `A1`, 9 to `B1` and 56 to `G8`.

#### Scenario: Lettered preset 56
- **WHEN** the caller calls `select_lettered_preset(56)`
- **THEN** the line `TPANG8` is written

### Requirement: The form of the preset numbers
`select_preset` and `store_preset` (feature `http`) SHALL use the form that the receiver reported
for its presets; else the form that the caller passes; else numbered presets on a receiver of the
current spec generation. Else they SHALL give `Error::PresetFormUnknown`, and nothing SHALL be sent.
The HD Radio preset setters SHALL use the same rule with the HD Radio presets.

#### Scenario: An older receiver without a reported form
- **GIVEN** a receiver with `CommApiVers` `0300` that has reported no preset
- **WHEN** the caller calls `select_preset(3, None)`
- **THEN** the call gives `Error::PresetFormUnknown` and nothing is sent

#### Scenario: A current receiver
- **GIVEN** a receiver with `CommApiVers` `0301` that has reported no preset
- **WHEN** the caller calls `select_preset(3, None)`
- **THEN** the line `TPAN03` is written

### Requirement: Tuner presets keep their gaps
`TunerState::presets` SHALL hold preset 1 first. A preset that the receiver has not reported SHALL
be `None`. A preset that the receiver reported as empty SHALL be a `TunerPreset` with no name and no
frequency.

#### Scenario: Only preset 3 reported
- **WHEN** the receiver reports only preset 3
- **THEN** `presets` has `None` for presets 1 and 2 and a value for preset 3

### Requirement: Tuner requests always use telnet
The tuner request methods (feature `http`) SHALL send queries, which need telnet, as the
commands-over-http requirement "Queries need telnet" says. The answers SHALL fill the tuner state.

#### Scenario: Presets without telnet
- **GIVEN** an `Avr` without an open telnet connection
- **WHEN** the caller calls `avr.tuner().request_presets()`
- **THEN** the call gives `Error::QueryNeedsTelnet`

### Requirement: Finding a tuner
`probe_tuner` (feature `telnet`) SHALL open a short telnet connection and ask for the power and the
source. It SHALL give `TunerInfo::Present` when the receiver is on and the source is the tuner or HD
Radio, with the band of the answer if one came, else `TunerInfo::Unknown`. It SHALL never give
`TunerInfo::Absent`. Each step SHALL wait up to the timeout; the connect and the writes keep the
limits of the tcp-connections capability. `probe_tuner_on` SHALL do the same on another port.

#### Scenario: Another source
- **GIVEN** a receiver whose main zone source is `GAME`
- **WHEN** the caller calls `probe_tuner(host, timeout)`
- **THEN** it gets `TunerInfo::Unknown`

### Requirement: The tuner of a running Avr
`Avr::tuner_info` (feature `http`) SHALL give `Info::tuner` when it is not `Unknown`. Else it SHALL
give `TunerInfo::Present` once the state has a band, frequency or tuning mode of the tuner or the HD
Radio tuner, and `TunerInfo::Unknown` otherwise.

#### Scenario: A frequency event
- **GIVEN** `Info::tuner` is `Unknown`
- **WHEN** the receiver sends a tuner frequency event
- **THEN** `tuner_info` gives `TunerInfo::Present`
