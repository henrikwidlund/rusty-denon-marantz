# telnet-protocol Specification

## Purpose

Defines the telnet lines of the receivers as the library reads and writes them: how bytes become
lines and events, how commands and queries are written, and which queries exist, in which groups
and with which form of answer. No IO: a program can use these rules with its own connection.

## Requirements

### Requirement: Received bytes are split into lines at each carriage return
The telnet decoder SHALL split received bytes into lines at each carriage return (CR), without the
CR. A line that comes in several reads SHALL be joined. A line that is not valid UTF-8 SHALL be
kept, with each invalid part replaced by U+FFFD. A line of more than 8192 bytes SHALL be dropped,
also when its CR comes in the same read, and the lines after its CR SHALL be read as usual. Empty
lines SHALL be given as empty lines.

#### Scenario: A line split over two reads
- **WHEN** the receiver sends `PW`, then `ON\rMV`, then `43\r`
- **THEN** the decoder gives the lines `PWON` and `MV43`

#### Scenario: A byte that is not UTF-8
- **WHEN** a line `NSE1Bj<0xF6>rk` ends with CR
- **THEN** the decoder gives `NSE1Bj\u{FFFD}rk` and reads the next line as usual

#### Scenario: A line that is too long
- **WHEN** more than 8192 bytes come without a CR, then a CR and `PWON\r`
- **THEN** the long line is dropped and the decoder gives `PWON`

### Requirement: A line is split into zone, event and parameter
A line SHALL be parsed into a zone (main, zone 2, zone 3 or all), an event code and the text after
it. The longest known event code SHALL win, so `NSE1` is the `NSE` event. Lines shorter than 3
bytes, lines without a known code, `MVMAX` lines and the `END` lines of the `SYSDV`, `SSSDV` and
`SYHDMIDIAG` lists SHALL give no event.

#### Scenario: A line without an event
- **WHEN** the line `MVMAX 98` is parsed
- **THEN** it gives no event

### Requirement: The text of a zone 2 or zone 3 line decides its event
A zone 2 or zone 3 line SHALL become a source event when its text is a source, a volume event when
it is only digits, the event of its text when the text starts with a known code, and else a zone
event with the text.

#### Scenario: Zone 2 lines
- **WHEN** the lines `Z2CD`, `Z243` and `Z2MUON` are parsed
- **THEN** they give a zone 2 source event `CD`, a zone 2 volume event `43` and a zone 2 mute event
  `ON`

#### Scenario: Zone text with no known code
- **WHEN** the line `Z2ON` is parsed
- **THEN** it gives the zone 2 event `Z2` with the text `ON`

### Requirement: Each command is one line of at most 135 bytes
`Command::write_line` SHALL write a command as one line that ends with one CR and has at most 135
bytes with the CR, the limit of the protocol specs. Text from the caller (a raw command, a sound
mode name, a source name) that is empty or has a control character, and a line that would be longer,
SHALL be refused before anything is written. The `Avr` gives this as `Error::InvalidCommand`.

#### Scenario: A raw command with a line break
- **WHEN** a caller sends `Command::Raw("PWON\rMV80")`
- **THEN** the command is refused as an invalid command and no line is written

#### Scenario: The longest line
- **WHEN** a raw command has 134 bytes of text
- **THEN** the line is written with its CR as 135 bytes

### Requirement: Zone commands use the prefix of the zone
A command that depends on the zone SHALL use its own text for the main zone, and `Z2` or `Z3` for
zone 2 and zone 3.

#### Scenario: Power on in each zone
- **WHEN** `Command::PowerOn` is written for the main zone, zone 2 and zone 3
- **THEN** the lines are `ZMON`, `Z2ON` and `Z3ON`

### Requirement: The select of the main zone never writes SOURCE
The select of the main zone SHALL never write the source `SOURCE`: it is refused with the error
`NoTelnetSource`, which the `Avr` gives as `Error::InvalidCommand`.

#### Scenario: SOURCE in the main zone
- **WHEN** a caller selects the source `SOURCE` in the main zone
- **THEN** the command is refused with `NoTelnetSource` and no line is written

### Requirement: The volume has half dB steps in the main zone and whole dB in zones 2 and 3
A volume SHALL be written as its value above -80 dB: two digits for a whole dB, and three digits
that end with `5` for a half step. For zone 2 and zone 3 a half step SHALL be raised to the next
whole dB, because the receivers ignore half steps there.

#### Scenario: A half step in the main zone
- **WHEN** the main zone volume is set to -36.5 dB
- **THEN** the line is `MV435`

#### Scenario: A half step in zone 2
- **WHEN** the zone 2 volume is set to -36.5 dB
- **THEN** the line is `Z244`, which is -36.0 dB

### Requirement: Each value has one query text for each brand that has it
Each value of `Query` SHALL have one query text for Denon, one for Marantz, or one for both, as the
protocol specs of the brand list them. `Query::text` SHALL give `None` for a brand without a query
for the value.

