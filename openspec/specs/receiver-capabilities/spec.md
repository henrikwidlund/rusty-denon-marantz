# receiver-capabilities Specification

## Purpose

Tells a program what a receiver has, from its device information, its protocol spec generation and
stored probe results, so that it can hide what the receiver does not have and see before a send
whether a setting can change now.

## Requirements

### Requirement: The spec generation comes from CommApiVers and the brand
`Info::spec_generation` (feature `http`) SHALL give the protocol spec generation from `CommApiVers`
and the brand: `0210` is the Denon specs of 2012 and 2013 or the Marantz spec of 2013, `0250` and
`0300` the Denon or Marantz specs of 2014 to 2016, `0301` and higher the current specs. Any other
version, or none, SHALL give `SpecGeneration::Unknown`.

#### Scenario: A current receiver
- **WHEN** `Deviceinfo.xml` gives `CommApiVers` `0301`
- **THEN** the generation is `SpecGeneration::Current`

#### Scenario: An older Marantz receiver
- **WHEN** a Marantz receiver gives `CommApiVers` `0300`
- **THEN** the generation is `SpecGeneration::Marantz2015`

### Requirement: Supports follows the specs of the generation
`Info::supports` (feature `http`) SHALL give true if a spec of the generation lists the feature for
at least one model, and true for `SpecGeneration::Unknown`. A command that a spec lists for no model
SHALL not count.

#### Scenario: Pro Logic mode on a current receiver
- **WHEN** the caller asks `supports(SpecFeature::ProLogicMode)` for a `CommApiVers` `0301` receiver
- **THEN** it gets false

### Requirement: A receiver has HEOS from CommApiVers 0301
`Info::has_heos` (feature `http`) SHALL be true only for a receiver whose `CommApiVers` is `0301` or
higher.

#### Scenario: A receiver of 2015
- **WHEN** `CommApiVers` is `0300`
- **THEN** `has_heos` is false

### Requirement: A receiver has the signal check from CommApiVers 0301
`Info::has_signal_check` (feature `http`) SHALL give the same answer as `Info::has_heos`: true only
for a receiver whose `CommApiVers` is `0301` or higher.

#### Scenario: A current receiver
- **WHEN** `CommApiVers` is `0301`
- **THEN** `has_signal_check` is true

### Requirement: Offers tells if the receiver may have a value
`Info::offers` (feature `http`) SHALL give true only if the brand has a query for the value, the
spec generation has it, the device information lists its feature (or lists no features), the
receiver has the zone of the value, and `Info::absent` does not have it. A zone SHALL count as
missing when the device information gives a zone count that does not reach it, or when
`Info::absent` has the power query of that zone. Without a zone count, zone 2 and zone 3 count as
present.

#### Scenario: A value the brand has no query for
- **WHEN** the caller asks `offers(Query::RoomSize)` on a Marantz receiver
- **THEN** it gets false

#### Scenario: What the device information does not say
- **GIVEN** a receiver whose device information lists no features and no zone count
- **WHEN** the caller asks `offers(Query::Zone2Bass)`
- **THEN** it gets true

### Requirement: Offers for a command line
`Info::offers_line` (feature `http`) SHALL give true if the spec generation has what the line needs
and `offers` is true for the value that the line sets; it SHALL not check ranges.

#### Scenario: A bass line of zone 2 on a receiver with one zone
- **GIVEN** the device information lists one zone
- **WHEN** the caller asks `offers_line("Z2PSBAS 50")`
- **THEN** it gets false

### Requirement: Offers for a command
`Info::offers_command` (feature `http`) SHALL need what `offers_line` needs, and also the zone, a
value inside `Info::ranges`, an allowed quick select, for a network audio preset a number at most
`SpecGeneration::network_presets`, and for another network audio command the network audio
feature.

#### Scenario: A preset on a receiver with HEOS
- **WHEN** the caller asks `offers_command` for a network audio preset on a `0301` receiver
- **THEN** it gets false

