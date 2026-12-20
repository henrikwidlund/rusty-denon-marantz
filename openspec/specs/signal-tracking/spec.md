# signal-tracking Specification

## Purpose

Keeps the audio and video signal in the state current although some receivers do not send all
signal changes on telnet: hints and checks on telnet (feature `telnet`), the signal values that a
receiver does not have, BT.2020 after a change, and the calls that read the signal again.

## Requirements

### Requirement: Which lines are signal hints
With feature `telnet`, a line that neither answers an open query of this connection nor belongs to
one of its queries answered since the answers last counted as complete SHALL be a hint when it
starts with `MS` or `SSINFAISSIG`, or has a sample rate (`SSINFAISFSV`) other than the last one sent
this way. The answers count as complete only with no open query, 0.3 s or more after the last query
write or answer line. A late answer to a query that already counted as not answered can be a hint.

#### Scenario: The answer to an own query
- **WHEN** the receiver sends `MSSTEREO` as the answer to the `MS?` of this connection
- **THEN** no signal read follows

#### Scenario: The first sample rate
- **WHEN** the first `SSINFAISFSV 48K` line comes, and later the same value again
- **THEN** neither line is a hint

### Requirement: A signal hint makes the connection read the signal
With feature `telnet`, when no signal read is due, after the first hint the connection SHALL ask
the video signal and the channels after a random wait from `signal_wait_min` (0.3 s) to
`signal_wait_max` (1.2 s) of `TelnetConfig`. Later hints SHALL NOT move that time. A later hint
before the read SHALL put back the video queries that a known resolution left out of that read.

#### Scenario: A sound mode line
- **WHEN** the receiver sends `MSDOLBY ATMOS` by itself
- **THEN** the connection asks the video signal and channel queries once, 0.3 s to 1.2 s later

### Requirement: A known resolution cancels the video part of a hint
With feature `telnet`, when a line with a known input resolution (`SSINFSIGRES I` or `SYSDVIN` with
a value that is not empty and not `---`) comes while a signal read is due, also as the answer to
another client, the connection SHALL leave out the video queries of that read until a later hint
puts them back; a read with no channel queries is then not sent. Such an answer to a query of this
connection SHALL NOT do this while a signal check of this connection waits for its video answers.

#### Scenario: Another client asked
- **WHEN** a hint came and another client gets `SSINFSIGRES I4K60` before the wait ends
- **THEN** the connection asks only the channel queries

#### Scenario: An empty resolution
- **WHEN** a hint came and the receiver sends `SSINFSIGRES I` with no value before the wait ends
- **THEN** the connection asks the video signal and the channel queries

#### Scenario: Another client during the read of a changed check answer
- **WHEN** a check answer changed the resolution, and another client gets `SSINFSIGRES I4K60` before
  the read of that answer
- **THEN** the connection does not ask the video signal queries for that read

### Requirement: A video read without values is asked once more
With feature `telnet`, when the first video read after a hint or after a changed check answer is
answered with no input resolution yet (an empty value or `---`), the connection SHALL ask the video
signal once more after 1 s, unless a line with a known input resolution came first. When a signal
read is already due at that time, no read after 1 s SHALL be set: the due read asks the video
signal, unless a known resolution leaves it out.

#### Scenario: The receiver is not ready
- **WHEN** the video read after a hint gets `SSINFSIGRES I---`
- **THEN** the video queries are written once more about 1 s later

#### Scenario: An empty answer
- **WHEN** the video read after a hint gets `SSINFSIGRES I` with no value
- **THEN** the video queries are written once more about 1 s later

#### Scenario: A hint read is already due
- **WHEN** a hint came after the first video read, and that read gets `SSINFSIGRES I---`
- **THEN** no read is set 1 s later, and the read of the hint asks the video signal

### Requirement: Receivers with CommApiVers 0301 or higher get a signal check every 5 s
With feature `telnet`, on a receiver for which `Info::has_signal_check` is true (as the
receiver-capabilities capability says), while the state shows the main zone on, the connection SHALL
ask `SSINFSIGRES ?`, `SSINFSIGHDR ?`, `SSINFAISFSV ?`, `SYSDA ?`, `SYSMI ?`, `OPINFINS ?` and
`OPINFASP ?` every `TelnetConfig::signal_check` (5 s) plus a random wait of up to 0.5 s. `None`
SHALL turn the checks off. There SHALL be no check without telnet.

