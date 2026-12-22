# heos-protocol Specification

## Purpose

Builds the command lines of the HEOS CLI and reads the lines that a HEOS device sends, without
IO, so that any client can use the protocol and nothing a device sends can panic it.

## Requirements

### Requirement: The byte stream is split into lines
The HEOS line decoder SHALL end a line at each line feed, remove one carriage return before it,
skip empty lines, and join a line that comes in several reads. A line longer than 256 KiB (the
carriage return counts) SHALL be dropped whole, and the line after it SHALL be read as usual.
Bytes that are not valid UTF-8 SHALL become U+FFFD.

#### Scenario: A line in two reads
- **WHEN** the decoder gets `{"heos": {` and then `"command": "system/heart_beat"}}\r\n`
- **THEN** it gives one line without the carriage return

#### Scenario: A line that is too long
- **WHEN** the decoder gets a line of 300 KiB and then a short line
- **THEN** it drops the long line and gives the short line

### Requirement: Commands are written as CLI lines
Each command SHALL be written as `heos://<group>/<command>`, then its arguments as
`?name=value&name=value`, then CR LF. The name of a command SHALL be the name that its answer
carries. The CLI port SHALL be 1255.

#### Scenario: Read the play state
- **WHEN** the play state of player 1 is asked for
- **THEN** the line is `heos://player/get_play_state?pid=1\r\n`

### Requirement: Command values are checked before they are written
A command with a value that breaks one of the rules below SHALL be refused, and nothing SHALL be
written. An out-of-range error SHALL name the value for a range that ends before it starts, an empty
list of queue ids, a quick select outside 1 to 6, preset 0, a volume above 100 or a volume step
outside 1 to 10. An input name or URL that is empty or has a control character SHALL give an
invalid-text error.

#### Scenario: A quick select out of range
- **WHEN** quick select 7 is to be played
- **THEN** the command is refused as out of range and no line is written

#### Scenario: A URL with a line break
- **WHEN** a stream URL has a line feed in it
- **THEN** the command is refused as invalid text, so no second command can start

### Requirement: Stream URLs are sent as given
The URL of `play_stream` SHALL be sent as given, as the last argument, because the device does
not decode it.

#### Scenario: A URL with a query
- **WHEN** the URL `http://192.0.2.10/a?x=1&y=2` is played on player 1
- **THEN** the line ends with `&url=http://192.0.2.10/a?x=1&y=2\r\n`

### Requirement: Input names are encoded
In the input name of `play_input`, `&`, `=` and `%` SHALL be sent as `%26`, `%3D` and `%25`.

#### Scenario: An input name with an ampersand
- **WHEN** the input `inputs/a&b` is played
- **THEN** the line has `input=inputs/a%26b`

### Requirement: Values in the message part are decoded
In the `message` part of answers and events, values SHALL be decoded for `%26`, `%3D` (also
`%3d`) and `%25` only; any other `%` sequence SHALL stay as it is. Text in the JSON payload, for
example a song name, SHALL be used as the device sends it.

#### Scenario: An encoded value
- **WHEN** a message has `text=a%26b%41`
- **THEN** the value of `text` is `a&b%41`

### Requirement: An answer has a status
An answer SHALL be under process when its message has `command under process`, a success when
its result is `success`, and a failure otherwise. A failure SHALL carry the error code from
`eid` (a code the specification does not list is kept as its number), the `text` (empty when
missing) and the system error number from `syserrno`.

#### Scenario: A busy device
- **WHEN** an answer has the result `fail` and the message `eid=13&text=Processing previous command`
- **THEN** the status is a failure with the code for "processing previous command" and that text

#### Scenario: A slow command
- **WHEN** an answer to `browse/browse` has the message `command under process&sid=1028`
- **THEN** the status is under process, not a result

### Requirement: Events are typed or kept by name
A line whose command starts with `event/` SHALL be an event. The events of the specification
(sources, players and groups changed, player state, now playing changed, progress, playback
error, queue changed, repeat mode, shuffle mode, user changed) SHALL be typed. Any other event,
also the volume events, SHALL be kept with its name and its message as received.

#### Scenario: A volume event
- **WHEN** the device sends `event/player_volume_changed` with `pid=1&level=20&mute=off`
- **THEN** the event is kept by the name `player_volume_changed` with that message

