# telnet-queries-and-pacing Specification

## Purpose

Orders and paces what the telnet connection writes (feature `telnet`): commands of the caller
before the queries that fill the state, which queries are sent, how the answer to each written
query is found, and what the calls that wait for answers give.

## Requirements

### Requirement: Commands go before queries and keep a minimum interval
Lines from the caller SHALL be written before the queries that fill the state. A command SHALL be
written no sooner than `TelnetConfig::command_interval` (50 ms) after the last write. A query SHALL
be written no sooner than `TelnetConfig::query_interval` (50 ms) after the last write, and no sooner
than the background pause (`AvrBuilder::background_pause`, as the start capability says) after the
last command of the caller or the last keep-alive `PW?`.

#### Scenario: A command during the first queries
- **WHEN** a caller sends `MV50` while the connection still has queries to write
- **THEN** `MV50` is the next line written, and the next query follows at least 250 ms after it

#### Scenario: Spacing
- **WHEN** a caller sends three commands at once
- **THEN** the writes are at least 50 ms apart

### Requirement: A query waits until the answers of earlier queries pause
A query SHALL also wait until no answer line came for `TelnetConfig::query_quiet` (50 ms). Only a
line that answers a written query, and a line that belongs to such an answer and comes within 0.3 s
after it, SHALL count. Lines that answer no query of this connection, for example answers to other
clients, SHALL NOT hold a query back. The wait for quiet answers SHALL end at most 1 s after the
last write, or after the query began to wait if that is later.

#### Scenario: Another client asks many values
- **WHEN** the receiver sends many answers to the queries of another client
- **THEN** the queries of this connection keep their normal pace

### Requirement: telnet_send returns when the line is written
`Avr::telnet_send` SHALL return when the line is written; the answer comes as events. Without a
connection it fails at once, as the telnet-connection capability says. When the connection ends
while the line waits, it SHALL fail with `Error::NotConnected` and never write the line. It SHALL
fail with `Error::QueueFull` when 256 lines of callers already wait; a waiting keep-alive query
counts too. A line that may have been written in part SHALL give `Error::Network` with `sent` true.

#### Scenario: Too many commands
- **WHEN** 256 lines of callers wait and a caller sends one more
- **THEN** the call returns `Error::QueueFull`

#### Scenario: A dropped call
- **WHEN** a caller drops the future of `telnet_send` while its line waits
- **THEN** the line is still written

### Requirement: The connection asks the power and the configured groups after a connect
After a connect that the start did not give its own list, the connection SHALL ask the power of the
main zone first (`ZM?`, or `PW?` on a receiver with one zone), then the queries of
`TelnetConfig::query_groups` in their order. The default groups SHALL be `QueryGroup::START_ORDER`.

#### Scenario: Chosen groups
- **WHEN** `query_groups` is `[Signal, Core]` and telnet connects to a receiver with several zones
- **THEN** the receiver gets `ZM?`, then the `Signal` queries, then the `Core` queries

### Requirement: A left-out group is not asked
After a connect that the start did not give its own list, the connection SHALL NOT ask the queries
of a group that `TelnetConfig::query_groups` leaves out, unless a caller asks them, apart from the
queries that it asks by itself, as the requirement "Queries that the connection asks by itself are
not reported" lists, and the `CV?` that takes the place of an absent `PSSWR ?`, as the requirement
"The channel levels take the place of an absent subwoofer query" says.

#### Scenario: No speaker group
- **WHEN** `query_groups` is `[Core]` and telnet connects
- **THEN** the receiver gets no `SSSPC ?`, `SSCFR ?` or `SSAEQLRS ?`

### Requirement: Queries of values that the receiver does not offer are left out
The query lists of a connect (also the list of the start), a refresh, a group, a signal read and a
signal check SHALL leave out a value that `Info::offers` is false for, as the receiver-capabilities
requirement "Offers tells if the receiver may have a value" says.
`Ask::Query` and `Ask::Raw` SHALL be sent as given.

#### Scenario: A receiver with one zone
- **WHEN** the device information of a receiver lists one zone and telnet connects
- **THEN** no query of zone 2 or zone 3 is written

#### Scenario: An absent value asked by name
- **WHEN** `Info::absent` has a value and a caller asks it with `Ask::Query`
- **THEN** its query is written

### Requirement: The subwoofer is read from the channel levels when PSSWR gets no answer
When `PSSWR ?` counts as not answered, the receiver offers `CV?`, and the groups do not ask `CV?`,
the connection SHALL ask `CV?`: some receivers report the subwoofer there as `CVSW ON` or
`CVSW OFF`. It SHALL NOT ask it when `CV?` already waits for its write or its answer, or counts as
not answered at the same time.

#### Scenario: A silent subwoofer query
- **WHEN** the receiver does not answer `PSSWR ?`
- **THEN** the connection writes `CV?` once after the miss

### Requirement: The channel levels take the place of an absent subwoofer query
When `Info::absent` has the subwoofer value, `CV?` SHALL take the place of `PSSWR ?` in each list of
group queries, when the receiver offers `CV?` and the groups do not ask `CV?`.

