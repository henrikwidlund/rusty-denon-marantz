# start Specification

## Purpose

Fills the state of a receiver as fast as it allows: `Avr::start` returns after the zones are read
over HTTP and the telnet connect, if any, has ended, and the telnet queries, the other HTTP reads
and HEOS fill the rest in the background in a fixed order. The waits, the report and the stop let a
caller see and end that background work. Needs feature `http`; the telnet parts need `telnet`, the
HEOS result `heos`.

## Requirements

### Requirement: The start returns after the zones are read
`Avr::start` and `Avr::start_with` SHALL read the zones over HTTP as `Avr::update` does, then open
telnet (feature `telnet`, unless `StartOptions::telnet(false)`), and return a `Started` value. The
state SHALL have the zones when the call returns. When the telnet port does not answer, the call
SHALL first wait for the telnet connect time limit. When the read fails, the call SHALL return its
error and SHALL NOT open telnet.

#### Scenario: A normal start
- **WHEN** a caller starts a receiver that answers
- **THEN** the call returns after the HTTP read of the zones with the zones in the state, and
  telnet is open

#### Scenario: The read fails
- **WHEN** the HTTP read of the zones fails
- **THEN** the start returns that error and opens no telnet connection

### Requirement: One start at a time
A start SHALL fail with `Error::StartRunning`, and read nothing, while another start of the same
`Avr` runs, also in the background, until that start has made its report. The read of the slow
settings after the report SHALL NOT count as running. A start after a finished one SHALL read again.

#### Scenario: A second start
- **WHEN** a caller starts the receiver again while the pages of the first start are still read
- **THEN** the second call returns `Error::StartRunning`

### Requirement: A dropped start leaves no connection open
When the future of a start is dropped before it returns, no connection SHALL stay open.

#### Scenario: A dropped start
- **WHEN** a caller drops the future of `start` before it returns
- **THEN** telnet stays closed

### Requirement: The background reads come in a fixed order
In the background the start SHALL read over HTTP, one after the other: the check of stored values
(with `AvrBuilder::known`, as the receiver-identification capability says), the video signal page,
`AppCommand0300.xml` in up to two requests (first the audio signal, the input signal and the active
speakers, then the rest), the settings availability pages, and the channels page only when
`AppCommand0300.xml` gave no channels. The telnet queries SHALL run at the same time.

#### Scenario: The order of the requests
- **WHEN** a receiver with `AppCommand0300.xml` and a web interface is started
- **THEN** the requests come in this order: video page, the `AppCommand0300.xml` requests,
  availability pages

#### Scenario: Channels from AppCommand0300
- **WHEN** the first `AppCommand0300.xml` request gives the channels
- **THEN** the channels page is not read

#### Scenario: Stored values
- **WHEN** a caller starts an `Avr` that was built with `AvrBuilder::known`
- **THEN** `info_check` gives its result before the availability pages are read

### Requirement: The video page decides if the web interface is asked
When the connection for the video page is refused, the start SHALL ask no other page of the web
interface and SHALL report the error in `StartReport::web_interface`. When the video page is sent
but gets no answer, the first page after it SHALL decide. When the video page could not be sent, for
example while the network of the caller wakes up, the first page after it SHALL decide and the video
page SHALL be read again after the other pages.

#### Scenario: No web interface
- **WHEN** nothing listens on the port of the web interface
- **THEN** the start asks only the video page there, and `web_interface` has the error

#### Scenario: A web interface that hangs
- **WHEN** the web interface accepts the connection but never answers
- **THEN** the start asks two pages there and no more

### Requirement: The signal pages can be turned off
`StartOptions::signal_pages(false)` SHALL make the start skip the video signal page and the channels
page; when `StartReport::web_interface` is `Ok`, the report SHALL show them as skipped. The start
then asks these values on telnet, as the requirement "Telnet is asked only for the signal values
that HTTP did not give" says.

#### Scenario: No signal pages
- **WHEN** a caller starts a receiver with `AppCommand.xml` with `signal_pages(false)`
- **THEN** no signal page is read and telnet asks the video signal queries

### Requirement: Telnet is asked first for what HTTP does not give
On a receiver that is read with `AppCommand`, when this start opened telnet, the first telnet
queries SHALL be the ones that HTTP does not answer: the quick select (SMART select on Marantz), the
toggles, the sound mode list, the Dirac Live slots and filter, and the signal values that only
telnet gives. Then the queries of the groups of `TelnetConfig::query_groups` that are not in
`QueryGroup::START_ORDER` SHALL follow. The power query SHALL NOT be sent: HTTP gives the power.

#### Scenario: The first telnet lines
- **WHEN** a receiver with `AppCommand.xml` that offers the quick select is started
- **THEN** the first telnet query is the quick select query and no `ZM?` is written by the start

#### Scenario: A receiver without AppCommand
- **WHEN** a receiver that is read with the status pages is started
- **THEN** telnet asks the power query and the groups of `query_groups`

### Requirement: Telnet is asked only for the signal values that HTTP did not give
After the pages, on a receiver read with `AppCommand` whose telnet this start opened, the start
SHALL ask on telnet the audio information when `AppCommand0300.xml` did not give it, the channels
when neither the pages nor `AppCommand0300.xml` gave them, the video signal when the video page had
no values, and `SSINFSIGECI ?` last. Each query of this list SHALL be asked once.

