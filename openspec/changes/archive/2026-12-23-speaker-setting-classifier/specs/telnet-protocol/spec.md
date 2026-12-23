## ADDED Requirements

### Requirement: A command line tells if it changes a speaker setting
`changes_speaker_setting` SHALL be true for a line that starts with `CV`, `PSSWL`, `PSCLV`,
`PSFH:`, `PSSB:`, `PSBSC` or `PSDIL`, and for `PSSWR` when `OFF` comes next. It SHALL be false for a
line that starts with `CVTTR`, for `CVSW ON`, and for a query: the start, for `CV` at most three
letters, at most one digit, then `?` as the last byte. `CVZRL` SHALL always count. ASCII white
space and the case of letters SHALL NOT count. An unknown text after the start SHALL count.

#### Scenario: A channel level step in lower case
- **WHEN** the line is ` cvfl up`
- **THEN** `changes_speaker_setting` is true

#### Scenario: A query of a subwoofer level
- **WHEN** the line is `PSSWL2 ?`
- **THEN** `changes_speaker_setting` is false

#### Scenario: A value in front of the question mark
- **WHEN** the line is `CVFL 50?`
- **THEN** `changes_speaker_setting` is true

#### Scenario: The subwoofers on and off
- **WHEN** the lines are `PSSWR ON`, `PSSWR OFF`, `CVSW ON` and `CVSW OFF`
- **THEN** `changes_speaker_setting` is false, true, false and true

#### Scenario: The tactile transducer channel
- **WHEN** the line is `CVTTR 50`
- **THEN** `changes_speaker_setting` is false

#### Scenario: A channel level of zone 2
- **WHEN** the line is `Z2CVFL UP`
- **THEN** `changes_speaker_setting` is false

### Requirement: A command line tells if it selects a speaker preset
`selects_speaker_preset` SHALL be true for a line that starts with `SPPR`, unless the rest is
exactly `?`. ASCII white space and the case of letters SHALL NOT count. An unknown value, a line
with no value, and a value with a `?` after it SHALL count.

#### Scenario: A preset
- **WHEN** the line is ` sppr 2 `
- **THEN** `selects_speaker_preset` is true

#### Scenario: The preset query
- **WHEN** the line is `SPPR ?`
- **THEN** `selects_speaker_preset` is false

#### Scenario: A question mark after the value
- **WHEN** the line is `SPPR 2?`
- **THEN** `selects_speaker_preset` is true

### Requirement: A command line tells if it selects a Dirac Live filter slot
`selects_dirac_slot` SHALL be true for a line that starts with `PSDIRAC`, unless the rest is
exactly `OFF` or exactly `?`. ASCII white space and the case of letters SHALL NOT count. An
unknown value, and a line with no value, SHALL count.

#### Scenario: A slot
- **WHEN** the line is `PSDIRAC 2`
- **THEN** `selects_dirac_slot` is true

#### Scenario: The filter off and the query
- **WHEN** the lines are `psdirac off` and `PSDIRAC ?`
- **THEN** `selects_dirac_slot` is false for both

#### Scenario: A value that is not known
- **WHEN** the line is `PSDIRAC 4`
- **THEN** `selects_dirac_slot` is true

### Requirement: A typed command gives the same answers as its line
`Command::changes_speaker_setting`, `Command::selects_speaker_preset` and
`Command::selects_dirac_slot` SHALL give the answer of the function with the same name for the
line that the command writes, for each brand and each zone. They SHALL write no text. For
`Command::Raw` they SHALL give the answer for its text. A command that writes no line, for
example with a value out of range, SHALL give the answer of its kind.

#### Scenario: The subwoofer in the channel form
- **WHEN** the command is `Command::SetSoundSetting(SoundSettingValue::SubwooferCv(false))`
- **THEN** `changes_speaker_setting` is true, as for the line `CVSW OFF`

#### Scenario: The Dirac filter off
- **WHEN** the command is `Command::SetDiracFilter(DiracFilter::Off)`
- **THEN** `selects_dirac_slot` is false

#### Scenario: A raw command
- **WHEN** the command is `Command::Raw("sppr 1")`
- **THEN** `selects_speaker_preset` is true
