## ADDED Requirements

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
