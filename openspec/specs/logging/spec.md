# logging Specification

## Purpose

Gives a developer logs that show what the library does for each receiver, without personal data
unless the developer turns it on.

## Requirements

### Requirement: Logs go through tracing
The crates SHALL log with `tracing` only and SHALL not install a subscriber. The target of each
line SHALL start with the crate name, for example `denon_marantz` or `denon_marantz_heos`. The
protocol crates SHALL not log.

#### Scenario: A program without a subscriber
- **WHEN** a program uses the library and installs no tracing subscriber
- **THEN** nothing is logged

#### Scenario: Debug for the client
- **WHEN** a program filters with `denon_marantz=debug`
- **THEN** it sees the connect steps and the pages that could not be read

### Requirement: The logs of one receiver are in one span
With the feature `http`, the logs of one `Avr` SHALL be in an error-level span named `avr` with
the fields `id` (unique among the `avr` spans of the process) and `host`, and the target
`denon_marantz`. The span SHALL cover the connect, all HTTP requests, the telnet task (feature
`telnet`), the HEOS connection (feature `heos`), the start, the check of stored values, the
reads after commands, and the reads of `update`, `refresh` and the `update_*` and `refresh_*`
methods.

#### Scenario: A read from user code
- **WHEN** user code calls `Avr::update` and the request fails
- **THEN** the debug line of the failed request is in the `avr` span of that receiver

#### Scenario: Two receivers
- **WHEN** a program connects to two receivers at the same time
- **THEN** the lines of each receiver are in an `avr` span with its own `id` and `host`

### Requirement: A HEOS client logs in its own span
A HEOS client of `denon-marantz-heos` SHALL log its connect and its background task in an
error-level span named `heos` with the fields `id` and `host` and the target `denon_marantz_heos`.
With the feature `heos`, the span of a HEOS client that an `Avr` opens SHALL be inside the `avr`
span when the logs of `denon_marantz` are on.

#### Scenario: HEOS of an Avr
- **WHEN** an `Avr` opens HEOS and the logs of `denon_marantz` are on
- **THEN** the lines of the HEOS client are in a `heos` span inside the `avr` span

### Requirement: Free functions log without a span
Free functions such as `discover` (feature `discovery`) and `identify` (feature `http`) SHALL log
without a span of the library when user code calls them.

#### Scenario: identify from user code
- **WHEN** user code calls `identify` outside of any span and the request fails
- **THEN** the debug line of the failed request is in no span

### Requirement: Message texts are logged only with sensitive-logs
Without the feature `sensitive-logs`, the trace lines for telnet and HEOS lines SHALL not show the
text of the line (a telnet event shows its code, a HEOS line its command name), and a debug line of
the HEOS client for a HEOS JSON error SHALL show only its line and column, because a line can have a
title or an account name. With the feature, these lines SHALL have the full text.

#### Scenario: A title on telnet
- **WHEN** trace logs are on without `sensitive-logs` and telnet sends the title of a song
- **THEN** the log has the event code of the line and not the title

#### Scenario: The HEOS account
- **WHEN** trace logs are on without `sensitive-logs` and HEOS sends `event/user_changed`
- **THEN** the log has the command name and not the account name

### Requirement: A silent receiver gives one warning
With the feature `telnet`, the warning for a silent receiver SHALL have the text "the receiver does
not answer on telnet; it may need a restart" and the warn level. The telnet-connection capability
says when it is logged and when its count starts again.

#### Scenario: The warning text
- **WHEN** the telnet-connection capability logs the warning for a silent receiver
- **THEN** the log has "the receiver does not answer on telnet; it may need a restart" at warn
  level

### Requirement: Warnings are kept for faults a user can act on
The library SHALL log at warn level only in the cases that other capabilities name: a receiver
that is silent on telnet twice in a row (telnet-connection), the first HEOS connect failure of
the start that is not a fast try, as the heos-in-avr capability says, and an unread device
description or an unproven receiver type (receiver-identification). Other faults that the library
handles by itself SHALL log at info level or below. No log line SHALL have the error level.

#### Scenario: A lost HTTP page
- **WHEN** a page of the web interface cannot be read during the start
- **THEN** the library does not log it as a warning

### Requirement: Connection texts stay the same
With the feature `telnet`, the debug lines "telnet connected" and "telnet connection lost" and the
reasons of a lost connection SHALL keep their text, because other tools read it. The
telnet-connection capability lists the reasons.

#### Scenario: A reconnect
- **WHEN** the telnet connection is lost and comes back
- **THEN** the debug log has "telnet connection lost" and then "telnet connected"
