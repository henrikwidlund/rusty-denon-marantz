# heos-client Specification

## Purpose

Keeps the state of the players of one HEOS device, reports each change, and sends playback
commands, over connections that come back by themselves after a loss.

## Requirements

### Requirement: The settings have safe defaults
`HeosConfig::default()` SHALL give port 1255, 5 s to connect, 5 s to write a line, 15 s for an
answer, 60 s for a slow answer, 250 ms before a command is sent again after a busy answer, 30 s
idle before a heartbeat, reconnect waits from 1 s to 600 s, and 200 ms from a now playing event
to its read. The config starts from its default, as the errors-and-config-checks capability says.

#### Scenario: Another port
- **WHEN** a caller takes the default config and sets the port to 1256
- **THEN** the config passes its check and all other values are the defaults

### Requirement: The settings check refuses zero times
`HeosConfig::check` SHALL refuse a zero connect, write, command or keep-alive time or reconnect
minimum with `ConfigRule::ZeroTime`, and a reconnect minimum above the maximum with
`ConfigRule::ReconnectMinAboveMax`.

#### Scenario: A reconnect minimum above the maximum
- **WHEN** a caller sets `reconnect_min` to 10 s and `reconnect_max` to 5 s
- **THEN** `check` gives `Err(Error::InvalidConfig(ConfigRule::ReconnectMinAboveMax))`

### Requirement: The connect returns after the first read
`Heos::connect` and `Heos::connect_with` check the settings first, as the errors-and-config-checks
capability says. They SHALL open a command connection and an
event connection, register for change events on the event connection, read the players and, for each
player, the play state, what plays and the play mode, and return when that is read. They SHALL fail
when the players cannot be read.

#### Scenario: A device with one player
- **WHEN** a caller connects to a device that lists one player
- **THEN** the call returns, and the state has the player, its play state, item and play mode

#### Scenario: Nothing listens
- **WHEN** the device refuses the connection
- **THEN** the call fails with a network error that says nothing was sent

### Requirement: The host can be a name or an address
The host SHALL be a host name or an IP address. An IPv6 address SHALL work with or without
brackets. A link-local IPv6 address with a zone is not supported.

#### Scenario: IPv6 with brackets
- **WHEN** a caller connects to `[2001:db8::10]`
- **THEN** the client connects to `2001:db8::10` and reports that host without brackets

### Requirement: Commands are sent one at a time
Commands SHALL be written one at a time on the command connection: the next one SHALL be written
after the answer to the one before. An answer SHALL be matched to the written command by its
command name. A line for another command SHALL be ignored.

#### Scenario: Two callers at once
- **WHEN** two callers send a command at the same time
- **THEN** the second command is written after the answer to the first one

### Requirement: Waiting commands are bounded
A command of a caller SHALL fail at once with a queue-full error and SHALL not be sent when 256
entries wait in the queue to be written: commands of callers, reads of the client and open
`Heos::refresh` calls count; the command that waits for its answer and a command held after a busy
answer do not. A caller SHALL wait while 64 requests wait for the task.

#### Scenario: A full queue
- **WHEN** 256 commands wait to be written and a caller sends one more
- **THEN** the call fails with a queue-full error and the command is not sent

### Requirement: A command whose caller stopped waiting is not written
A command whose caller stopped waiting before it was written SHALL not be written.

#### Scenario: A dropped call
- **WHEN** a caller drops the future of a command while an earlier command waits for its answer
- **THEN** the dropped command is never written

### Requirement: A missing answer ends the session
When the answer to a command does not come within `command_timeout`, the caller SHALL get a
timeout error that says the command may have been sent. The client SHALL then close both
connections and connect again, so that a late answer is not taken for the answer to the next
command.

#### Scenario: A silent device
- **WHEN** the device does not answer `player/get_queue` within 15 s
- **THEN** the caller gets a timeout error with `sent` true, and the client connects again

### Requirement: A slow command gets more time
Each "command under process" answer SHALL give the command `command_timeout` again, but not past
`slow_command_limit` after the command was written. A limit below `command_timeout` SHALL give
no extra time.

#### Scenario: Reading the HEOS Favorites
- **WHEN** the device sends "command under process" for `browse/browse` at 10 s, the result at 20 s
- **THEN** the caller gets the result and the session goes on

### Requirement: A busy device gets the command once more
When the device answers a command with error 13 or 16 (busy), the client SHALL write the same
command once more after `busy_retry`, before the commands that wait, and write no other command
during that wait. If the device is still busy, the caller SHALL get the failure. With
`busy_retry` set to `None`, each command SHALL be written once.

#### Scenario: Busy once
- **WHEN** the device answers a command with `eid=16` and then answers the second send with success
- **THEN** the caller gets the success, and the commands that waited are written after it

#### Scenario: The caller stopped waiting
- **WHEN** the caller drops the future during the wait after a busy answer
- **THEN** the command is not written again