#### Scenario: An absent subwoofer value
- **WHEN** `Info::absent` has the subwoofer value and the connection asks the group that has
  `PSSWR ?`
- **THEN** it writes `CV?` and not `PSSWR ?`

### Requirement: Repeated asks do not grow the queue
A query that already waits for its write SHALL NOT be added again, so repeated asks and group
refreshes do not grow the queue. The limit of 256 lines of `telnet_send` SHALL NOT apply to queries.

#### Scenario: The same group many times
- **WHEN** a caller asks the same group ten times before its queries are written
- **THEN** each query of the group is written once

### Requirement: Each written query is open until a line answers it
Each written query SHALL stay open until a line answers it, as `answered_query` finds it among the
open queries; a list query SHALL stay open until its `END` line. Since the receiver answers in
order, an answer SHALL pass the open queries written before its query. An answer to an older query
SHALL leave passed only the queries written before that older query. A line of a list SHALL NOT take
a pass away.

#### Scenario: A query without an answer before an answered one
- **WHEN** the connection writes `PSSWR ?` and then `MU?`, and the receiver answers only `MUOFF`
- **THEN** `PSSWR ?` is passed

#### Scenario: A list between later answers
- **WHEN** the receiver sends lines of the `OPSMLALL ?` list between its answers to later queries
- **THEN** the queries that were passed before stay passed

### Requirement: A query counts as not answered after answer_quiet
An open query SHALL count as not answered when `TelnetConfig::answer_quiet` (2 s) has passed since
its write and either it was passed at least 1 s ago (or `answer_quiet` ago if that is shorter), or
no line answered any query for `answer_quiet`.

#### Scenario: A receiver that never answers a query
- **WHEN** the receiver never answers `PSSWR ?` and answers the queries after it
- **THEN** `PSSWR ?` counts as not answered about 2 s after its write

### Requirement: A late answer removes the query from the open waits
An answer that comes after its query counted as not answered SHALL remove the query from the not
answered lists of the waits that have not ended.

#### Scenario: A late answer
- **WHEN** the answer to a query comes after it counted as not answered, before the wait ends
- **THEN** the wait does not report the query

### Requirement: telnet_sync waits for the answers to all queries
`Avr::telnet_sync` SHALL wait until no query waits for its write, each written query is answered or
counts as not answered, each list has its `END` line, and no answer line came for 0.3 s. It SHALL
give the queries that counted as not answered while it waited, each once. Without a connection it
fails at once, as the telnet-connection capability says. It SHALL fail with `Error::NotConnected`
when the connection ends first, and with a timeout error after `TelnetConfig::keep_alive`.

#### Scenario: All answered
- **WHEN** the receiver answers every query and ends every list
- **THEN** `telnet_sync` returns an empty list

#### Scenario: The connection ends
- **WHEN** the connection ends while `telnet_sync` waits
- **THEN** it returns `Error::NotConnected`

### Requirement: Queries that the connection asks by itself are not reported
A query that the connection adds by itself (after a signal hint, for a signal check, after a tuner
source line, the `CV?` after a subwoofer miss, the colorimetry after a signal change on telnet)
SHALL NOT be in a list of queries that were not answered, unless a caller also asked it. After
`telnet_refresh` or `telnet_refresh_wait`, such a query that still waits SHALL count as asked by the
caller. Its answer SHALL be handled as any other line, as the telnet-connection capability says.

#### Scenario: A silent check query
- **WHEN** a query of a signal check gets no answer while a caller waits in `telnet_sync`
- **THEN** the result of `telnet_sync` does not have it

### Requirement: A silent digital codec query is not reported
`DC?` that counts as not answered SHALL NOT be in the lists of `telnet_sync`, `telnet_ask_wait`,
`telnet_refresh_wait` and `Started::all_synced`, because many receivers that have the value do not
answer it. `AskWait::quiet_missed` SHALL have it. A `DC?` that is still open when the time limit
ends the wait of `telnet_ask_wait`, `telnet_refresh_wait` or `Started::all_synced` SHALL be given
as not answered.

#### Scenario: A silent DC?
- **WHEN** a caller waits for `DC?` with `telnet_ask_wait` and the receiver does not answer it
- **THEN** `unanswered` is empty, `quiet_missed` has `DC?` and `none_answered` is true

### Requirement: telnet_refresh asks for the whole state again
`Avr::telnet_refresh` SHALL ask the power query and the queries of `TelnetConfig::query_groups`
again. Answers that repeat the last value are given again, as the telnet-connection requirement
"Repeated signal values are not given again" says. It SHALL replace the queries that wait for their
write, except those that `telnet_ask_wait` or `telnet_refresh_wait` still waits for.

#### Scenario: A refresh
- **WHEN** a caller calls `telnet_refresh` and the video resolution has not changed
- **THEN** the receiver gets the power query and the group queries, and `telnet_events` gives the
  video resolution answer again

