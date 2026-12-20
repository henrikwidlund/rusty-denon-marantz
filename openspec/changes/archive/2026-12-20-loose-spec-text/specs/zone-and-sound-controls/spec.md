## MODIFIED Requirements

### Requirement: Remote keys by brand
`press` (feature `http`) SHALL give `Error::Unsupported` for a key that the brand or zone lacks.
`press_denon_code` SHALL give `Error::NumberOutOfRange` above 4 digits and `Error::Unsupported` on
Marantz. `press_marantz_code` SHALL give `Error::InvalidCommand` for text that is empty, not only
digits or too long for one line, and `Error::Unsupported` on Denon. Both SHALL check the brand
first. The receiver-capabilities requirement "Setter checks come in a fixed order" puts these checks
last.

#### Scenario: A Denon key on a Marantz receiver
- **WHEN** the caller calls `press_denon_code(945)` on a Marantz receiver
- **THEN** the call gives `Error::Unsupported` and nothing is sent

#### Scenario: A Marantz key code that is too long
- **WHEN** the caller calls `press_marantz_code` with 130 digits on a Marantz receiver
- **THEN** the call gives `Error::InvalidCommand` and nothing is sent