#### Scenario: The main zone is off
- **WHEN** the main zone is in standby
- **THEN** no check query is written

#### Scenario: An older receiver
- **WHEN** the receiver has `CommApiVers` 0300
- **THEN** it gets no signal check

### Requirement: A check leaves out what it does not need to ask
With feature `telnet`, a check SHALL leave out: a query whose line came since the last check and
that this connection did not ask, for example because another client asked; the video queries while
a video read is due or waits for its write or its answers; a query that was not answered three times
in a row, until a line for it comes or the connection opens again; and a query of a value that the
receiver does not offer.

#### Scenario: Another client asked the resolution
- **WHEN** a line `SSINFSIGRES I4K60` from another client came since the last check
- **THEN** the next check does not ask `SSINFSIGRES ?`

#### Scenario: A query without answers
- **WHEN** the receiver does not answer `SYSMI ?` in three checks in a row
- **THEN** the later checks leave `SYSMI ?` out until a `SYSMI` line comes

### Requirement: A changed resolution or HDR in a check reads the whole video signal
With feature `telnet`, when the answer to the resolution or HDR query of a check differs from the
last value, the connection SHALL ask all video signal queries, unless a known resolution cancels
them. On a new connection, and after the telnet-connection capability lets repeats through again,
the first such answer SHALL also count as changed. If another client asked only the resolution, the
other video values can stay old until the next change or `Avr::refresh_signal`.

#### Scenario: SDR to HDR without a line
- **WHEN** a check gets `SSINFSIGHDR IHDR10` after `SSINFSIGHDR ISDR`
- **THEN** the connection asks all video signal queries

### Requirement: HDR, FRL and the extended colorimetry are marked absent after three proven misses
With feature `telnet`, the connection SHALL add HDR, the FRL rate or the extended colorimetry to
`Info::absent` after three misses of its query in a row while the main zone is on. A miss SHALL
count only when the receiver answered a query that was written after it and no older query after
that; copies of a query that miss at the same time SHALL count once. The count SHALL be kept over
the connections of one `Avr`. `Avr::set_absent` SHALL NOT change the count.

#### Scenario: A receiver without HDR
- **WHEN** the main zone is on and `SSINFSIGHDR ?` misses three times in a row, with later queries
  answered
- **THEN** `Info::absent` has the HDR value and the connection does not ask it any more

#### Scenario: A miss without a later answer
- **WHEN** `SSINFSIGHDR ?` gets no answer and no later query is answered either
- **THEN** the miss is not counted

### Requirement: A line of an absent signal value removes the mark
With feature `telnet`, any line of HDR, the FRL rate or the extended colorimetry SHALL start the
count of its misses again and SHALL remove the value from `Info::absent`.

#### Scenario: The value answers again
- **WHEN** `Info::absent` has the HDR value and the receiver sends `SSINFSIGHDR ISDR`
- **THEN** the value leaves `Info::absent`

### Requirement: watch_absent gives each change of the absent values
With feature `telnet`, `Avr::watch_absent` SHALL give `Info::absent` and each change of it, by
`Avr::set_absent` and by the connection, so that a caller can store the set.

#### Scenario: The connection marks a value
- **WHEN** a caller watches with `watch_absent` and the connection adds HDR to `Info::absent`
- **THEN** the watch shows the new set with the HDR value

### Requirement: BT.2020 is asked again after a signal change
With feature `telnet`, when a change of the resolution, the HDR format or the color space makes
BT.2020 unknown on a receiver that answers `SSINFSIGECI ?`, the connection SHALL ask it once,
unless `Info::absent` has it, and give its answer even if it repeats the last value. While BT.2020
stays unknown, for example when the query got no answer, a later change on telnet SHALL NOT ask it;
an HTTP read of the video values, a new connection with the `Signal` group, or
`Avr::refresh_signal` does.

#### Scenario: A new resolution
- **WHEN** the receiver reported a color space and `SSINFSIGECI 55`, and then sends a new input
  resolution
