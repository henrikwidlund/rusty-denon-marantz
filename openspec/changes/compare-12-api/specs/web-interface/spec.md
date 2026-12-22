## ADDED Requirements

### Requirement: Two sets of pages give the pages that both have
With the `http` feature, `WebPages::intersection` and the `&` operator SHALL give the set of the
pages that are in both sets, and `&=` SHALL keep in a set only the pages that the other set has
too. Two sets with no page in common SHALL give the empty set.

#### Scenario: One shared page
- **WHEN** one set has the video signal page and the system settings page, and the other has the
  system settings page and the audio channels page
- **THEN** the result has only the system settings page

#### Scenario: No shared page
- **WHEN** one set has the video signal page and the other has the audio channels page
- **THEN** the result is empty
