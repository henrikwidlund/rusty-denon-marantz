# heos-in-avr Specification

## Purpose

Lets a program that uses an `Avr` play and watch what the HEOS player of the receiver plays,
without a second connect step and without a wait at the start. All requirements here need the
feature `heos` of `denon-marantz`.

## Requirements

### Requirement: Only receivers with HEOS open HEOS
With the feature `heos`, a receiver SHALL count as a receiver with HEOS when `Info::has_heos` is
true (its `CommApiVers` is 0301 or higher, as the receiver-capabilities capability says). On
other receivers, the HEOS status SHALL be "not supported", and `Avr::heos_connect` SHALL fail
with an error that says the receiver has no HEOS and send nothing.

#### Scenario: A receiver of 2015
- **WHEN** `Avr::heos_connect` is called for a receiver with `CommApiVers` 0300
- **THEN** it fails with the error "the receiver has no HEOS" and no connection is opened

### Requirement: The start opens HEOS in the background
With the feature `heos` and the HEOS start option on (the default), the start SHALL open HEOS in the
background on a receiver with HEOS. Neither the start nor its waits SHALL wait for HEOS. The start
report SHALL say whether HEOS was turned off, not supported, started, already open or being opened;
a stopped start reports it as the start capability says.

#### Scenario: A start with HEOS
- **WHEN** a program starts an `Avr` of a receiver with HEOS
- **THEN** the start returns when the start capability says, reports HEOS as started, and HEOS is
  connecting

#### Scenario: HEOS turned off
- **WHEN** the start options turn HEOS off
- **THEN** the report says that HEOS was turned off and no HEOS connection is opened

### Requirement: A failed start connect is tried again
With the feature `heos`, when the HEOS connect of the start fails, the status SHALL become failed
with the kind of the failure, `Avr::heos_start_error` SHALL give the error, and the start SHALL try
again after 1, 2, 5, 10 and 30 s, then every 30 s, until a connect works or another call ends the
tries, as the requirements "The program can open HEOS", "The program can close HEOS" and "Dropping
the Avr closes HEOS" say. `AvrBuilder::heos_retry` SHALL change the waits or turn the tries off.

#### Scenario: The receiver is not ready
- **WHEN** the HEOS port refuses the first three connects and accepts the fourth
- **THEN** the start tries after 1, 2 and 5 s, and the status becomes connecting and then ready

### Requirement: The retry settings are checked
With the feature `heos`, `HeosRetry::check` SHALL refuse empty waits with
`ConfigRule::HeosRetryNoWaits`, and a zero wait or `fast_interval` with
`ConfigRule::HeosRetryZeroTime`.

#### Scenario: No waits
- **WHEN** a program sets `HeosRetry` with no waits and calls `HeosRetry::check`
- **THEN** it gets `Err(Error::InvalidConfig(ConfigRule::HeosRetryNoWaits))`

### Requirement: Early network faults are tried again fast
With the feature `heos`, in the first 3 s after the start (`HeosRetry::fast_window`), a connect
that fails because the receiver is not reachable or the host name is not resolved SHALL be tried
again after 50 ms (`HeosRetry::fast_interval`), and these tries SHALL not count for the waits.

#### Scenario: Right after a wake-up
- **WHEN** the network is not ready for 1 s after the start
- **THEN** the start tries HEOS every 50 ms and connects without a warning in the log

### Requirement: The first slow failure of the start logs a warning
With the feature `heos` and the tries of the start on (the default), the first failed HEOS
connect of the start that is not a fast try SHALL log a warning. Fast tries and later failures
SHALL log at debug level. With `AvrBuilder::heos_retry` set to `None`, a failed start connect
SHALL log no warning.

#### Scenario: The port refuses three times
- **WHEN** the HEOS port refuses the start connect three times
- **THEN** the log has one warning "HEOS connect failed, trying again" and two debug lines

