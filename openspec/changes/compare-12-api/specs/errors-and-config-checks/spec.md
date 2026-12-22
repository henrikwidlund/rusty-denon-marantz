## ADDED Requirements

### Requirement: The HEOS client error tells if the device is busy
`is_busy` of the HEOS client error SHALL be true only for a failure that the device answered with
error 13 or 16 (busy). For such an error `is_transient` and `is_rejected` SHALL be true too. For
any other error, also one where another try can work (a timeout, a network error, no connection,
a full queue), `is_busy` SHALL be false.

#### Scenario: A busy device
- **WHEN** a HEOS command fails twice with error 16
- **THEN** `is_busy`, `is_transient` and `is_rejected` are true

#### Scenario: A full queue
- **WHEN** a HEOS command fails because 256 commands wait
- **THEN** `is_transient` is true and `is_busy` is false

#### Scenario: Another failure of the device
- **WHEN** a HEOS command fails with error 2
- **THEN** `is_rejected` is true and `is_busy` is false
