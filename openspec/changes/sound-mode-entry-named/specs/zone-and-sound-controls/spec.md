## ADDED Requirements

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