#### Scenario: An unknown play state
- **WHEN** the device sends `event/player_state_changed` with `pid=1&state=unknown`
- **THEN** the event has player 1 and no play state

### Requirement: Answers have readers for their values
An answer SHALL have readers for the play state, the play mode (repeat and shuffle), the volume
level, the mute state and the item count. The play state reader SHALL give no play state for
`unknown`. The volume reader SHALL accept only a level from 0 to 100, and the mute reader only `on`
or `off`. A missing or other value SHALL give an error that
names the field. A missing or not valid count SHALL give none.

#### Scenario: A volume level above 100
- **WHEN** an answer to `player/get_volume` has `level=101`
- **THEN** the volume reader gives an error that names `level`

### Requirement: Values from the device are accepted in more forms
Ids and numbers SHALL be read from a JSON number or from a string with a number, with spaces
around it ignored. An optional number or id that is not valid SHALL count as missing. A required
field of the message part that is missing or not valid SHALL give an error that names the field;
a required payload field that is not valid SHALL give a JSON error. A JSON `null` in an optional
text SHALL count as empty or missing; in a required name it SHALL give a JSON error.

#### Scenario: A player id as text
- **WHEN** a player in the list of players has `"pid": "1"`
- **THEN** its id is 1

#### Scenario: An optional number that is not valid
- **WHEN** a player has `"lineout": "abc"`
- **THEN** the player is read and its line out type is not known

### Requirement: The now playing payload can be empty
The payload of `get_now_playing_media` SHALL give no item when it is missing or has no media
type. It SHALL give an error when it is not a JSON object or when a text has the wrong JSON
type. An item whose song, station, album, artist and image URL are all blank SHALL count as
empty.

#### Scenario: Nothing plays
- **WHEN** the payload is `{}`
- **THEN** there is no item and no error

### Requirement: The allowed controls follow the specification table
The transport controls allowed for an item SHALL follow the table of the HEOS CLI specification:
stations of Deezer, Napster, Pandora and Rhapsody allow all but previous; stations of
iHeartRadio, SiriusXM, TuneIn and the aux inputs allow only play and stop; items that are not
stations, other stations and items of an unknown source allow all controls.

#### Scenario: A TuneIn station
- **WHEN** a station of TuneIn plays
- **THEN** play and stop are allowed, and pause, next and previous are not

### Requirement: The event path does not allocate
Decoding lines that arrive whole in one read, parsing them and parsing the progress, play state,
now playing, queue, repeat, shuffle and volume events SHALL not allocate when no value is
encoded or escaped.

#### Scenario: Progress events
- **WHEN** a recorded progress event is decoded and parsed
- **THEN** no allocation is counted

### Requirement: The now playing answer allocates only to skip nested values
When it parses without an error and no text in it is escaped or given as a number, the answer to
`get_now_playing_media` SHALL allocate only to skip a list or object that lies inside the payload or
inside another list or object, such as the objects in the filled `options` list of a station.

#### Scenario: A song with an empty options list
- **WHEN** a recorded song answer with a flat payload and an empty `options` list is parsed
- **THEN** no allocation is counted

### Requirement: The text of a JSON error does not quote the line
The `Display` text of a JSON error SHALL show only the line and column of the problem, and not the
message of the JSON parser, because that message can quote a value of the line, such as a title or
a player name. The error SHALL keep that message in a field for a program that wants it.

#### Scenario: A text where a list must be
- **WHEN** a line has the text "Private Song" where a list must be
- **THEN** the text of the error is "invalid JSON at line 1, column N" without "Private Song", and
  its field has the parser message

### Requirement: An item tells if it has text
`NowPlaying::has_text` SHALL be true when the song, the station, the album or the artist of the
item is not blank. A text is blank when it is empty or has only spaces. The image URL SHALL NOT
count. An item counts as empty, as the requirement "The now playing payload can be empty" says,
when `has_text` is false and the image URL is blank.

#### Scenario: Only an artist
- **WHEN** the item has the artist `A` and no other text
- **THEN** `has_text` is true

#### Scenario: Only an image URL
- **WHEN** the item has an image URL, and its song, station, album and artist are blank
- **THEN** `has_text` is false and the item does not count as empty
