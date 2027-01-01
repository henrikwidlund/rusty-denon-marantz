## ADDED Requirements

### Requirement: A reported sound mode has a list name before the list arrives
`SoundModeList::name_for` SHALL give the name of the first list entry with the same words as the
given text, without ASCII case and extra white space. Otherwise, when a built-in table of proven
pairs has a name for the same words, it SHALL give the name of the first list entry with the
words of that name, and else that name when no list entry has the sound mode group of that name;
a name without a group is never blocked. Otherwise it SHALL give `None`.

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