- **THEN** the connection writes `SSINFSIGECI ?` once

### Requirement: refresh_signal reads the signal in the way that fits
With feature `http`, `Avr::refresh_signal` SHALL do what `Avr::refresh_signal_pages` does, except
with feature `telnet` while telnet is open: then it SHALL ask only the `Signal` group on telnet,
and the values come as events. If telnet ends between its check and the ask, it SHALL read the
pages. It SHALL fail only when nothing could be asked or read. The caller SHALL NOT choose the way.

#### Scenario: Telnet is open
- **WHEN** telnet is open and a caller calls `refresh_signal`
- **THEN** the signal queries are written on telnet and no HTTP request is sent

### Requirement: refresh_signal_pages reads the signal over HTTP also with telnet open
With feature `http`, `Avr::refresh_signal_pages` SHALL read `AppCommand0300.xml` if the receiver has
it, the video signal page, and the channels page only when `AppCommand0300.xml` does not give the
channels. If the last start got the channels from `AppCommand0300.xml`, an answer without them SHALL
keep the old values and the channels page SHALL NOT be read either. A page of
`MissingSources::all_web_pages` is not asked, as the web-interface capability says.

#### Scenario: Telnet is open
- **WHEN** telnet is open and a caller calls `refresh_signal_pages`
- **THEN** the video page is read over HTTP, which gives auto low latency mode and quick frame
  transport

#### Scenario: Channels that the start got from AppCommand0300.xml
- **GIVEN** the last start got the channels from `AppCommand0300.xml`
- **WHEN** a caller calls `refresh_signal_pages` and the answer has no channels
- **THEN** the channels page is not read and the state keeps the old channels

### Requirement: refresh_signal_pages asks telnet only for BT.2020
With features `http` and `telnet`, while telnet is open, `Avr::refresh_signal_pages` SHALL ask
telnet only for BT.2020, when BT.2020 is not known after the page read and the receiver reports
BT.2020 on telnet.

#### Scenario: A page changed the resolution
- **WHEN** telnet is open, the receiver reports BT.2020 on telnet, and the video page gives a new
  resolution
- **THEN** the connection writes `SSINFSIGECI ?` and no other signal query

### Requirement: refresh_signal_pages fails only when nothing was read
With feature `http`, when `Avr::refresh_signal_pages` read nothing, it SHALL fail with the error of
a request that did not reach the receiver or of a probe of the web interface port, else with
`Error::NothingRead`. An `AppCommand0300.xml` answer SHALL count as read only when it has an item
that is not an error item; an answer with only error items or no items SHALL NOT count. A channels
page skipped because of the answer SHALL NOT count by itself.

#### Scenario: Pages without values
- **WHEN** the receiver has no `AppCommand0300.xml`, each page request reaches the receiver, and no
  page has a value that can be read
- **THEN** `refresh_signal_pages` returns `Error::NothingRead`

#### Scenario: An AppCommand0300 answer without values
- **GIVEN** the last start got the channels from `AppCommand0300.xml`
- **WHEN** `AppCommand0300.xml` gives an answer with no items, and the video page has no value that
  can be read
- **THEN** `refresh_signal_pages` returns `Error::NothingRead`, the channels page is not read, and
  the state keeps the old channels

### Requirement: A hint joins a signal read that is already due
With feature `telnet`, a hint that comes while the second video read of the requirement "A video
read without values is asked once more" or the read after a changed check answer is due SHALL ask
the video signal and the channels with that read and SHALL NOT move its time. After such a second
video read, no further video read SHALL follow for an answer without values.

#### Scenario: A hint during the second read wait
- **WHEN** the video read after a hint gets `SSINFSIGRES I---`, the receiver sends
  `MSDOLBY ATMOS` by itself 0.2 s later, and the second read gets `SSINFSIGRES I---` again
- **THEN** the video signal and the channel queries are written once, about 1 s after the first
  answer, and no further video read follows

#### Scenario: A hint during the read of a changed check answer
- **WHEN** a check answer changed the resolution, and the receiver sends `MSDOLBY ATMOS` by itself
  before the read of that answer
- **THEN** that read asks the video signal and the channel queries once, at its own time, with no
  random wait
