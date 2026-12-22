## MODIFIED Requirements

### Requirement: The position moves forward while the player plays
The client SHALL keep the last position and the time it came. While the player plays, the position
at a later time SHALL be that position plus the time since then, not past the length when the length
is known. A position taken from the state SHALL move forward by itself.

#### Scenario: Four seconds later
- **WHEN** the position is 10 s of a 200 s song that plays and 4 s pass with no event
- **THEN** the position at that time is 14 s
