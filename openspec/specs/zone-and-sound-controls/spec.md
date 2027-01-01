# zone-and-sound-controls Specification

## Purpose

Gives a program typed setters for each zone, the sound settings, tone control, Audyssey and Dirac
Live, which check the value before it is sent and refuse what the receiver would ignore.

## Requirements

### Requirement: Setters return when the command is written
Each typed setter (feature `http`) SHALL send through `Avr::send`, which picks telnet or HTTP as the
commands-over-http capability says. It returns as that path returns, as the
telnet-queries-and-pacing requirement "telnet_send returns when the line is written" and the
commands-over-http requirement "An HTTP command returns when the receiver answered the request" say.
It SHALL not wait for the new value, which comes later as an event or a read.

#### Scenario: A volume command on telnet
- **GIVEN** an open telnet connection
- **WHEN** the caller calls `avr.zone(Zone::Main)?.set_volume_db(-30.0)`
- **THEN** the call returns when `MV50` is written, and the new volume comes later in `changes()`

### Requirement: Only the zones that the receiver has
`Avr::zone` (feature `http`) SHALL give `Error::NoSuchZone` for a zone that `Info::zones` does not
have, when the device information gives a zone count.

#### Scenario: Zone 3 on a receiver with two zones
- **GIVEN** the device information lists 2 zones
- **WHEN** the caller calls `avr.zone(Zone::Zone3)`
- **THEN** it gets `Error::NoSuchZone`

### Requirement: A zone setter for a setting the zone lacks is refused
A zone setter (feature `http`) for a setting that the zone does not have SHALL give
`Error::Unsupported`, and nothing SHALL be sent, except the sound mode setters, as the requirement
"Sound modes in the main zone only" says. A fixed volume mode for the main zone with a volume above
the highest volume that the receiver lists for it gives `Error::NumberOutOfRange` instead, because
the listed ranges come first, as the receiver-capabilities requirement "Setter checks come in a
fixed order" says.

#### Scenario: Bass of the main zone through the zone control
- **WHEN** the caller calls `avr.zone(Zone::Main)?.set_bass(level)`
- **THEN** the call gives `Error::Unsupported` and nothing is sent

### Requirement: Numbers are checked before they are sent
With feature `http`, a setter value outside its range SHALL give an error and send nothing, unless
an earlier check of the receiver-capabilities requirement "Setter checks come in a fixed order"
fails: a volume outside -80 to +18 dB `Error::VolumeOutOfRange`, a main zone tone level outside -6
to +6 dB `Error::ToneOutOfRange`, a containment level outside 1 to 7 `Error::ContainmentOutOfRange`,
a Dirac slot outside 1 to 3 `Error::DiracSlotOutOfRange`, and other numbers
`Error::NumberOutOfRange`.

#### Scenario: Quick select 7
- **WHEN** the caller calls `select_quick_select(7)`
- **THEN** the call gives `Error::NumberOutOfRange` and nothing is sent

### Requirement: Quick select by brand
`select_quick_select` and `store_quick_select` (feature `http`) SHALL send `QUICK` on a Denon
receiver and `SMART` on a Marantz receiver, after `MS`, `Z2` or `Z3` for the zone. A store SHALL add
` MEMORY`.

#### Scenario: Quick select 2 on a Marantz receiver
- **WHEN** the caller calls `avr.zone(Zone::Main)?.select_quick_select(2)` on a Marantz receiver
- **THEN** the line `MSSMART2` is written

### Requirement: Volumes in whole dB
With feature `http`, a volume for zone 2 or zone 3 is sent in whole dB, as the telnet-protocol
capability says. In every zone, a volume limit or a power on volume with a half step SHALL be
refused with `Error::NumberOutOfRange`, and so SHALL a fixed volume of zone 2 or zone 3.

#### Scenario: A volume limit with a half step
- **WHEN** the caller calls `set_volume_limit` with -40.5 dB
- **THEN** the call gives `Error::NumberOutOfRange` and nothing is sent

