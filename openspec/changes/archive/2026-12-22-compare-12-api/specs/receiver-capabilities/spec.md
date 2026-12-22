## ADDED Requirements

### Requirement: CommApiVers is given as a number
`Info::comm_api_number` (feature `http`) and `DeviceInfo::comm_api_number` SHALL give `CommApiVers`
as a number: the text without the spaces around it, read as a decimal number up to 65535. They
SHALL give none when the receiver sent no version, or the text is not such a number. The function
`comm_api_number` SHALL read a text by the same rule, and the spec generation SHALL come from the
same number.

#### Scenario: A current receiver
- **WHEN** `Deviceinfo.xml` gives `CommApiVers` `0301`
- **THEN** `comm_api_number` gives 301

#### Scenario: Spaces around the version
- **WHEN** the text is ` 300 `
- **THEN** `comm_api_number` gives 300

#### Scenario: A text that is not a number
- **WHEN** the text is `none`, `abc`, empty or `70000`
- **THEN** `comm_api_number` gives none and the generation is `SpecGeneration::Unknown`
