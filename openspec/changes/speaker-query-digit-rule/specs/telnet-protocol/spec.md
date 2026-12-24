## MODIFIED Requirements

### Requirement: A command line tells if it changes a speaker setting
`changes_speaker_setting` SHALL be true for a line that starts with `CV`, `PSSWL`, `PSCLV`,
`PSFH:`, `PSSB:`, `PSBSC` or `PSDIL`, and for `PSSWR` when `OFF` comes next. It SHALL be false for a
line that starts with `CVTTR`, for `CVSW ON`, and for a query: the start, after `CV` a channel
code or nothing, after `PSSWL` a subwoofer digit or nothing, then `?`. `CVZRL` SHALL always count.
ASCII white space and the case of letters SHALL NOT count. Other text SHALL count.

#### Scenario: A channel level step in lower case
- **WHEN** the line is ` cvfl up`
- **THEN** `changes_speaker_setting` is true

#### Scenario: A query of a subwoofer level
- **WHEN** the line is `PSSWL2 ?`
- **THEN** `changes_speaker_setting` is false

#### Scenario: A value in front of the question mark
- **WHEN** the line is `CVFL 50?`
- **THEN** `changes_speaker_setting` is true

#### Scenario: One digit in front of the question mark
- **WHEN** the lines are `PSBSC 8?`, `PSDIL 5?`, `PSCLV 5?`, `PSFH:1?`, `CVFL 5?` and `CV1?`
- **THEN** `changes_speaker_setting` is true for each

#### Scenario: A step in front of the question mark
- **WHEN** the line is `CVC UP?`
- **THEN** `changes_speaker_setting` is true

#### Scenario: A name that the library does not know
- **WHEN** the lines are `CVXX ?`, `PSSWL 5?`, `PSSWL1?` and `CVSW 0?`
- **THEN** `changes_speaker_setting` is true for each

#### Scenario: The query of a channel
- **WHEN** the lines are `CV?`, `CVFL ?`, `CVSBL ?` and `CVSW2 ?`
- **THEN** `changes_speaker_setting` is false for each

#### Scenario: A digit of a subwoofer name after white space
- **WHEN** the lines are `PSSWL 2?` and `CVSW 2?`
- **THEN** `changes_speaker_setting` is false for both, as for `PSSWL2 ?` and `CVSW2 ?`

#### Scenario: The subwoofers on and off
- **WHEN** the lines are `PSSWR ON`, `PSSWR OFF`, `CVSW ON` and `CVSW OFF`
- **THEN** `changes_speaker_setting` is false, true, false and true

#### Scenario: The tactile transducer channel
- **WHEN** the line is `CVTTR 50`
- **THEN** `changes_speaker_setting` is false

#### Scenario: A channel level of zone 2
- **WHEN** the line is `Z2CVFL UP`
- **THEN** `changes_speaker_setting` is false

## ADDED Requirements

### Requirement: A command line tells if it turns the main zone on
`turns_main_zone_on` SHALL be true for a line that starts with `PWON` or `ZMON`. ASCII white
space and the case of letters SHALL NOT count. An unknown text after the start SHALL count.
`Command::turns_main_zone_on` SHALL give the same answer for the line that the command writes
for the given zone and SHALL write no text. For `Command::Raw` it SHALL give the answer for its
text.

#### Scenario: Power on with white space
- **WHEN** the lines are `PWON` and ` zm on `
- **THEN** `turns_main_zone_on` is true for both

#### Scenario: Power off, queries and other zones
- **WHEN** the lines are `ZMOFF`, `PWSTANDBY`, `ZM?`, `Z2ON` and `ZMFAVORITE1`
- **THEN** `turns_main_zone_on` is false for each

#### Scenario: The typed power on in zone 2
- **WHEN** the command is `Command::PowerOn` and the zone is `Zone::Zone2`
- **THEN** `turns_main_zone_on` is false, as for the line `Z2ON`

### Requirement: A command line tells if it selects the source of the main zone
`selects_main_source` SHALL be true for a line that starts with `SI`, unless the rest is exactly
`?`. ASCII white space and the case of letters SHALL NOT count. An unknown source, a line with
no source, and a source with a `?` after it SHALL count.

#### Scenario: A source select
- **WHEN** the lines are `SITV` and ` si sat/cbl `
- **THEN** `selects_main_source` is true for both

#### Scenario: The source query and the other zones
- **WHEN** the lines are `SI?`, `Z2TV` and `Z3CD`
- **THEN** `selects_main_source` is false for each

### Requirement: A typed command tells if it selects the source of the main zone
`Command::selects_main_source` SHALL give the answer of `selects_main_source` for the line that
the command writes for the given zone and SHALL write no text. For `Command::Raw` it SHALL give
the answer for its text. A `Command::SelectSource` that writes no line SHALL count for the main
zone.

#### Scenario: The typed source select in zone 2
- **WHEN** the command is `Command::SelectSource` and the zone is `Zone::Zone2`
- **THEN** `selects_main_source` is false

#### Scenario: A typed source select with the text of the query
- **WHEN** the command is `Command::SelectSource` with the source text `?` and the zone is
  `Zone::Main`
- **THEN** `selects_main_source` is false, as for the line `SI?`

#### Scenario: A source without a telnet name
- **WHEN** the command is `Command::SelectSource` with a source that writes no line and the zone
  is `Zone::Main`
- **THEN** `selects_main_source` is true