### Requirement: The next try is known while the start waits
With the feature `heos`, `Avr::heos_next_try` SHALL give the time of the next try of the start
while it waits after a failed connect. It SHALL be set before the status becomes failed and stay
set while the status is failed and the start tries again. It SHALL be none while a try runs,
after a connect worked, after `Avr::heos_disconnect`, and when the start does not try again.

#### Scenario: Read with the status
- **WHEN** the HEOS port refused the start connect and the status is failed, with default tries
- **THEN** `Avr::heos_next_try` gives a time about 1 s later

### Requirement: The program can open HEOS
With the feature `heos`, `Avr::heos_connect` SHALL open HEOS and keep it open, connect again after a
loss, do nothing while it is open, and wait for a connect that runs. On a receiver with HEOS, a
failed call SHALL return its error, set the status to failed, and not try again. A call that opens
HEOS SHALL end the tries of the start.

#### Scenario: Close and open again
- **WHEN** a program calls `Avr::heos_disconnect` and then `Avr::heos_connect`
- **THEN** the status becomes disconnected, then connecting, then ready again

### Requirement: The program can close HEOS
With the feature `heos`, `Avr::heos_disconnect` SHALL stop the tries of the start and close
HEOS with the graceful close of the tcp-connections capability. With a client that the program
keeps, the close SHALL run in the background without a wait.

#### Scenario: Close during the start tries
- **WHEN** a program calls `Avr::heos_disconnect` while the start waits to try HEOS again
- **THEN** the start does not try again and the status is disconnected

### Requirement: The player of the receiver is found
With the feature `heos`, when HEOS is open, the status SHALL be ready with the player id of the
player whose address is an address of the receiver host, else of the player whose serial number
is the serial number of the receiver. Serial numbers SHALL be compared without outer white
space; a blank one SHALL never match. For this match, the addresses of a host name SHALL be
looked up once per connect, within the connect time limit. Until a player matches, the status
SHALL be "waiting for player".

#### Scenario: Match by serial number
- **WHEN** the host is an IPv6 address, HEOS lists the player by IPv4, and the serial numbers match
- **THEN** the status is ready with that player

#### Scenario: The device finds its player late
- **WHEN** HEOS lists no player of the receiver right after a wake-up and lists it 10 s later
- **THEN** the status is "waiting for player" and then ready

### Requirement: The status can be watched
With the feature `heos`, `Avr::watch_heos_status` SHALL report each change of the HEOS status:
not supported, disconnected, connecting, waiting for player, ready with a player id, or failed
with the kind of the failure (not resolved, unreachable, refused, timeout, other). A lost
connection SHALL show as connecting while the client connects again.

#### Scenario: A lost connection
- **WHEN** the HEOS connection is lost while the status is ready
- **THEN** the status becomes connecting and then ready again after the reconnect

### Requirement: The player is used through the Avr
With the feature `heos`, `Avr::heos` SHALL give the player while the status is ready. Its calls
SHALL fail with a not-connected error after `Avr::heos_disconnect`, after a shutdown through a
kept client, or after the drop of the `Avr`. A call with a value that cannot be sent SHALL fail
as invalid input also then.

#### Scenario: A bad quick select after disconnect
- **WHEN** a program kept the player, calls `Avr::heos_disconnect`, and then plays quick select 7
- **THEN** the call fails as invalid input, not as not connected

### Requirement: The program can use the HEOS client directly
With the feature `heos`, `HeosPlayer::client` SHALL give the HEOS client of the `Avr` for calls
that the player does not have. A shutdown of that client SHALL end the HEOS connection of the
`Avr`: the status SHALL become disconnected, and `Avr::heos_connect` SHALL open a new one.

#### Scenario: A shutdown of the kept client
- **WHEN** a program calls `shutdown` on the client from `HeosPlayer::client`
- **THEN** the HEOS status becomes disconnected

### Requirement: A player for a client of the program
With the feature `heos`, `HeosPlayer::of` SHALL give a player for a client that the program owns.
The HEOS status of the `Avr` and `Avr::heos_disconnect` SHALL not change it.