#### Scenario: A video page that failed
- **WHEN** the video page could not be read
- **THEN** the start asks the video signal queries on telnet, and `SSINFSIGECI ?` after them

### Requirement: A running telnet connection keeps its own queries
When telnet is already open or being opened, for example by `Avr::telnet_connect`, the start SHALL
NOT ask the groups again and SHALL report `TelnetStart::AlreadyRunning`.

#### Scenario: Telnet was opened before
- **WHEN** a caller opens telnet and then calls `start`
- **THEN** the report has `TelnetStart::AlreadyRunning` and the groups are asked once

### Requirement: A failed telnet connect of the start is reported
A failed first telnet connect of the start SHALL be reported as `TelnetStart::Failed` with the
error; nothing keeps trying then, as the telnet-connection capability says.

#### Scenario: The telnet port refuses
- **WHEN** the telnet port refuses the connect of the start
- **THEN** the report has `TelnetStart::Failed` with the error, and telnet stays closed

### Requirement: Without telnet the start reads the settings over HTTP
While telnet is not connected, also while it connects again, the start SHALL read the settings over
`AppCommand0300.xml` as the appcommand-and-status-pages capability describes: the fast ones before
`basic_synced` ends, the slow ones after it. Nothing SHALL be read when the signal request got no
answer, and the slow ones SHALL NOT be read when the fast ones failed.
`StartOptions::settings(false)` SHALL turn this off.

#### Scenario: A closed telnet port
- **WHEN** the telnet port is closed and the receiver lists the settings queries
- **THEN** the start reads the settings over HTTP and `all_synced` waits for the slow ones

### Requirement: The waits are optional and give the report
`Started::basic_synced` SHALL wait until the HTTP reads and the pages of the start are done, and
give the `StartReport`, with `TelnetSync::NotWaited` until `all_synced` ends. `Started::all_synced`
SHALL also wait for the answers to the telnet queries of the start, at most
`StartOptions::telnet_wait` (10 s), and for the slow settings. Both SHALL keep the report, so they
can be called one after the other and again, also after a wait that a timeout dropped.

#### Scenario: Both waits
- **WHEN** a caller calls `basic_synced` and then `all_synced`
- **THEN** both give the report, and the one of `all_synced` also has the telnet result

#### Scenario: Without telnet
- **WHEN** telnet is not open after the start and a caller calls `all_synced`
- **THEN** it does not wait for telnet and gives `TelnetSync::NotOpen`

#### Scenario: The telnet wait ends
- **WHEN** the receiver does not end its answers within `telnet_wait`
- **THEN** `all_synced` gives `TelnetSync::NoAnswer` with the open queries in `telnet_not_answered`

### Requirement: The report lists the start queries that got no answer
`StartReport::telnet_not_answered` SHALL list the queries of the connection that were not answered
during the start or whose list did not end, as `telnet_sync` gives them (mostly start queries), each
once, as the text sent without the CR. A `DC?` miss, a late answer and the queries that the
connection asks by itself are left out, as the telnet-queries-and-pacing capability says. With
`TelnetSync::NoAnswer` it SHALL also list the queries that were written without an answer yet or not
written yet.

#### Scenario: A query without an answer
- **WHEN** the receiver never answers one start query
- **THEN** `all_synced` gives `TelnetSync::Done` and the query is in `telnet_not_answered`

#### Scenario: The connection ends
- **WHEN** the telnet connection ends before the start queries are answered
- **THEN** `all_synced` gives `TelnetSync::Lost`

### Requirement: The report says what happened to each part
`StartReport` SHALL give the telnet result (`TelnetStart`), the HEOS result (`HeosStart`), the
status of the signal request of `AppCommand0300.xml` (`signal`), and the status of each page of the
web interface or the error when the web interface did not answer (`web_interface`). The
heos-in-avr capability says that neither wait waits for HEOS.

#### Scenario: A closed telnet port
- **WHEN** the telnet port does not answer
- **THEN** the report has `TelnetStart::Failed` with the error, and the pages are still read

### Requirement: A start can be stopped
`Started::stop` and `StartStopper::stop` SHALL end the start and the read of the slow settings at
their next await, also while a page waits for an answer. They SHALL NOT close telnet or HEOS. A
report made before the stop SHALL be kept; else the report SHALL have `TelnetStart::Unknown`,
`HeosStart::Unknown` and `Error::Stopped` for the web interface.

#### Scenario: A page that hangs
- **WHEN** a caller calls `stop` while a page of the start waits for an answer
- **THEN** the start ends at once and `basic_synced` gives the stopped report

### Requirement: Dropping Started does not stop the start
Dropping `Started` SHALL NOT stop the start. A `StartStopper` taken from it SHALL still stop it.

#### Scenario: A stopper in another task
- **WHEN** a caller drops `Started` and then calls `stop` on a `StartStopper` from it
- **THEN** the start ends

### Requirement: Background work waits after a command
`AvrBuilder::background_pause` SHALL set the time after a command in which background work waits, so
that the receiver does the command first; the default SHALL be 250 ms. Telnet queries wait as the
telnet-queries-and-pacing capability describes, HTTP reads as the http-client-and-pacing capability
describes.

#### Scenario: A longer pause
- **WHEN** a caller builds the `Avr` with `background_pause(Duration::from_secs(1))` and sends a
  command on telnet during the start
- **THEN** the next start query is written at least 1 s after the command
