# errors-and-config-checks Specification

## Purpose

Gives a program errors it can act on without matching each variant, and settings that are
checked before anything is sent, so that a wrong value fails early and a retry is safe.

## Requirements

### Requirement: Errors are typed and open for new kinds
Each public crate that returns errors (`denon-marantz`, `denon-marantz-proto`,
`denon-marantz-heos` and `denon-marantz-heos-proto`) SHALL have its own error type with one
variant per kind of failure, and the error types, the config rule types and the argument types
SHALL be non-exhaustive.

#### Scenario: A match on the error
- **WHEN** a program matches on the error of `denon-marantz`
- **THEN** it needs a wildcard arm, because the type is non-exhaustive

### Requirement: The client error carries the HEOS error
The error of `denon-marantz` SHALL carry the HEOS error inside when the feature `heos` is on.

#### Scenario: A HEOS failure through an Avr
- **WHEN** `Avr::heos_connect` fails because the HEOS port refuses the connection
- **THEN** the error is the HEOS variant, with the HEOS network error inside

### Requirement: An error names the failed request
`Error::request` SHALL give the request of an error that comes from a request, for example the
HTTP method and URL, the telnet or HEOS connect step, a telnet send or answer wait, the resolve
of the HEOS host, the SSDP search or an mDNS step, or the HEOS command name. For other errors it
SHALL give none. The HEOS cases need the feature `heos`.

#### Scenario: A refused HEOS connect
- **WHEN** `Avr::heos_connect` fails because the HEOS port of 192.0.2.10 refuses the connection
- **THEN** `Error::request` gives `connect 192.0.2.10:1255`

### Requirement: An error says if the request surely was not sent
`is_not_sent` SHALL be true only when the request surely did not reach the receiver: the connection
could not be opened, telnet or HEOS (feature `heos`) is not open, or too many lines or commands
wait. As an exception, a not-connected error that ends the first read of a HEOS connect or a
`Heos::refresh` gives true, although reads may have been sent. It SHALL be false for a reset, a
closed connection or a timeout after the connect, a TLS error, and errors that are not about the
connection.

#### Scenario: A refused connect
- **WHEN** an HTTP command fails because the receiver refuses the TCP connection
- **THEN** `is_not_sent` is true, so the command can be sent again without running it twice

#### Scenario: No answer in time
- **WHEN** an HTTP request was sent and no answer came within the request time limit
- **THEN** `is_not_sent` is false

### Requirement: Helpers group errors by what the caller does
The error of `denon-marantz` SHALL have `is_transient` (another try can work), `is_timeout`,
`is_network`, `is_unreachable` (timeout or network), `is_not_connected` (telnet not open),
`is_rejected` (an HTTP error status or a failed HEOS command), `is_status`, `is_forbidden` (HTTP
403), `is_invalid_response`, `is_not_possible` (the item does not allow it) and
`is_invalid_config`. The checks for timeouts, network errors, rejections and invalid answers
SHALL include HEOS (feature `heos`).

#### Scenario: A lost connection
- **WHEN** an HTTP request fails because the receiver resets the connection
- **THEN** `is_network`, `is_unreachable` and `is_transient` are true

### Requirement: Helpers say what the caller must change
`is_invalid_input` SHALL be true when a value from the caller cannot be sent (text, a number out
of range, an unknown name, a bad request, a bad reset key, also for HEOS with `heos`).
`is_blocked` SHALL be true when another setting or the main zone power stops the call.
`is_state_unknown` SHALL be true when a needed value is not read yet. `is_unsupported` SHALL be
true when the receiver, the zone or the way does not have the function. Nothing SHALL have been
sent in all these cases.

#### Scenario: A volume out of range
- **WHEN** a program sets the main zone volume to +20 dB
- **THEN** the call fails, `is_invalid_input` is true and no line is sent

#### Scenario: HEOS on an older receiver
- **WHEN** `Avr::heos_connect` is called on a receiver without HEOS
- **THEN** `is_unsupported` is true

### Requirement: The HEOS client has the same helpers
The HEOS client error SHALL have `is_not_connected`, `is_not_sent`, `is_timeout`, `is_network`,
`is_transient`, `is_rejected`, `is_invalid_response`, `is_invalid_input`, `is_not_possible`,
`is_state_unknown` and `is_invalid_config`. `is_transient` SHALL be true for timeouts, network
errors, no connection, a full queue, and a failure with error 13 or 16.

#### Scenario: A busy HEOS device
- **WHEN** a HEOS command fails twice with error 16
- **THEN** both `is_transient` and `is_rejected` are true

#### Scenario: A full queue
- **WHEN** a HEOS command fails because 256 commands wait
- **THEN** `is_not_sent` and `is_transient` are true

### Requirement: Out of range values are named
A number that a typed command cannot take SHALL give an out-of-range error that names the value:
mostly an argument kind with a text, such as "delay time" or, for HEOS, "volume step". A volume in
dB outside -80 to +18, a tone level, a containment amount and a Dirac slot have their own variant
with the number and its range; a volume above the highest volume of the zone gives the argument
kind. The rules for command text are in the telnet-protocol and heos-protocol capabilities.

#### Scenario: A delay time out of range
- **WHEN** a program sets a delay time that the receiver does not take
- **THEN** the error text is "delay time is out of range"

### Requirement: Settings are checked before anything is sent
`AvrBuilder::connect`, `identify`, `identify_on`, `HttpClient::new` and `Pacer::new` (feature
`http`), the discovery functions (features `discovery` and `mdns`) and `Heos::connect_with`
SHALL check their settings first, and SHALL fail with an invalid-config error, before any
request, when a setting is not valid. Each config SHALL have a public `check` that gives the
same result.

#### Scenario: A zero time
- **WHEN** a program with the feature `telnet` connects with a telnet keep-alive time of 0
- **THEN** `AvrBuilder::connect` fails with an invalid-config error and sends no request

### Requirement: An invalid config names the broken rule
The invalid-config error SHALL hold one rule with a text. The rules SHALL be the ones that the
other capabilities list: telnet (telnet-connection); HTTP, adaptive pacing and HTTPS
(http-client-and-pacing); the reads after commands (commands-over-http); the web interface ports
(web-interface); the probe list (receiver-identification, "The candidate list can be set"); with
the feature `heos`, the HEOS rules (heos-client) and the HEOS retry rules (heos-in-avr).

#### Scenario: Adaptive pacing
- **WHEN** a program sets an adaptive pacing with a minimum rate above the maximum rate
- **THEN** the check fails with the rule "min_rate must not be above max_rate"

### Requirement: Configs start from a default
The config types (`TelnetConfig` with the feature `telnet`; `HttpConfig`, `Adaptive` and
`FollowUpRead` with `http`; `DiscoveryConfig` with `discovery`; `HeosConfig`; and `HeosRetry`
with `heos`) SHALL be non-exhaustive and SHALL have a default that passes its check, so that a
program starts from the default and sets the fields it needs.

#### Scenario: Change one field
- **WHEN** a program takes `HttpConfig::default()` and sets a shorter request time limit
- **THEN** the config passes its check

### Requirement: Huge times do not overflow
A time from a config or a caller that is too large to add to the clock SHALL count as no limit
(about 30 years) and SHALL not panic. Waits that double SHALL stop at their maximum without an
overflow.

#### Scenario: The largest duration
- **WHEN** a program sets the HEOS command time limit to `Duration::MAX` and sends a command
- **THEN** the command waits for its answer with no time limit and nothing panics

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
