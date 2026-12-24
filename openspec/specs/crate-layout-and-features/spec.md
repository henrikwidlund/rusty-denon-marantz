# crate-layout-and-features Specification

## Purpose

Says which crates the library has, what each one does, which feature flags turn on which parts,
and on which Rust versions and platforms it builds, so that a program takes only what it needs.

## Requirements

### Requirement: Six crates with fixed roles
The workspace SHALL have six crates: `denon-marantz` (the async client), `denon-marantz-proto`
(the receiver protocol), `denon-marantz-discovery` (SSDP and mDNS messages),
`denon-marantz-heos` (the async HEOS client), `denon-marantz-heos-proto` (the HEOS protocol) and
`denon-marantz-shared` (internal helpers of the two async crates).

#### Scenario: Most programs need one crate
- **WHEN** a program depends on `denon-marantz`
- **THEN** it has the common types at the top, the receiver protocol types in
  `denon_marantz::proto`

### Requirement: The protocol crates do no IO
`denon-marantz-proto`, `denon-marantz-heos-proto` and `denon-marantz-discovery` SHALL only build and
parse messages: they SHALL open no socket, start no task and read no clock (a time is passed in by
the caller). Sockets, time limits and retries SHALL be in `denon-marantz` and `denon-marantz-heos`,
which share the TCP and time helpers of `denon-marantz-shared`.

#### Scenario: A parser in a test
- **WHEN** a test gives recorded receiver lines to the telnet decoder of the protocol crate
- **THEN** it gets the parsed messages without a network or a runtime

### Requirement: The shared crate has no stable API
`denon-marantz-shared` SHALL be documented as internal, with no stable API and no feature flags,
and SHALL tell programs not to use it directly.

#### Scenario: Its documentation
- **WHEN** a developer opens the documentation of `denon-marantz-shared`
- **THEN** it says that the API is not stable and that the crate is not for direct use

### Requirement: Features turn on the parts of the client
`denon-marantz` SHALL have the features `telnet`, `http` and `discovery` on by default, and
`https`, `mdns`, `heos`, `sensitive-logs` and `serde` off by default. `telnet`, `discovery`,
`heos`, `mdns` and `https` SHALL turn on `http`, and `mdns` SHALL turn on `discovery`. `Avr`
SHALL need `http`.

#### Scenario: HEOS only with HTTP
- **WHEN** a program turns on only the feature `heos`
- **THEN** it builds with `http` and `heos` and without telnet and discovery

#### Scenario: No features
- **WHEN** a program turns off all features of `denon-marantz`
- **THEN** it gets the protocol types, the error type and the id types, and no `Avr`

### Requirement: One dependency gives the HEOS crates
With `heos`, `denon_marantz::heos` SHALL give the HEOS client crate, and `denon_marantz_heos::proto`
SHALL give the HEOS protocol crate, so one dependency is enough.

#### Scenario: The HEOS protocol through the client
- **WHEN** a program depends only on `denon-marantz` with `heos`
- **THEN** it can name the HEOS protocol types as `denon_marantz::heos::proto`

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

### Requirement: The other crates have few features
`denon-marantz-proto` SHALL have one feature, `serde`, off by default. `denon-marantz-heos`
SHALL have one feature, `sensitive-logs`, off by default. `denon-marantz-heos-proto`,
`denon-marantz-discovery` and `denon-marantz-shared` SHALL have no features. The `serde` feature
of `denon-marantz` SHALL turn on the one of `denon-marantz-proto`, and `sensitive-logs` SHALL
turn on the one of `denon-marantz-heos` when `heos` is on.

#### Scenario: Logs with HEOS
- **WHEN** a program turns on `heos` and `sensitive-logs` of `denon-marantz`
- **THEN** `sensitive-logs` of `denon-marantz-heos` is on too

### Requirement: Rust version
The crates SHALL use Rust edition 2024 and SHALL build with the minimum Rust version in
`rust-version` of the workspace, 1.100.

#### Scenario: The minimum Rust version
- **WHEN** CI checks the workspace with all features and all targets on Rust 1.100
- **THEN** the check passes

### Requirement: Platforms
The crates SHALL support Linux, macOS and Windows on x64 and arm64, and SHALL build for aarch64
Linux with the size-optimized `embedded` profile.

#### Scenario: The embedded build
- **WHEN** CI builds `denon-marantz` with the `embedded` profile for `aarch64-unknown-linux-gnu`
- **THEN** the build passes

### Requirement: Published packages leave out test data
The packages of `denon-marantz`, `denon-marantz-proto`, `denon-marantz-heos` and
`denon-marantz-heos-proto` SHALL leave out their test folders, and the two protocol crates also
their benches, because the tests use captures of receivers and files of other crates of the
workspace.

#### Scenario: The package of the protocol crate
- **WHEN** the package of `denon-marantz-proto` is built
- **THEN** it has no `tests` and no `benches` folder

### Requirement: Every crate is MIT licensed and can be published
Every crate under `crates/` SHALL be MIT licensed and SHALL pass a publish dry run in CI. The fuzz
crate is not published and has no license field.

#### Scenario: The publish dry run
- **WHEN** CI runs `cargo publish --dry-run` for the workspace
- **THEN** it passes for every crate

### Requirement: The fuzz crate has its own lock file
The fuzz targets SHALL be a separate workspace with its own lock file, SHALL not be published,
and SHALL use only the three protocol crates.

#### Scenario: The fuzz targets build alone
- **WHEN** CI checks the fuzz crate with its own manifest and lock file
- **THEN** clippy runs on the fuzz targets without the tokio crates of the workspace

### Requirement: Lints block unsafe code and unwrap
The workspace SHALL forbid `unsafe` code and non-ASCII names, warn on `unwrap`, missing docs and
the pedantic, nursery and cargo lint groups, and CI SHALL turn warnings into errors.

#### Scenario: An unwrap
- **WHEN** a change calls `unwrap` in a library crate
- **THEN** clippy in CI fails

### Requirement: Lints block direct TCP calls
Clippy SHALL block the direct TCP connect calls of tokio and std and the write, flush and shutdown
calls of tokio without a time limit; the timed helpers of the shared crate SHALL be used instead.

#### Scenario: A direct connect
- **WHEN** a change calls `tokio::net::TcpStream::connect` in a library crate
- **THEN** clippy in CI fails with the hint to use the shared connect helper

### Requirement: Dependency licenses and sources are checked
The audit workflow SHALL check the dependencies of both lock files with cargo audit and cargo
deny. Cargo deny SHALL allow only the licenses MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception,
BSD-3-Clause, ISC, Unicode-3.0 and Zlib, NCSA only for `libfuzzer-sys` of the fuzz crate, and
only the crates.io registry.

#### Scenario: A GPL dependency
- **WHEN** a change adds a dependency under a license that is not in the list
- **THEN** the cargo deny step of the audit workflow fails