#### Scenario: A disconnect of the Avr
- **WHEN** a program has a player from `HeosPlayer::of` and calls `Avr::heos_disconnect`
- **THEN** the calls of that player still reach its client

### Requirement: Transport calls check the controls of the item
With the feature `heos`, play-pause, next and previous of the player SHALL fail as not possible,
and send nothing, when the item that plays does not allow the control.

#### Scenario: Pause a station that cannot pause
- **WHEN** a TuneIn station plays and the program calls play-pause
- **THEN** the call fails as not possible and nothing is sent

### Requirement: Repeat and shuffle are set one at a time
With the feature `heos`, setting only the repeat mode or only the shuffle mode of the player SHALL
keep the other mode, and SHALL fail as state unknown, sending nothing, while the other mode is not
read yet.

#### Scenario: Shuffle before the play mode is read
- **WHEN** the program sets only the shuffle mode before the play mode of the player is read
- **THEN** the call fails as state unknown and nothing is sent

### Requirement: The changes of the players span reconnects
With the feature `heos`, `Avr::heos_changes` SHALL give the changes of the HEOS players of each
connection, also after a disconnect and a new connect. The changes of the first read after a start
try or `Avr::heos_connect` opens HEOS SHALL not be passed on; a program reads the state when the
status becomes ready. The changes after the HEOS client connects again by itself SHALL be passed on.

#### Scenario: One subscription, two connections
- **WHEN** a program subscribes once, HEOS is closed and opened again, and a player starts
- **THEN** the subscription gets the play state change

### Requirement: Lost changes are sent again as values
With the feature `heos`, when the library itself loses changes of the players, `Avr::heos_changes`
SHALL send the players, and for each player its play state, what plays, position, play mode and
queue.

#### Scenario: Changes lost inside the library
- **WHEN** the library loses changes between the HEOS client and `Avr::heos_changes`
- **THEN** the subscription gets the players and, for each player, all five values

### Requirement: The program can ask if HEOS plays in the main zone
With the feature `heos`, `Avr::heos_in_use` SHALL be true only while there is a player, the main
zone is on, its source plays network audio, and the player plays, is paused, or shows an item
with text. A stopped player SHALL give false, also when it keeps its last item.

#### Scenario: Bluetooth after HEOS
- **WHEN** the main zone is on, the source is Bluetooth, and the stopped player keeps its song
- **THEN** HEOS is not in use

### Requirement: Volume and mute stay on telnet and HTTP
With the feature `heos`, the HEOS part of an `Avr` SHALL not read, keep or set the volume and
mute. They SHALL come from telnet and HTTP, because on a tested receiver one HEOS player serves
all zones and its volume does not map to one zone.

#### Scenario: A volume change
- **WHEN** the main zone volume changes on a receiver with telnet and HEOS open
- **THEN** the change comes from telnet and no HEOS volume value is kept

### Requirement: HEOS settings are checked at the connect
With the feature `heos`, `AvrBuilder::connect` SHALL refuse HEOS settings that break a rule of the
heos-client requirement "The settings check refuses zero times", and retry settings that break a
rule of the requirement "The retry settings are checked". The check comes before any request, as
the errors-and-config-checks capability says.

#### Scenario: A zero HEOS time
- **WHEN** a program gives HEOS settings with a connect time of 0 and calls `AvrBuilder::connect`
- **THEN** the connect fails with an invalid config error and no request is sent

### Requirement: Dropping the Avr closes HEOS
With the feature `heos`, dropping the `Avr` SHALL stop the tries of the start and stop the HEOS
client, which closes its connections as the heos-client capability says. On a receiver with HEOS,
the status SHALL become disconnected.

#### Scenario: Drop while the start waits
- **WHEN** the `Avr` is dropped while the start waits for its next HEOS try
- **THEN** no more tries are made
