## MODIFIED Requirements

### Requirement: A call while the task runs opens nothing
With feature `telnet`, a call of `Avr::telnet_connect` while the task runs, also while it connects
again, SHALL open no second connection.

#### Scenario: Two connects
- **WHEN** a caller calls `telnet_connect` twice
- **THEN** the receiver sees one connection

## ADDED Requirements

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