### Requirement: telnet_refresh_group asks one group
`Avr::telnet_refresh_group` SHALL ask the offered queries of one group, also of a group that
`TelnetConfig::query_groups` does not have.

#### Scenario: A group that is not configured
- **WHEN** a caller calls `telnet_refresh_group(QueryGroup::Sound)` and `Sound` is not in
  `query_groups`
- **THEN** the offered queries of `Sound` are written and their answers fill the state

### Requirement: telnet_ask asks exactly the given values
`Avr::telnet_ask` SHALL ask each entry: `Ask::Query` as the query of the brand, `Ask::Group` as the
offered queries of the group, `Ask::Raw` as the text given. A raw query SHALL end with `?`, have no
control character and be at most 134 bytes. An entry with an error SHALL fail the call with
`Error::InvalidRequest` or `Error::InvalidCommand`, and then nothing is asked.

#### Scenario: A raw text without a question mark
- **WHEN** a caller asks `[Ask::Query(Query::Volume), Ask::Raw("PSDYNEQ")]`
- **THEN** the call returns `Error::InvalidRequest` and no query is written

### Requirement: An ask with no query returns at once
`Avr::telnet_ask` and `Avr::telnet_ask_wait` with a list that has no query, also one with only
groups without an offered query, SHALL ask nothing and return `Ok`, also without a connection.
`telnet_ask_wait` SHALL then give an empty `AskWait`.

#### Scenario: An empty list without a connection
- **WHEN** a caller calls `telnet_ask_wait(&[], limit)` while telnet is closed
- **THEN** the call returns `Ok` with an empty `AskWait`

### Requirement: telnet_ask_wait waits for the asked queries only
`Avr::telnet_ask_wait` SHALL ask as `telnet_ask` does and wait until each of these queries is
answered or counts as not answered, and 0.3 s passed after their last line, or until its limit.
`AskWait` SHALL give the queries it waited for, the ones not answered, and `timed_out` when the
limit came first; open queries then stay in the queue. A query that is only `?` SHALL be asked but
not waited for. A zero limit SHALL return at once, with the waited queries in `unanswered` and
`timed_out` true.

#### Scenario: The limit comes first
- **WHEN** a caller waits with a limit of 1 s for a query that is answered after 3 s
- **THEN** the result has the query in `unanswered`, `timed_out` is true, and the answer still comes
  as an event

### Requirement: AskWait tells when no waited query was answered
`AskWait::none_answered` SHALL be true when the call waited for at least one query and each one is
in `unanswered` or `quiet_missed`. With `timed_out`, a query that still waits for its write or its
answer SHALL count as not answered.

#### Scenario: A receiver that answers nothing
- **WHEN** a caller waits for `PSDIRAC ?` and the receiver does not answer it
- **THEN** `none_answered` is true

### Requirement: Sound settings that the sound mode does not answer are not waited for
In `telnet_ask_wait` and `telnet_refresh_wait`, a query of `Ask::Group` or of the refresh that the
receiver does not answer in the current sound mode of the main zone SHALL be asked but not waited
for, for example `PSRSZ ?` outside the modes that use it, such as Rock Arena. A query given by
`Ask::Query` or `Ask::Raw` SHALL always be waited for. The sound mode SHALL be the one in the state
at the call.

#### Scenario: Room size in stereo
- **WHEN** a Denon receiver that offers the room size plays `STEREO` and a caller waits for
  `Ask::Group(QueryGroup::Sound)`
- **THEN** `PSRSZ ?` is written but is not in `AskWait::waited`

### Requirement: telnet_refresh_wait refreshes and waits
`Avr::telnet_refresh_wait` SHALL do what `telnet_refresh` does, then ask the extra entries, and wait
as `telnet_ask_wait` does for the refresh queries and the extra ones. A query in both SHALL be asked
and given once. Without a connection it fails at once, as the telnet-connection capability says,
also with no extra entries. Nothing SHALL be asked when an extra entry has an error.

#### Scenario: No connection
- **WHEN** a caller calls `telnet_refresh_wait(&[], limit)` while telnet is closed
- **THEN** the call returns `Error::NotConnected`

### Requirement: A tuner source makes the connection ask the tuner values
When a source line of the main zone names the tuner (`SITUNER`), also when it repeats the source,
the connection SHALL ask the tuner values, and the DAB values on a receiver with a DAB tuner. When
it names HD Radio (`SIHDRADIO`), it SHALL ask the HD Radio values.

#### Scenario: The source changes to the tuner
- **WHEN** the receiver sends `SITUNER`
- **THEN** the connection writes the tuner queries

### Requirement: telnet_refresh_now_playing asks what plays
`Avr::telnet_refresh_now_playing` SHALL ask for what plays in the main zone, as the state shows its
kind: `NSE` for network audio, the HD Radio queries, or the tuner queries with the station name (and
the DAB queries on a DAB tuner). For another source it SHALL send nothing. Errors SHALL be those of
`telnet_send`.

#### Scenario: Network audio plays
- **WHEN** the main zone plays network audio and a caller calls `telnet_refresh_now_playing`
- **THEN** the line `NSE` is written