#### Scenario: A quick select above the slots
- **GIVEN** a receiver with 5 quick select slots
- **WHEN** the caller asks `offers_command` for quick select 6
- **THEN** it gets false

### Requirement: Offers for a toggle
`Info::offers_toggle` (feature `http`) SHALL give `offers` for the query of the toggle. The
subwoofer toggle SHALL also count when the channel volume query is offered, for receivers that
report the subwoofer in the `CV` list. The power of the main zone SHALL always count.

#### Scenario: The main zone power
- **WHEN** the caller asks `offers_toggle(Toggle::Power(Zone::Main))`
- **THEN** it gets true

### Requirement: Features of the device information
The library SHALL read the features that `Deviceinfo.xml` lists into `Info::features` (feature
`http`). A file that does not list the LFE entry of the surround parameters SHALL give `None`: files
of about 2015 and older list only a few features, and `None` SHALL count as all features listed.

#### Scenario: A file of an older receiver
- **WHEN** `Deviceinfo.xml` has no `SurroundParameter/LFE` entry
- **THEN** `Info::features` is `None`

### Requirement: Setters keep to the listed ranges
With feature `http`, a command of a typed control, `Avr::send`, `Avr::telnet_send` (feature
`telnet`) or `Avr::http_send` with a value outside a range that `Deviceinfo.xml` lists, or between
its steps, SHALL give `Error::NumberOutOfRange`, and the command SHALL NOT be sent. A typed control
has checks that come first, as the requirement "Setter checks come in a fixed order" says. A volume
SHALL be checked only against the highest volume of the zone. A value whose range is not listed
SHALL pass.

#### Scenario: A volume above the listed scale
- **GIVEN** a receiver that lists -10 dB as the highest volume of the main zone
- **WHEN** the caller sets the main zone volume to -5 dB
- **THEN** the call gives `Error::NumberOutOfRange` and nothing is sent

### Requirement: Setter checks come in a fixed order
With feature `http`, a setter of a typed control SHALL check in this order and give the error of the
first failed check, with nothing sent: its own checks of the call and the value (such as
`Error::VolumeOutOfRange`, `Error::ToneOutOfRange`, `Error::DiracSlotOutOfRange`,
`Error::NoSoundMode` or `Error::PresetFormUnknown`), then the block checks of the state, then the
listed ranges, then the command text checks (brand, zone, text and fixed numbers) in the order of
each command.

#### Scenario: A volume above both ranges
- **GIVEN** a receiver that lists -10 dB as the highest volume of the main zone
- **WHEN** the caller sets the main zone volume to +30 dB with `set_volume_db`
- **THEN** the call gives `Error::VolumeOutOfRange`, not `Error::NumberOutOfRange`

#### Scenario: An Auro strength in a Dolby mode
- **GIVEN** a receiver that offers the Auro-Matic preset, and the state shows the sound mode
  `DOLBY SURROUND`
- **WHEN** the caller calls `avr.sound().set_auro_matic_strength(20)`
- **THEN** the call gives `Error::AuroBlockedBySoundMode`, not `Error::NumberOutOfRange`

### Requirement: The number of quick select slots
`Info::quick_select_slots` (feature `http`) SHALL give the highest of the count that the device
information lists, 5, and `Info::reported_quick_selects`, at most 6. A listed `0` SHALL use no
default: the slots are then `Info::reported_quick_selects`, at most 6. `quick_select_slots(listed,
reported)` SHALL give the same without an `Info`.

#### Scenario: A receiver that lists 4
- **GIVEN** the device information lists 4 quick selects and none were reported
- **WHEN** the caller asks `quick_select_slots()`
- **THEN** it gets 5

### Requirement: A quick select is allowed up to the slots
`Info::allows_quick_select` (feature `http`) SHALL allow the numbers from 1 to
`Info::quick_select_slots`.

#### Scenario: Quick select 0
- **WHEN** the caller asks `allows_quick_select(0)`
- **THEN** it gets false

