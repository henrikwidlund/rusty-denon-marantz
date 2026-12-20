## MODIFIED Requirements

### Requirement: A lost connection is opened again with growing waits
After a lost connection the task SHALL wait `TelnetConfig::reconnect_min` (0.5 s), then try to
connect, except as the requirements "A short connection keeps the wait growing" and "telnet_connect
ends a wait to connect again" say. After each failed try it SHALL double the wait, up to
`TelnetConfig::reconnect_max` (30 s), and try again until it works or the task is stopped.

#### Scenario: The receiver restarts
- **WHEN** the receiver closes the connection and its port is closed for some seconds
- **THEN** the task tries again with waits of 0.5 s, 1 s, 2 s and more, and connects when the port
  is open

## ADDED Requirements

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