#### Scenario: The session ends during the wait
- **WHEN** the connection is lost during the wait after a busy answer
- **THEN** the caller gets the busy failure

### Requirement: Idle connections send heartbeats
When the command connection has no traffic for `keep_alive` and no command waits, the client
SHALL send `system/heart_beat` on it. When the event connection gets no data for `keep_alive`,
the client SHALL send a heartbeat on it, and when there is still no data after `keep_alive`
again, the client SHALL count the connections as lost.

#### Scenario: A device that stops sending
- **WHEN** the event connection gets nothing for 60 s with the default settings
- **THEN** the client counts the connections as lost and connects again

### Requirement: The client connects again by itself
After a lost connection the status SHALL become disconnected, and the client SHALL wait
`reconnect_min` and connect again, doubling the wait after each failed try up to
`reconnect_max`. After a connect it SHALL read the players and their state again.

#### Scenario: The device restarts
- **WHEN** the device closes both connections and is back 5 s later
- **THEN** the client connects again, the status becomes connected, and the state is read again

### Requirement: A call without a connection fails at once
A call while there is no connection SHALL fail at once with a not-connected error, so that it is not
sent late. The command is checked first: a command that breaks a rule of the heos-protocol
requirement "Command values are checked before they are written" SHALL fail with an invalid-command
error also then.

#### Scenario: A command while the client waits to connect
- **WHEN** a caller sends a command while the client waits to connect again
- **THEN** the call fails at once with a not-connected error and the command is never written

### Requirement: Waiting commands fail when the connection is lost
When the connection is lost, the command that waits for its answer SHALL fail with a
disconnected error, because the device may have run it. The commands that wait to be written
SHALL fail with a not-connected error, because they were not sent. A command held after a busy
answer SHALL fail with that busy failure.

#### Scenario: A lost connection with two commands
- **WHEN** the connection is lost while one command waits for its answer and one to be written
- **THEN** the first fails with a disconnected error and the second with a not-connected error

### Requirement: A refused register ends the session
When the device refuses to register for change events, the client SHALL end the session and
connect again, because the state would be old without events. The wait before that connect SHALL
double with each refusal in a row, from `reconnect_min` up to `reconnect_max`. A refusal during
the connect call can make the call fail.

#### Scenario: Two refusals in a row
- **WHEN** the device refuses the register twice in a row
- **THEN** the client waits `reconnect_min` before the first new connect and twice that next

### Requirement: The state of each player is kept
The client SHALL keep, for each player, the player details, the play state, what plays, the
position and the time it was taken, and the repeat and shuffle modes. Of players with the same
id, the first SHALL be kept. Without a connection, the last values SHALL stay. Answers to reads
of the state and to `set_play_mode` SHALL change the state too.

#### Scenario: A player listed twice
- **WHEN** the list of players has two entries with id 1
- **THEN** the state has one player with id 1, from the first entry

### Requirement: Each change is reported once
The client SHALL publish one change for each value that changed (players, play state, what plays,
position, play mode) and none when a kept value stays the same. Queue changes, playback errors and
failed reads of the players SHALL be published each time.

#### Scenario: The same play state again
- **WHEN** the device reports `play` for a player that plays
- **THEN** no change is published

### Requirement: A slow subscriber of the changes is told that it lagged
A subscriber that has more than 256 changes it has not read SHALL lose the oldest ones and be told
that it lagged.

#### Scenario: 257 changes not read
- **WHEN** a subscriber has not read 257 changes
- **THEN** its next read tells that it lagged, and then it gets the newer changes

### Requirement: What plays is read after its event
On a now playing event, the client SHALL clear the position of the player and read what plays
after `now_playing_delay`. Several now playing events in that time SHALL give one read.

#### Scenario: A burst of events
- **WHEN** the device sends three now playing events for one player within 100 ms
- **THEN** the client reads what plays once

### Requirement: An item with no text counts as no item
An item of what plays that counts as empty, as the heos-protocol capability says, SHALL give the
player no item.

#### Scenario: AirPlay starts
- **WHEN** what plays is an item with an empty song, station, album, artist and image URL
- **THEN** the player has no item until the device sends the title

### Requirement: The list of players is read again when it changes
On `players_changed` or `groups_changed`, the client SHALL read the list of players again; a
read that already waits SHALL not be added twice.

#### Scenario: A group change
- **WHEN** the device sends `event/groups_changed`
- **THEN** the client reads the players again and publishes a change if a player has another group

### Requirement: The queues count as changed after a reconnect
After a reconnect, the client SHALL publish a queue change for each player once the players are
read, because the queues may have changed while there was no connection.

#### Scenario: A reconnect with two players
- **WHEN** the client connects again to a device with two players
- **THEN** it publishes a queue change for each of the two players after the players are read

