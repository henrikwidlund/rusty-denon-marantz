## ADDED Requirements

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

## REMOVED Requirements

### Requirement: A set frequency and a lettered preset are not read back
**Reason**: The two commands were left out of the tuner read by mistake. They read the tuner page
now, as the other analog tuner commands do.
**Migration**: None needed. A program that read the tuner state itself after these commands can stop
doing so.
