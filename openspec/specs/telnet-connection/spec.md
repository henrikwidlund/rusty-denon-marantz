# telnet-connection Specification

## Purpose

Keeps the telnet connection of an `Avr` (feature `telnet`): how it is opened, kept alive, opened
again after a loss and closed, and how the lines of the receiver reach the state and the caller.

## Requirements

### Requirement: telnet_connect opens one connection and a task that keeps it
With feature `telnet`, `Avr::telnet_connect` SHALL open a TCP connection to `TelnetConfig::port`
(23), within the time limit that the tcp-connections capability says, and start a task that keeps
it open. When this call opens the connection, `telnet_status` SHALL be `Connected` when it
returns, so a command can follow at once.

#### Scenario: A command right after the connect
- **WHEN** `telnet_connect` returns `Ok` after it opened the connection
- **THEN** `telnet_status` is `Connected` and a `telnet_send` at once writes its line

### Requirement: A failed first connect is not tried again
With feature `telnet`, when the first connect of `Avr::telnet_connect` fails, the call SHALL
return its error, and nothing SHALL keep trying.

#### Scenario: The port does not answer
- **WHEN** the first connect fails
- **THEN** `telnet_connect` returns the error and no task tries again

### Requirement: A call while the task runs opens nothing
With feature `telnet`, a call of `Avr::telnet_connect` while the task runs, also while it connects
again, SHALL open no second connection.

#### Scenario: Two connects
- **WHEN** a caller calls `telnet_connect` twice
- **THEN** the receiver sees one connection

### Requirement: The telnet status follows the connection
`Avr::telnet_status` SHALL be `Disconnected` until a connect works, while the task waits to connect
again, and after the task ends, also when the runtime drops the task before it runs.
`Avr::is_telnet_connected` SHALL give the same without a watch, and SHALL be false without the
`telnet` feature.

#### Scenario: The receiver closes the connection
- **WHEN** the receiver closes the telnet connection
- **THEN** `telnet_status` becomes `Disconnected` until the task has connected again

### Requirement: Every line from the receiver updates the state
Each line that the receiver sends on the connection SHALL update the state as the receiver-state
capability describes, also lines that answer queries of other clients and lines that the receiver
sends by itself after a change on the front panel, the remote or another app, except a repeated
value, as the requirement "Repeated signal values are not given again" says. A line that cannot be
parsed SHALL be ignored and SHALL NOT end the connection.

#### Scenario: A change by another app
- **WHEN** the receiver sends `MV50` because another app changed the volume
- **THEN** the state has the new volume and `Avr::changes` gives a change for it

#### Scenario: Bytes that are not a line
- **WHEN** the receiver sends bytes that are not a known line
- **THEN** the connection stays open and later lines still update the state

### Requirement: Telnet events are given as they come
`Avr::telnet_events` SHALL give each line with an event as a `TelnetEvent` (zone, event, text after
the event), except a repeated value, as the requirement "Repeated signal values are not given again"
says. The channel SHALL hold 256 events.

#### Scenario: A volume line
- **WHEN** the receiver sends `MV50`
- **THEN** `telnet_events` gives a `TelnetEvent` for the main zone with the text `50`

#### Scenario: A slow subscriber
- **WHEN** a subscriber has more than 256 events that it has not read
- **THEN** it gets `Lagged`, can go on listening, and reads the state with `Avr::snapshot`

### Requirement: Repeated signal values are not given again
The receiver repeats signal and HDMI diagnosis values when it is asked. A value that repeats the
last value of its group SHALL NOT change the state and SHALL NOT be given as a telnet event. It
still removes an absent mark, as the signal-tracking requirement "A line of an absent signal value
removes the mark" says. After a refresh, an ask of the caller, and after an HTTP read (a web
interface page or `AppCommand0300.xml`) set values, the next value SHALL be given again.

#### Scenario: A repeated video value
- **WHEN** the receiver sends `SSINFSIGRES I4K60` twice with no ask in between
- **THEN** `telnet_events` gives it once

#### Scenario: A repeated value after a refresh
- **WHEN** the receiver sends `SSINFSIGRES I4K60`, the caller refreshes, and the receiver sends it
  again
- **THEN** `telnet_events` gives it twice

### Requirement: An idle connection is kept alive with a power query
When no data came from the receiver for `TelnetConfig::keep_alive` (30 s), the connection SHALL
write `PW?`. When no data comes in the same time again, the connection SHALL count as lost. Lines
that the library writes SHALL NOT count as data.

#### Scenario: The receiver answers
- **WHEN** the connection is idle for the keep-alive time and the receiver answers `PW?`
- **THEN** the connection stays open