#### Scenario: The quick select of each brand
- **WHEN** a caller asks the text of `Query::QuickSelect` for Denon and for Marantz
- **THEN** the texts are `MSQUICK ?` and `MSSMART ?`

### Requirement: A query text gives its value
`query_for_text` SHALL give the value of a query text of either brand, and `None` for a text that is
not in the lists.

#### Scenario: A known text
- **WHEN** a caller asks `query_for_text("MSSMART ?")`
- **THEN** the result is `Some(Query::QuickSelect)`

#### Scenario: An unknown text
- **WHEN** a caller asks `query_for_text("XYZ?")`
- **THEN** the result is `None`

### Requirement: The friendly name query has a space before its question mark
The query of the friendly name SHALL be written as `NSFRN ?`, with a space. The form without the
space can break HEOS on a receiver, so the library SHALL never send it by itself. `Ask::Raw` and
`Command::Raw` send the text as given.

#### Scenario: The friendly name is asked
- **WHEN** the connection asks for the friendly name
- **THEN** the line is `NSFRN ?` followed by CR

### Requirement: Queries are in ten groups with a default order
Each query of the query table (each query text of a `Query` value) SHALL belong to one `QueryGroup`.
`QueryGroup::DEFAULT_ORDER` SHALL list all ten groups, the most important first: `Core`, `Names`,
`Toggles`, `Signal`, `Device`, `Sound`, `Zones`, `Picture`, `Speakers`, `Older`.
`QueryGroup::START_ORDER` SHALL be the first four. The queries of chosen groups SHALL come in the
order of the groups, and a group that is listed twice SHALL count once.

#### Scenario: A group listed twice
- **WHEN** a caller asks the queries of the groups `Signal`, `Core`, `Signal`
- **THEN** the result has the `Signal` queries, then the `Core` queries, each once

### Requirement: The extended colorimetry is the last signal query
The `Signal` group SHALL end with `SSINFSIGECI ?`, after the video queries, so that its answer comes
after theirs.

#### Scenario: The order of the signal group
- **WHEN** a caller lists the queries of the `Signal` group
- **THEN** `SSINFSIGRES ?` comes before `SSINFSIGECI ?`, and `SSINFSIGECI ?` is the last one

### Requirement: The signal group splits into parts
`signal_queries` SHALL split the `Signal` group into its parts (`SignalPart`): video, channels,
audio information, values that only telnet gives, and the extended colorimetry. Each query of the
group SHALL be in one part.

#### Scenario: The channel part
- **WHEN** a caller lists `signal_queries` for `SignalPart::Channels`
- **THEN** the result is `OPINFASP ?` and `OPINFINS ?`

### Requirement: Only proven lists end with an END line
`is_list_query` SHALL be true only for the queries whose answer is a list that ends with an `END`
line seen on a receiver or listed in a spec: `OPSMLALL ?`, `OPDLS ?`, `SSFUN ?`, `SSSOD ?`,
`SSTTR ?`, `SSCFR ?`, `SSAEQLRS ?`, `SSLEV ?`, `SSQSNZMA ?` and `CV?`. `Z2CV?` and `Z3CV?` SHALL not
count as lists.

#### Scenario: Zone 2 channel levels
- **WHEN** a caller asks `is_list_query("Z2CV?")`
- **THEN** the result is false

### Requirement: The END line of a list is found
`is_list_end` SHALL be true for the `END` line of a list query, with spaces around `END` ignored.

#### Scenario: The end of the channel levels
- **WHEN** a caller asks `is_list_end("CV?", "CVEND")`
- **THEN** the result is true

### Requirement: A line answers the query with the longest matching text
`answered_query` SHALL give the query that a line answers: the candidate whose text without `?` and
the space before it is the longest start of the line. It SHALL give `None` when a known query that
is not a candidate matches the line with a longer text. A picture mode line such as `PVSTD` SHALL
answer `PV?`.

#### Scenario: The quick select line
- **WHEN** the line `MSQUICK0` is checked against the candidates `MS?` and `MSQUICK ?`
- **THEN** it answers `MSQUICK ?`

#### Scenario: A longer known query
- **WHEN** the line `MSQUICK0` of a Denon receiver is checked against the candidate `MS?` alone
- **THEN** it answers no candidate

### Requirement: The shape of an answer is known for each query
`answer_shape` SHALL tell how a query is answered: one line (`Single`), a list with an `END` line
(`List`), one line for each channel without an end line (`PerChannel`), or an on or off line and a
value (`OnOffAndValue`). An unknown text SHALL give `Single`.

#### Scenario: Zone 2 channel levels
- **WHEN** a caller asks `answer_shape("Z2CV?")`
- **THEN** the result is `AnswerShape::PerChannel`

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
