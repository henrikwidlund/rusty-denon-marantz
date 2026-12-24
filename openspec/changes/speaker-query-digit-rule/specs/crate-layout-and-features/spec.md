## MODIFIED Requirements

### Requirement: Each feature set builds alone
Each of the feature sets none, `telnet`, `http`, `https`, `discovery`, `mdns`, `telnet,http`,
`serde`, `http,serde`, `heos` and `telnet,heos` of `denon-marantz` SHALL pass clippy, build
without the dev-dependencies, pass its doc tests and build its docs without a warning, and CI
SHALL check each of them.

#### Scenario: A feature set breaks
- **WHEN** a change makes `denon-marantz` with only `heos` fail to build
- **THEN** the CI step for the feature sets fails

#### Scenario: A doc link to an item of a feature that is off
- **WHEN** a doc comment that is built without `telnet` links to an item that needs `telnet`
- **THEN** the CI step for the feature sets fails