### Requirement: The telnet connection raises the reported quick selects
With feature `telnet`, when the receiver reports a quick select name with a number above
`Info::reported_quick_selects`, the connection SHALL raise that field in `Avr::info` before the
`QuickSelectNames` change is told. It SHALL never lower it.

#### Scenario: A sixth quick select
- **GIVEN** `reported_quick_selects` is 5
- **WHEN** the receiver reports the name of quick select 6
- **THEN** `avr.info().reported_quick_selects` is 6 when the `QuickSelectNames` change comes

### Requirement: The caller sets the reported quick selects
`AvrBuilder::quick_selects` (feature `http`) SHALL set `Info::reported_quick_selects` for a connect
without stored values, for example from `Probe::quick_selects` of an earlier telnet probe. With
`AvrBuilder::known` it SHALL replace the stored value, also with a lower one.

#### Scenario: A probe result
- **WHEN** the caller connects with `quick_selects(6)` and without `AvrBuilder::known`
- **THEN** `avr.info().reported_quick_selects` is 6

### Requirement: Zones of the receiver
`Info::zones` (feature `http`) SHALL hold the main zone and the zones up to the zone count of the
device information; without a count it SHALL hold the main zone only. Without a count, `offers`
still allows the values of zone 2 and zone 3, as the requirement "Offers tells if the receiver may
have a value" says. The zone check of the controls is in the zone-and-sound-controls capability.

#### Scenario: A receiver with two zones
- **GIVEN** the device information lists 2 zones
- **WHEN** the caller reads `Info::zones`
- **THEN** it has the main zone and zone 2

#### Scenario: No zone count
- **GIVEN** the device information gives no zone count
- **WHEN** the caller asks `offers(Query::Zone3Power)`
- **THEN** it gets true

### Requirement: Absent values hide their controls
With feature `http`, for a value in `Info::absent`, `offers`, `offers_line` and `offers_command`
SHALL give false. For a zone whose power query is in `Info::absent`, they give false for every value
of that zone, as the requirement "Offers tells if the receiver may have a value" says. How telnet
leaves absent values out is in the telnet-queries-and-pacing capability, and that `Avr::send` does
not check the set is in the zone-and-sound-controls capability.

#### Scenario: An absent zone
- **GIVEN** `Info::absent` has `Z2?`
- **WHEN** the caller asks `offers(Query::Zone2Bass)`
- **THEN** it gets false

### Requirement: HTTP reads still fill an absent value
With feature `http`, an HTTP read that gives a value in `Info::absent` SHALL still put it into the
state.

#### Scenario: An absent value on the video signal page
- **GIVEN** `Info::absent` has the HDR value
- **WHEN** the video signal page gives the HDR format of the input
- **THEN** the state has that HDR format

### Requirement: Absent values are not serialized
With feature `serde`, `Info::absent` SHALL not be serialized, and SHALL be empty after an `Info` is
read back. The caller stores the set on its own.

#### Scenario: An Info read back
- **GIVEN** an `Info` whose `absent` has `Z2?`
- **WHEN** the caller stores it with serde and reads it back
- **THEN** `absent` of the read value is empty

### Requirement: The caller sets the absent values
`AvrBuilder::absent` (feature `http`) SHALL set `Info::absent` at the connect and replace the set of
`AvrBuilder::known`; an empty set SHALL clear it.

#### Scenario: Stored values with a new absent set
- **WHEN** the caller connects with `AvrBuilder::known(stored)` and `AvrBuilder::absent` with an
  empty set
- **THEN** `avr.info().absent` is empty

### Requirement: The caller replaces the absent values on a running Avr
`Avr::set_absent` (feature `http`) SHALL replace `Info::absent` without a new connect. Lists and
checks made after the call SHALL use the new set; queries that wait to be sent and waits that run
SHALL keep the old set.

#### Scenario: A probe result on a running connection
- **GIVEN** a connected `Avr` and a probe result
- **WHEN** the caller calls `avr.set_absent(probe.absent_after(avr.info().absent))`
- **THEN** `avr.info().offers` gives false for the new absent values