#### Scenario: A half step in zone 2
- **WHEN** the caller sets the zone 2 volume to -40.5 dB
- **THEN** the line `Z240` is written, which is -40 dB

### Requirement: Source selection
`select_source` (feature `http`) SHALL send the telnet name of the source, or the text of a
`Source::Other`. It SHALL give `Error::InvalidCommand`, with nothing sent, for a source without a
telnet name. A source whose select text is `SOURCE`, such as `Source::MainSource`, in the main zone
and a `Source::Other` whose text is empty or has a control character give the same error, as the
telnet-protocol capability says.

#### Scenario: SOURCE in the main zone
- **WHEN** the caller selects `Source::MainSource` in the main zone
- **THEN** the call gives `Error::InvalidCommand` and nothing is sent

#### Scenario: SOURCE in zone 2
- **WHEN** the caller selects `Source::MainSource` in zone 2
- **THEN** the line `Z2SOURCE` is written

### Requirement: Sound modes in the main zone only
The sound mode setters (feature `http`) SHALL give `Error::NoSoundMode` for zone 2 and zone 3.

#### Scenario: A sound mode in zone 2
- **WHEN** the caller calls `avr.zone(Zone::Zone2)?.select_sound_mode("MOVIE")`
- **THEN** the call gives `Error::NoSoundMode` and nothing is sent

### Requirement: Sound mode names and codes are checked
`select_sound_mode` (feature `http`) SHALL send the name as it is; a name that is empty or has a
control character gives `Error::InvalidCommand`, as the telnet-protocol capability says.
`select_sound_mode_entry` and `select_sound_mode_group` SHALL send the code of the mode or group,
and SHALL give `Error::UnknownSoundMode` for a mode without a code and for All Zone Stereo.

#### Scenario: A group
- **WHEN** the caller calls `select_sound_mode_group(SoundModeGroup::Movie)` in the main zone
- **THEN** the line `MSMOVIE` is written

### Requirement: The group of a known sound mode text
`SoundModeGroup::from_raw` SHALL give the group of a known raw mode text, and
`SoundModeGroup::from_list_name` the group of a name of the sound mode list, both in any case and
spacing.

#### Scenario: A list name in other case
- **WHEN** the caller calls `from_list_name("dolby  surround")`
- **THEN** it gets `SoundModeGroup::DolbyDigital`

### Requirement: The group of an unknown sound mode text is guessed
`SoundModeGroup::guess_from_raw` SHALL guess the group of an unknown mode text from its words, in
any case: a text with `DTS` is DTS Surround, then `DOLBY` is Dolby Digital, then `NEURAL` or
`VIRTUAL:X` is DTS Surround, then `MUSIC` is Music, `AURO` is Auro-3D, and `MOVIE` or `CINEMA` is
Movie.

#### Scenario: Neural:X
- **WHEN** the caller calls `guess_from_raw("NEURAL:X")`
- **THEN** it gets `SoundModeGroup::DtsSurround`

### Requirement: Remote keys by brand
`press` (feature `http`) SHALL give `Error::Unsupported` for a key that the brand or zone lacks.
`press_denon_code` SHALL give `Error::NumberOutOfRange` above 4 digits and `Error::Unsupported` on
Marantz. `press_marantz_code` SHALL give `Error::InvalidCommand` for text that is empty, not only
digits or too long for one line, and `Error::Unsupported` on Denon. Both SHALL check the brand
first. The receiver-capabilities requirement "Setter checks come in a fixed order" puts these checks
last.

#### Scenario: A Denon key on a Marantz receiver
- **WHEN** the caller calls `press_denon_code(945)` on a Marantz receiver
- **THEN** the call gives `Error::Unsupported` and nothing is sent

#### Scenario: A Marantz key code that is too long
- **WHEN** the caller calls `press_marantz_code` with 130 digits on a Marantz receiver
- **THEN** the call gives `Error::InvalidCommand` and nothing is sent

### Requirement: A bass or treble change turns tone control on first
With feature `http`, a bass or treble change of the main zone SHALL first turn tone control on when
the state does not show it on.