### Requirement: A failed read of the players is tried again
When the list of players cannot be read, the list SHALL stay as it was, the change "players not
read" SHALL be published, and the client SHALL read the list again after a wait that starts at
`reconnect_min` and doubles up to 30 s. A `reconnect_min` above 30 s SHALL stay as it is.

#### Scenario: A failed read
- **WHEN** the device answers `player/get_players` with a failure
- **THEN** the old list stays, the change is sent, and by default the list is read again 1 s later

### Requirement: The position moves forward while the player plays
The client SHALL keep the last position and the time it came. While the player plays, the position
at a later time SHALL be that position plus the time since then, not past the length when the length
is known. A position taken from the state SHALL move forward by itself, and in whole seconds SHALL
be rounded to the nearest second, but not past the length in whole seconds, rounded down, when the
length is at least 1 s.

#### Scenario: Four seconds later
- **WHEN** the position is 10 s of a 200 s song that plays and 4 s pass with no event
- **THEN** the position at that time is 14 s

### Requirement: The position follows the play state
A stop or a play state that is not known SHALL clear the position. When a player starts or ends
playing, the position SHALL be set to the position at that time, so that a pause is not counted.
New media from an answer SHALL clear only a position from a connection before.

#### Scenario: A track change
- **WHEN** a now playing event comes, then a progress event of the new item, then the media answer
- **THEN** the player keeps the position from the progress event

### Requirement: A progress value out of range is skipped
A progress value above 2147483647 ms SHALL be skipped.

#### Scenario: A negative position
- **WHEN** a progress event has `cur_pos=4294937296`
- **THEN** the event is skipped and the position stays as it was

### Requirement: The state can be read again on request
`Heos::refresh` SHALL read the players and their state again and SHALL return when all is read.
It SHALL fail when the players cannot be read, or when there is no connection or it ends.

#### Scenario: Refresh without a connection
- **WHEN** a program calls `Heos::refresh` while the client is not connected
- **THEN** the call fails with a not-connected error

### Requirement: A stopped player hides its last item
A stopped player SHALL keep its last item in the state, but the current media of the player
SHALL be none while it is stopped. While the play state is not known, the item SHALL be shown.

#### Scenario: Stopped after a song
- **WHEN** a player stops after a song
- **THEN** the state still has the song and the current media is none

### Requirement: The events are passed on as received
`Heos::events` SHALL give each event that it can parse as the device sends it, also events the
client does not use, such as the volume events and the user change with the account name.

#### Scenario: A volume event
- **WHEN** the device sends `event/player_volume_changed`
- **THEN** a subscriber of the events gets it by name with its message

### Requirement: Subscriptions end with the client
The changes, the events and the watch of the players SHALL close when the task of the client
ends. The status SHALL stay readable after that.

#### Scenario: After a shutdown
- **WHEN** the client is shut down and its task has ended
- **THEN** a receiver of the changes is closed and the status reads disconnected

### Requirement: The client can be stopped and closed
`Heos::shutdown` SHALL stop the task, also while other references exist, and later calls fail at
once, as the requirement "A call without a connection fails at once" says. `Heos::close` SHALL also
wait for the task, which waits for the graceful close of each connection that the tcp-connections
capability gives.

#### Scenario: Close
- **WHEN** a caller closes the client
- **THEN** the call returns when the task has ended, after at most 1 s for the device to close

### Requirement: Dropping the client closes in the background
Dropping the client SHALL stop the task, which closes the connections in the background while the
runtime runs.

#### Scenario: A dropped client
- **WHEN** a caller drops the client and the runtime keeps running
- **THEN** the connections close without a reset

### Requirement: A player is found by its address
`Heos::player_by_ip` SHALL give the player whose IP address is the given one. An IPv4-mapped
IPv6 address SHALL match its IPv4 address. A player that the device does not list yet SHALL come
later with a change of the players.

#### Scenario: A mapped address
- **WHEN** a caller looks for `::ffff:192.0.2.10` and a player has the address `192.0.2.10`
- **THEN** that player is found

### Requirement: Lists come in pages
The queue and the HEOS Favorites SHALL be read one page per call, with the items and the total
count when the device sends it. An answer without a payload SHALL give an empty list. The device
sends no event when the HEOS Favorites change, so the client SHALL not cache them.

#### Scenario: An empty queue
- **WHEN** the device answers `player/get_queue` with no payload
- **THEN** the caller gets a page with no items

### Requirement: The client does not keep the volume
The client SHALL have no volume or mute calls and SHALL not keep volume or mute in the state.

#### Scenario: A volume event
- **WHEN** the device sends `event/player_volume_changed`
- **THEN** the state of the player has no volume value and no change is published

### Requirement: Any command can be sent
`Heos::send` SHALL send any command of the protocol crate, for example the volume commands for
other HEOS devices, and return its answer.

#### Scenario: Set the volume of another device
- **WHEN** a caller sends `player/set_volume` with level 20 through `Heos::send`
- **THEN** the command is written and the caller gets the answer
