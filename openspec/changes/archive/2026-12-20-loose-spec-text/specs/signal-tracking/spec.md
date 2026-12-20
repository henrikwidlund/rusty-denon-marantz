## MODIFIED Requirements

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

### Requirement: A changed resolution or HDR in a check reads the whole video signal
With feature `telnet`, when the answer to the resolution or HDR query of a check differs from the
last value, the connection SHALL ask all video signal queries, unless a known resolution cancels
them. On a new connection, and after the telnet-connection capability lets repeats through again,
the first such answer SHALL also count as changed. If another client asked only the resolution, the
other video values can stay old until the next change or `Avr::refresh_signal`.

#### Scenario: SDR to HDR without a line
- **WHEN** a check gets `SSINFSIGHDR IHDR10` after `SSINFSIGHDR ISDR`
- **THEN** the connection asks all video signal queries

## ADDED Requirements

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