#### Scenario: Bass with tone control off
- **GIVEN** the state shows no Dirac filter and tone control off
- **WHEN** the caller calls `avr.tone().set_bass_db(3)`
- **THEN** the line `PSTONE CTRL ON` is written, and then the bass line

### Requirement: Tone control and Dirac Live
With feature `http`, turning tone control on SHALL give `Error::ToneControlBlocked`, with nothing
sent, while the state shows a Dirac Live filter. Turning it off SHALL always be sent.

#### Scenario: Bass while a Dirac filter is on
- **GIVEN** the state shows Dirac filter slot 2 and tone control off
- **WHEN** the caller calls `avr.tone().set_bass_db(3)`
- **THEN** the call gives `Error::ToneControlBlocked` and nothing is sent

### Requirement: Audyssey and Dirac Live
With feature `http`, each Audyssey setter except MultEQ SHALL give `Error::AudysseyBlockedByDirac`,
with nothing sent, while the state shows a Dirac Live filter, unless its own check of the value
fails first, as the receiver-capabilities requirement "Setter checks come in a fixed order" says.
When the state does not know the Dirac filter, this check SHALL let the command pass.

#### Scenario: Dynamic EQ under a Dirac filter
- **GIVEN** the state shows Dirac filter slot 1
- **WHEN** the caller calls `avr.audyssey().set_dynamic_eq(true)`
- **THEN** the call gives `Error::AudysseyBlockedByDirac` and nothing is sent

#### Scenario: Dynamic EQ before the state is known
- **GIVEN** a state without a Dirac filter value
- **WHEN** the caller calls `avr.audyssey().set_dynamic_eq(true)`
- **THEN** the line `PSDYNEQ ON` is written

### Requirement: The reference level offset needs Dynamic EQ
With feature `http`, the reference level offset setter SHALL give `Error::DynamicEqOff`, with
nothing sent, while the state shows Dynamic EQ off and does not show a Dirac Live filter. A Dirac
filter gives `Error::AudysseyBlockedByDirac`, as the requirement "Audyssey and Dirac Live" says.
When the state does not know Dynamic EQ, this check SHALL let the command pass.

#### Scenario: Reference level offset with Dynamic EQ off
- **GIVEN** the state shows no Dirac filter and Dynamic EQ off
- **WHEN** the caller sets the reference level offset
- **THEN** the call gives `Error::DynamicEqOff` and nothing is sent

### Requirement: Dirac Live control
`Avr::dirac` (feature `http`) SHALL give `Error::DiracNotSupported` for a receiver whose device
information does not list Dirac Live.

#### Scenario: A receiver without Dirac Live
- **WHEN** the caller calls `avr.dirac()` on a receiver whose device information does not list Dirac
  Live
- **THEN** it gets `Error::DiracNotSupported`

### Requirement: A Dirac slot is selected by its filter name
`select_slot_by_name` (feature `http`) SHALL pick the first slot with that filter name in any case,
skip slots without a filter, and give `Error::UnknownDiracSlot` when no slot has it.

#### Scenario: An unknown slot name
- **GIVEN** no slot has the filter name `Party`
- **WHEN** the caller calls `select_slot_by_name("Party")`
- **THEN** the call gives `Error::UnknownDiracSlot` and nothing is sent

#### Scenario: A name in other case
- **GIVEN** slot 2 has the filter name `Movie`
- **WHEN** the caller calls `select_slot_by_name("movie")`
- **THEN** the line that selects slot 2 is written

### Requirement: Auro settings need an Auro sound mode
With feature `http`, the setters of the Auro-3D mode and the Auro-Matic preset and strength SHALL
give `Error::AuroBlockedBySoundMode`, with nothing sent, when the state shows a known sound mode
other than Auro-3D and Auro 2D Surround. A receiver that does not offer the Auro-Matic preset SHALL
not be checked. This check comes before the range checks, as the receiver-capabilities requirement
"Setter checks come in a fixed order" says.

