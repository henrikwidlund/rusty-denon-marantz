## ADDED Requirements

### Requirement: The text of a JSON error does not quote the line
The `Display` text of a JSON error SHALL show only the line and column of the problem, and not the
message of the JSON parser, because that message can quote a value of the line, such as a title or
a player name. The error SHALL keep that message in a field for a program that wants it.

#### Scenario: A text where a list must be
- **WHEN** a line has the text "Private Song" where a list must be
- **THEN** the text of the error is "invalid JSON at line 1, column N" without "Private Song", and
  its field has the parser message
