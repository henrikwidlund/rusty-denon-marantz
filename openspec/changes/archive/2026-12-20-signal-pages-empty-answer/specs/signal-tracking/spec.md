## MODIFIED Requirements

### Requirement: refresh_signal_pages fails only when nothing was read
With feature `http`, when `Avr::refresh_signal_pages` read nothing, it SHALL fail with the error of
a request that did not reach the receiver or of a probe of the web interface port, else with
`Error::NothingRead`. An `AppCommand0300.xml` answer SHALL count as read only when it has an item
that is not an error item; an answer with only error items or no items SHALL NOT count. A channels
page skipped because of the answer SHALL NOT count by itself.

#### Scenario: Pages without values
- **WHEN** the receiver has no `AppCommand0300.xml`, each page request reaches the receiver, and no
  page has a value that can be read
- **THEN** `refresh_signal_pages` returns `Error::NothingRead`

#### Scenario: An AppCommand0300 answer without values
- **GIVEN** the last start got the channels from `AppCommand0300.xml`
- **WHEN** `AppCommand0300.xml` gives an answer with no items, and the video page has no value that
  can be read
- **THEN** `refresh_signal_pages` returns `Error::NothingRead`, the channels page is not read, and
  the state keeps the old channels