#### Scenario: The receiver stays silent
- **WHEN** no data comes for twice the keep-alive time
- **THEN** the connection is dropped and the task connects again

### Requirement: Two silent connections in a row lead to a warning
When two connections in a row end because the receiver did not answer the keep-alive query, with no
data from the receiver in between, the task SHALL log one warning that the receiver may need a
restart; the logging capability gives its text. Data from the receiver, and a connection that ends
in another way, SHALL start the count again.

#### Scenario: Four silent connections
- **WHEN** four connections in a row end with no answer to the keep-alive query
- **THEN** one warning is logged, at the second end

#### Scenario: Data in between
- **WHEN** the receiver sends a line between two silent connections
- **THEN** no warning is logged for these two

### Requirement: A lost connection is opened again with growing waits
After a lost connection the task SHALL wait `TelnetConfig::reconnect_min` (0.5 s), then try to
connect, except as the requirements "A short connection keeps the wait growing" and "telnet_connect
ends a wait to connect again" say. After each failed try it SHALL double the wait, up to
`TelnetConfig::reconnect_max` (30 s), and try again until it works or the task is stopped.

#### Scenario: The receiver restarts
- **WHEN** the receiver closes the connection and its port is closed for some seconds
- **THEN** the task tries again with waits of 0.5 s, 1 s, 2 s and more, and connects when the port
  is open

