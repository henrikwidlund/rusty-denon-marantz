# tcp-connections Specification

## Purpose

Gives the TCP connections of telnet, HEOS and the tuner probe one set of rules: a time limit for
each connect and each write, socket options that find a lost receiver, and a close that does not
make the receiver lose the last command. Telnet and the tuner probe need feature `telnet`; HEOS
needs feature `heos` or the `denon-marantz-heos` crate.

## Requirements

### Requirement: Each TCP connect has a time limit
Each TCP connection of telnet, HEOS and the tuner probe SHALL be opened within the connect time
limit of its settings or of the `timeout` of `probe_tuner`, for example
`TelnetConfig::connect_timeout` (2 s). A connect that does not finish in time SHALL fail with a
timeout. For telnet a failed connect SHALL give `Error::Timeout` at the time limit and
`Error::Network` for other failures; `Error::is_not_sent` is true for both, as the
errors-and-config-checks capability says.

#### Scenario: A receiver that drops the connect
- **WHEN** the receiver does not answer the telnet connect within 2 s
- **THEN** `telnet_connect` returns `Error::Timeout` and `is_not_sent` is true

### Requirement: Connections send at once and find a lost receiver
Each such connection SHALL send small writes at once (Nagle's algorithm off) and SHALL use TCP
keepalive: the first probe after 10 s without traffic, then, where the system has these options, a
probe every 5 s and a failure after 3 probes without an answer. On Linux and Android, data that
waits 25 s for an acknowledgment SHALL fail the connection. Options that the system refuses SHALL be
skipped.

#### Scenario: A power loss of the receiver
- **WHEN** the receiver loses power while the telnet connection is idle
- **THEN** on most systems the connection fails within about 25 s, else within twice the telnet
  keep-alive time, and the task starts to connect again

### Requirement: Each write has a time limit
Each write of a line, with its flush, SHALL finish within the write time limit of the settings or
the `timeout` of `probe_tuner`, for example `TelnetConfig::write_timeout` (2 s). A write that does
not finish in time SHALL fail with an I/O timeout, and the connection SHALL end. `Avr::telnet_send`
then gives `Error::Network` with `sent` true, as the telnet-queries-and-pacing capability says.

#### Scenario: A receiver that does not read
- **WHEN** the receiver stops reading and the send buffer is full
- **THEN** the write fails after 2 s and the telnet connection counts as lost

### Requirement: A failed connect or write of the tuner probe gives no error
A failed connect or write SHALL end the tuner probe without an error. What `probe_tuner` gives then
is as the device-video-tuner-controls capability says in "Finding a tuner".

#### Scenario: The telnet port is closed
- **WHEN** a program calls `probe_tuner` and the connect is refused
- **THEN** it gets `TunerInfo::Unknown`

### Requirement: A stop closes the connection without a reset
When a connection is stopped (`Avr::telnet_disconnect`, the stop of a HEOS client as the heos-client
capability describes, the drop of an `Avr`, the end of the tuner probe), the library SHALL shut down
its write side and then read and drop data until the receiver closes its side, a read fails, or 1 s
has passed. A socket that is closed with unread data sends a reset, and the receiver can then lose
the last command.

#### Scenario: A disconnect after a command
- **WHEN** a caller sends a command and calls `telnet_disconnect` at once
- **THEN** the library sends a FIN, reads until the receiver closes, and the receiver gets no reset

#### Scenario: A receiver that does not close
- **WHEN** the receiver keeps its side open after the FIN
- **THEN** the close ends after 1 s

### Requirement: A drop closes in the background
Dropping an `Avr` SHALL tell its telnet task to stop without aborting it. The task SHALL close its
connection as a stop does, in the background, while the runtime runs. The heos-client capability
describes the same for a `Heos` client.

#### Scenario: An Avr is dropped
- **WHEN** a caller drops an `Avr` with an open telnet connection and the runtime keeps running
- **THEN** the telnet connection closes without a reset

### Requirement: A lost connection is dropped at once
A telnet or HEOS connection that the receiver closed, whose read or write failed, or that counts as
lost because the receiver is silent, SHALL be dropped at once, without the graceful close. The task
then connects again as its capability describes.

#### Scenario: The keep-alive query gets no answer
- **WHEN** the telnet connection counts as lost after the keep-alive query
- **THEN** the socket is closed at once and the wait before the next connect begins