### Requirement: What the device information says about a tuner
`Info::tuner` (feature `http`) SHALL be `TunerInfo::Present` with the listed bands,
`TunerInfo::Absent`, or `TunerInfo::Unknown` when the device information does not say. A receiver
older than about 2013, and one that only lists a tuner source, SHALL give `Unknown`.

#### Scenario: Only a link to the tuner block
- **WHEN** `Deviceinfo.xml` links the tuner source to `TunerOperation`
- **AND** that block has no `Control` value
- **THEN** `Info::tuner` is `TunerInfo::Unknown`

### Requirement: DAB only when a DAB band is listed
`Info::has_dab` (feature `http`) SHALL be true only when the device information lists a DAB band.

#### Scenario: A tuner with FM and AM
- **WHEN** the device information lists the tuner bands FM and AM
- **THEN** `has_dab` is false

### Requirement: Network audio presets of the generation
`SpecGeneration::network_presets` SHALL give 36 for the specs of 2014 to 2016 of both brands, 56 for
the older and unknown generations, and `None` for the current generation, whose specs have no preset
commands.

#### Scenario: A receiver of 2015
- **WHEN** the caller asks `network_presets` for `SpecGeneration::Denon2015`
- **THEN** it gets 36

### Requirement: Setting status tells what blocks a setting now
`Avr::setting_status` (feature `http`) SHALL tell for a group of settings, from the state and
without sending, if it is `Available`, `Blocked` with the `Blocker`, `Unsupported` or `Unknown`. The
rules SHALL be those of `BLOCK_RULES`.

#### Scenario: Tone control under a Dirac filter
- **GIVEN** the state shows Dirac filter slot 1 selected
- **WHEN** the caller asks `setting_status(Feature::ToneControl)`
- **THEN** it gets `Blocked(Blocker::DiracFilter)`

### Requirement: The order of the setting status rules
Unless the requirement "Unsupported setting groups" decides the status, in `Avr::setting_status`
(feature `http`) a rule that blocks SHALL win; when several rules block, the first in `BLOCK_RULES`
SHALL be given. If no rule blocks, a rule whose deciding value the state lacks SHALL make the status
`Unknown`, except the Dirac rule on a receiver without Dirac Live.

#### Scenario: The values are not known yet
- **GIVEN** a receiver with Dirac Live whose state has no Dirac filter yet
- **WHEN** the caller asks `setting_status(Feature::Audyssey)`
- **THEN** it gets `Unknown`

### Requirement: Unsupported setting groups
`Avr::setting_status` (feature `http`) SHALL give `Unsupported` for `Feature::Dirac` on a receiver
without Dirac Live, for `Feature::Auro` when the receiver does not offer the Auro-Matic preset, and
for `Feature::TactileChannel` when it does not offer the tactile channel or the tactile transducer.
For a receiver with Dirac Live, `Feature::Dirac` SHALL be `Available`.

#### Scenario: Auro on a receiver without Auro
- **GIVEN** a receiver that does not offer the Auro-Matic preset
- **WHEN** the caller asks `setting_status(Feature::Auro)`
- **THEN** it gets `Unsupported`

### Requirement: CommApiVers is given as a number
`Info::comm_api_number` (feature `http`) and `DeviceInfo::comm_api_number` SHALL give `CommApiVers`
as a number: the text without the spaces around it, read as a decimal number up to 65535. They
SHALL give none when the receiver sent no version, or the text is not such a number. The function
`comm_api_number` SHALL read a text by the same rule, and the spec generation SHALL come from the
same number.

#### Scenario: A current receiver
- **WHEN** `Deviceinfo.xml` gives `CommApiVers` `0301`
- **THEN** `comm_api_number` gives 301

#### Scenario: Spaces around the version
- **WHEN** the text is ` 300 `
- **THEN** `comm_api_number` gives 300

#### Scenario: A text that is not a number
- **WHEN** the text is `none`, `abc`, empty or `70000`
- **THEN** `comm_api_number` gives none and the generation is `SpecGeneration::Unknown`