#### Scenario: Auro preset in a Dolby mode
- **GIVEN** a receiver that offers the Auro-Matic preset
- **AND** the state shows the sound mode `DOLBY SURROUND`
- **WHEN** the caller sets the Auro-Matic preset
- **THEN** the call gives `Error::AuroBlockedBySoundMode` and nothing is sent

### Requirement: Steps are always sent
With feature `http`, a step up or down SHALL be sent also when the state shows the value at its
limit, because the state changes only when the receiver reports.

#### Scenario: Bass up at the top
- **GIVEN** the state shows tone control on and the main zone bass at +6 dB
- **WHEN** the caller calls `avr.tone().bass_up()`
- **THEN** the step line is written

### Requirement: Channel levels are sent with no block check
With feature `http`, the setters of the speaker channel levels and of the tactile transducer channel
SHALL be sent with no block check. The receiver ignores the speaker channel levels while a Dirac ART
filter is active, the tactile channel level while the channel or the transducer is off, and the
tactile channel switch while the transducer is off. `Feature::TactileChannel` tells the caller about
the transducer before it sends.

#### Scenario: The tactile channel while the transducer is off
- **GIVEN** the tactile transducer is off
- **WHEN** the caller calls `avr.sound().set_tactile_channel(true)`
- **THEN** the line is written and the call returns `Ok(())`

### Requirement: Commands in the form that the receiver reports
With feature `http`, a setter whose command has two forms SHALL use the form that the receiver
reported: M-DAX as `MID` or `MED`, the subwoofer on or off as `PSSWR` or `CVSW`, and center width as
`PSCEN` or `PSCEW`. When the receiver reported no form, the setter SHALL use the default form; for
center width it SHALL send both forms.

#### Scenario: A receiver that reports MED
- **GIVEN** the receiver reported `PSMDAX MED`
- **WHEN** the caller sets M-DAX to medium
- **THEN** the line `PSMDAX MED` is written

### Requirement: Toggles from the state
`Avr::toggle` (feature `http`) SHALL send the other value of a setting, from the state, and return
the command. It SHALL give, in this order, `Error::NoSuchZone` for a missing zone,
`Error::AudysseyBlockedByDirac` for an Audyssey toggle under a Dirac filter, and
`Error::ToggleStateUnknown` when the state lacks the value (never for the setup menu).
`Avr::toggle_from` SHALL do the same with a caller's copy of the state.

#### Scenario: Power toggle without a known power
- **GIVEN** a state without a power value for zone 2 on a receiver that has zone 2
- **WHEN** the caller calls `avr.toggle(Toggle::Power(Zone::Zone2))`
- **THEN** the call gives `Error::ToggleStateUnknown` and nothing is sent

### Requirement: Raw commands are not checked for blocks
`Avr::send` (feature `http`) SHALL not check the zones of `Info::zones`, `Info::absent` or the block
rules, so it is the way to send a command that a typed setter refuses. The checks that it does make
are in the commands-over-http capability.

#### Scenario: A tone command under a Dirac filter
- **GIVEN** the state shows a Dirac filter
- **WHEN** the caller calls `avr.send(Zone::Main, Command::ToneControl(true))`
- **THEN** the line `PSTONE CTRL ON` is written

### Requirement: A reported sound mode finds its list entry by name
`SoundModeList::entry_named` SHALL give the first entry of the sound mode list whose name has the
same words as the given text, without ASCII case and extra white space, and `None` if no name has
the same words. When no name has the same words, it SHALL NOT fall back to an entry of the same
group. `SoundModeList::entry_for` SHALL give the same entry when `entry_named` gives one.

#### Scenario: A reported mode in capitals
- **GIVEN** the sound mode list has the entry `Dolby Atmos`
- **WHEN** the caller calls `entry_named("DOLBY ATMOS")`
- **THEN** it gets the entry `Dolby Atmos`

#### Scenario: A mode that only its group finds
- **GIVEN** the sound mode list has the entry `Multi Ch Stereo` and no other entry
- **WHEN** the caller calls `entry_named("MCH STEREO")`
- **THEN** it gets `None`, and `entry_for("MCH STEREO")` gives the entry `Multi Ch Stereo`

