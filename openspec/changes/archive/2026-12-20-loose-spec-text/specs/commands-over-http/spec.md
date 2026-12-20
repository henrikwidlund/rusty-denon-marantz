## MODIFIED Requirements

### Requirement: Analog tuner tuning commands read the tuner page
With the `http` feature and the default `AvrBuilder::follow_up_read`, `TunerCommand::Frequency`,
`FrequencyUp`, `FrequencyDown`, `Band`, `Preset`, `PresetUp`, `PresetDown` and `LetteredPreset`
sent over HTTP SHALL cause a read of the tuner band and frequency while the main zone plays the
tuner. The other tuner commands (tuning mode, leaving or storing a preset, DAB settings, HD Radio)
SHALL NOT cause one.

#### Scenario: A set frequency
- **GIVEN** the main zone plays the tuner
- **WHEN** a program sets a tuner frequency over HTTP
- **THEN** a read of the tuner page follows the command

#### Scenario: A stored preset
- **GIVEN** the main zone plays the tuner
- **WHEN** a program stores a tuner preset over HTTP
- **THEN** no read of the tuner page follows the command

#### Scenario: A tuner command with another source
- **GIVEN** the main zone plays `GAME`
- **WHEN** a program steps the tuner frequency up over HTTP
- **THEN** the tuner page is not read

## REMOVED Requirements

### Requirement: The tuner page is read only while the tuner plays
**Reason**: The requirement "Analog tuner tuning commands read the tuner page" holds the same rule
and names every tuner command that reads the page, also the preset commands, which this text left
out. One rule has one requirement.
**Migration**: None needed. The behavior is the same.