### Requirement: A telnet call without a connection fails at once
A telnet call (`telnet_send`, `telnet_ask`, `telnet_ask_wait`, `telnet_refresh`,
`telnet_refresh_group`, `telnet_refresh_wait`, `telnet_sync`) without a connection SHALL fail at
once with `Error::NotConnected` and SHALL NOT be sent later, except a call with no query
(telnet-queries-and-pacing capability) and a call whose check fails first (requirement "A telnet
call checks its values before the connection"). `Avr::send` and the typed controls use HTTP then
(commands-over-http capability).

#### Scenario: A command during the wait
- **WHEN** a caller sends a command on telnet while the task waits to connect again
- **THEN** the call returns `Error::NotConnected` at once and the command is never written

### Requirement: A telnet call checks its values before the connection
With feature `telnet`, `Avr::telnet_send`, `Avr::telnet_ask`, `Avr::telnet_ask_wait` and
`Avr::telnet_refresh_wait` SHALL check their command or entries first and give the error of a failed
check, also without a connection.

#### Scenario: A raw query without a question mark and no connection
- **GIVEN** there is no telnet connection
- **WHEN** a caller calls `telnet_ask` with `Ask::Raw("MV")`
- **THEN** the call returns `Error::InvalidRequest`, not `Error::NotConnected`

### Requirement: A new connection reads the state again
Each connection after a loss SHALL ask the queries of a connect without a start list, also when the
start gave the first connection its own list. The telnet-queries-and-pacing requirement "The
connection asks the power and the configured groups after a connect" says which queries these are.
A list that the last connection did not finish is forgotten, as the receiver-state capability says.

#### Scenario: A reconnect
- **WHEN** the connection is lost and opened again
- **THEN** the receiver gets the power query and the group queries again

#### Scenario: A list that was cut
- **WHEN** a connection ends inside the `CV?` list and the new connection gets a full list
- **THEN** the state has only the channels of the new list

### Requirement: The connection logs when it opens and when it is lost
The task SHALL log at debug level `telnet connected` when a connection opens, and
`telnet connection lost` with the reason when a connection ends without a stop. The reasons SHALL be
`closed by the receiver`, `read or write failed: <error>` and `no answer to the keep-alive query`.
The logging capability says that these texts keep their wording.

#### Scenario: The receiver closes
- **WHEN** the receiver closes the connection
- **THEN** the log has `telnet connection lost` with the reason `closed by the receiver`

### Requirement: telnet_disconnect stops the task and closes the connection
`Avr::telnet_disconnect` SHALL stop the task and close the connection as the tcp-connections
capability describes, and SHALL return when the task has ended. Only the wait for the receiver to
close its side has the limit of 1 s of the tcp-connections requirement "A stop closes the connection
without a reset". A `telnet_connect` that runs SHALL finish first.

#### Scenario: A disconnect
- **WHEN** a caller calls `telnet_disconnect`
- **THEN** the call returns after the task has ended and `telnet_status` is `Disconnected`

### Requirement: A connect waits for a task that stops
A `telnet_connect` that comes while a task stops, for example after a dropped disconnect, SHALL
first wait for that task to end and then open a new connection.

#### Scenario: A connect after a dropped disconnect
- **WHEN** a caller drops the future of `telnet_disconnect` and then calls `telnet_connect`
- **THEN** a new connection opens and `telnet_status` stays `Connected` after the old task has ended

### Requirement: No line is written for a short time after a power-on command
After a `Command::DevicePowerOn` or `Command::PowerOn` on telnet while the state shows no zone on,
the connection SHALL write no other line for `TelnetConfig::power_on_hold` (0.5 s), because a
receiver that wakes up ignores lines that come too soon. Zero SHALL turn this off. A raw command
SHALL NOT start a hold, and HTTP requests SHALL NOT wait for it. The hold SHALL end with the
connection.

#### Scenario: Power on in standby
- **WHEN** all zones are off and a caller sends `PowerOn` and then `MV50`
- **THEN** `MV50` is written at least 0.5 s after `ZMON`

#### Scenario: Power on while a zone is on
- **WHEN** the main zone is on and a caller sends `PowerOn` for zone 2 and then `MV50`
- **THEN** `MV50` is written after the normal command interval

### Requirement: The telnet settings are checked before a connect
`TelnetConfig::check`, which `AvrBuilder::connect` also runs, SHALL refuse with
`Error::InvalidConfig`: a zero connect, write, keep-alive, `reconnect_min` or `answer_quiet` time,
`reconnect_min` above `reconnect_max`, `power_on_hold` above `keep_alive`, `signal_wait_min` above
`signal_wait_max`, and a `signal_check` that is not above `answer_quiet`. The `ConfigRule` in the
error names the broken rule, as the errors-and-config-checks capability says.

#### Scenario: A check time that is too short
- **WHEN** a caller sets `signal_check` to 2 s and `answer_quiet` to 2 s
- **THEN** `check` returns `Error::InvalidConfig` with
  `ConfigRule::TelnetSignalCheckNotAboveAnswerQuiet`

### Requirement: telnet_connect ends a wait to connect again
With feature `telnet`, a call of `Avr::telnet_connect` or `Avr::start` while the task waits to
connect again SHALL end that wait, but not before `TelnetConfig::reconnect_min` has passed since
the loss or the last try. `telnet_connect` SHALL return `Ok(())` without a wait for the try. If
the try fails, the next wait SHALL be twice the ended wait, up to `TelnetConfig::reconnect_max`.

#### Scenario: A remote wakes
- **GIVEN** the receiver was unreachable and the task waits 2 s after a failed try
- **WHEN** the receiver is reachable again and a caller calls `telnet_connect`
- **THEN** the task connects at once, not after the 2 s

#### Scenario: A call during the first wait
- **WHEN** the receiver closes the connection and a caller calls `telnet_connect` at once
- **THEN** the task still waits `reconnect_min` before it tries

#### Scenario: Calls in a loop
- **GIVEN** the port of the receiver is closed
- **WHEN** a caller calls `telnet_connect` again and again
- **THEN** the tries are at least `reconnect_min` apart

### Requirement: A call during a try counts for the next wait
With feature `telnet`, a call of `Avr::telnet_connect` or `Avr::start` while the task tries to
connect again SHALL end the wait after that try, if it fails, by the same rule. A call while the
task is connected SHALL change nothing, also not a later wait.

#### Scenario: A remote wakes while a try runs
- **GIVEN** the task tries to connect again and the try fails
- **WHEN** a caller called `telnet_connect` during that try
- **THEN** the next try comes `reconnect_min` after the failed try

#### Scenario: A call while connected
- **WHEN** a caller calls `telnet_connect` while connected, and the connection is then lost
- **THEN** the call does not shorten any wait after the loss

### Requirement: A short connection keeps the wait growing
With feature `telnet`, when a connection that the task opened after a wait ends before
`TelnetConfig::stable_after` has passed since it opened, the next wait SHALL be twice that wait,
up to `TelnetConfig::reconnect_max`. A connection that lasted at least `stable_after`, or the
first connection of the task, SHALL start the next wait at `reconnect_min`. The default
`stable_after` is zero, so every connection counts as long enough.

#### Scenario: A receiver that closes each connection at once
- **GIVEN** `stable_after` is 10 s
- **WHEN** the receiver accepts each connection and closes it at once
- **THEN** the waits before the connections are 0.5 s, 1 s, 2 s and more, up to `reconnect_max`

#### Scenario: A connection that lasts
- **GIVEN** `stable_after` is 10 s and the waits have grown
- **WHEN** a connection lasts 10 s or more and is then lost
- **THEN** the next wait is `reconnect_min`

#### Scenario: The default
- **GIVEN** `stable_after` is zero
- **WHEN** the receiver accepts each connection and closes it at once
- **THEN** each wait is `reconnect_min`
