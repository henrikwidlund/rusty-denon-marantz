## ADDED Requirements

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

## MODIFIED Requirements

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