### Requirement: A reported sound mode has a list name before the list arrives
`SoundModeList::name_for` SHALL give the name of the first list entry with the same words as the
given text, in any case and spacing. Otherwise, for a name of a built-in table of proven pairs,
it SHALL give the first list entry with the words of that name, and else that name unless a list
entry that stands for its group has the group of that name. A name that does not stand for its
group, or one without a group, is never blocked. Otherwise it SHALL give `None`.

#### Scenario: Before the list arrives
- **GIVEN** the sound mode list is empty
- **WHEN** the caller calls `name_for("STEREO")`
- **THEN** it gets `Stereo`

#### Scenario: A pair with other words
- **GIVEN** the sound mode list is empty
- **WHEN** the caller calls `name_for("MCH STEREO")`
- **THEN** it gets `Multi Ch Stereo`

#### Scenario: The list wins
- **GIVEN** the sound mode list has the entry `STEREO`
- **WHEN** the caller calls `name_for("stereo")`
- **THEN** it gets `STEREO`

#### Scenario: The list of another input
- **GIVEN** the sound mode list has the entries `Stereo` and `Dolby Atmos`, and no entry of the
  multichannel input group
- **WHEN** the caller calls `name_for("MULTI CH IN")`
- **THEN** it gets `Multi Ch In`

#### Scenario: Another mode of the same reported group
- **GIVEN** the sound mode list has the entries `Stereo` and `Dolby Surround`
- **WHEN** the caller calls `name_for("DOLBY ATMOS")`
- **THEN** it gets `Dolby Atmos`

#### Scenario: An entry of the group in other words
- **GIVEN** the sound mode list has the entry `Multi Channel Stereo` and no entry `Multi Ch Stereo`
- **WHEN** the caller calls `name_for("MCH STEREO")`
- **THEN** it gets `None`

#### Scenario: A mode that the table does not know
- **GIVEN** the sound mode list is empty
- **WHEN** the caller calls `name_for("DOLBY AUDIO-DSUR")`
- **THEN** it gets `None`

### Requirement: The list entry Dolby Atmos has a code
`SoundModeGroup::from_list_name` SHALL give `SoundModeGroup::DolbyDigital` for the list name
`Dolby Atmos`, in any case and spacing, and `SoundModeEntry::code` SHALL give `DOLBY DIGITAL` for
an entry with that name.

#### Scenario: Select the entry Dolby Atmos
- **GIVEN** the sound mode list has the entry `Dolby Atmos` in the Movie group
- **WHEN** the caller calls `select_sound_mode_entry` with that entry in the main zone
- **THEN** the line `MSDOLBY DIGITAL` is written

### Requirement: Dolby Atmos is found and finds only by its words
When `SoundModeList::entry_named` gives no entry, `SoundModeList::entry_for` SHALL give the first
entry whose list name stands for every mode of the group of the reported mode. An entry with the
list name `Dolby Atmos` SHALL NOT stand for its group. For a reported mode whose built-in list
name is `Dolby Atmos`, `entry_for` SHALL give no entry of its group.

#### Scenario: A reported Dolby Surround and an old Atmos list
- **GIVEN** the sound mode list has the entries `Stereo` and `Dolby Atmos`
- **WHEN** the caller calls `entry_for("DOLBY AUDIO - DOLBY SURROUND")`
- **THEN** it gets `None`

#### Scenario: Dolby Atmos before Dolby Surround
- **GIVEN** the sound mode list has the entries `Dolby Atmos` and `Dolby Surround`, in this order
- **WHEN** the caller calls `entry_for("DOLBY AUDIO - DOLBY SURROUND")`
- **THEN** it gets the entry `Dolby Surround`

#### Scenario: A reported Dolby Atmos and an old Dolby Surround list
- **GIVEN** the sound mode list has the entries `Stereo` and `Dolby Surround`
- **WHEN** the caller calls `entry_for("DOLBY ATMOS")`
- **THEN** it gets `None`
