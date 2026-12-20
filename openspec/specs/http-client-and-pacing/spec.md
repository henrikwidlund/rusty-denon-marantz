# http-client-and-pacing Specification

## Purpose

Sends HTTP requests to a receiver with time and size limits, spaces them so that the receiver and
other clients do not get too many requests at once, lets commands go before reads, and tells a
caller whether a failed request may have reached the receiver.

Scenarios assume the default config, telnet not open and a build with the features that the
requirement names, unless a GIVEN says otherwise.

## Requirements

### Requirement: HTTP settings have defaults and named bases
With the `http` feature, `HttpConfig::default()` SHALL give a connect time of 2 s, a time of 15 s
for a whole request, answers up to 4 MiB, an idle time of 30 s, adaptive pacing and no new connect
try. `HttpConfig::web_interface()` SHALL give 1 s, 5 s, 256 KiB and a fixed 50 ms spacing;
`HttpConfig::description()` (the default of `DiscoveryConfig::http`) 5 s and 256 KiB.

#### Scenario: The base of the web interface
- **WHEN** a program reads `HttpConfig::web_interface()`
- **THEN** it has a connect time of 1 s, a request time of 5 s, 256 KiB and a fixed 50 ms spacing

### Requirement: HTTP settings are checked
With the `http` feature, `HttpConfig::check` SHALL refuse a zero connect time, request time or size
with `ConfigRule::HttpZeroValue`.

#### Scenario: A zero request time
- **WHEN** a program sets `request_timeout` to zero and calls `HttpClient::new`
- **THEN** it gets `Err(Error::InvalidConfig(ConfigRule::HttpZeroValue))`

### Requirement: A program can send its own requests
With the `http` feature, `HttpClient::new(host, port, config)` SHALL make a client for plain HTTP
that does not connect yet. The host can be an IPv6 address with or without brackets; a host that is
not valid SHALL give `Error::InvalidRequest`. `get`, `post`, `get_parsed` and `post_parsed` SHALL
return the body of a successful answer, or the parsed value, with the pacing and limits of the
config.

#### Scenario: Read the device information
- **WHEN** a program calls `get_parsed` for `/goform/Deviceinfo.xml` with a function that parses the
  body into an owned `DeviceInfo`, on a client for port 8080
- **THEN** it gets `Ok(..)` with the parsed device information, or `Err(Error::Protocol { .. })`
  naming the request if the body cannot be parsed

### Requirement: Every request has a time limit
With the `http` feature, each request SHALL end within `HttpConfig::request_timeout`, the connect
included. The wait for the pacer and for commands SHALL NOT count. A request that runs out of time
SHALL give `Error::Timeout` with the request and the limit.

#### Scenario: The receiver does not answer
- **WHEN** the receiver accepts the connection but sends no answer for 15 s
- **THEN** the request gives `Err(Error::Timeout { .. })`, and `Error::is_unreachable` is true

### Requirement: Failed answers have typed errors
With the `http` feature, an answer with status 403 SHALL give `Error::Forbidden`, another status
that is not a success `Error::Status` with the code, and a body above `max_response_bytes`
`Error::ResponseTooLarge`. An answer that cannot be read, or a TLS error, SHALL give
`Error::InvalidResponse`. A connect that takes longer than `connect_timeout` SHALL give
`Error::Timeout`. A connection that is refused, reset or closed before the answer SHALL give
`Error::Network`.

#### Scenario: The connection closes before the answer
- **WHEN** the receiver closes the connection after the request and before the answer
- **THEN** the request gives `Err(Error::Network { .. })`, which is unreachable but not "not sent"

### Requirement: A caller can tell if a failed request was not sent
With the `http` feature, `Error::is_not_sent` of an HTTP request follows the rule of the
errors-and-config-checks capability. A connect that ran past `connect_timeout` SHALL count as not
sent, and a `request_timeout` that ends during a connect SHALL count as sent.

#### Scenario: Nothing listens on the port
- **WHEN** the connection to the receiver is refused
- **THEN** the error is `Error::Network { .. }` and `is_not_sent` is true

### Requirement: A connection that cannot be built is tried again within a set time
With the `http` feature, with `HttpConfig::connect_retry` above zero, a request whose connection
cannot be built SHALL be tried again after 50 ms, then after a pause that doubles up to 250 ms,
until `connect_retry` ends, and always within `request_timeout`. A request that was sent SHALL never
be sent again, and a TLS error SHALL NOT be tried again. The default zero SHALL NOT try again.

#### Scenario: The network comes up after a wake
- **GIVEN** `connect_retry` is 5 s
- **WHEN** the first connects fail for 1 s and then one works
- **THEN** the request is sent once and its answer is returned

### Requirement: Fixed pacing spaces the starts of requests
With the `http` feature, with `Pacing::Fixed`, the starts of two requests of one `HttpClient` SHALL
be at least `interval` apart. Each client keeps its own spacing, also when two clients ask the same
port. A request that comes after a pause SHALL go at once. A request whose call is dropped while
it waits SHALL NOT delay the next one.

#### Scenario: Three requests at once
- **GIVEN** a fixed interval of 50 ms
- **WHEN** three requests are started at the same time
- **THEN** they start at 0, 50 and 100 ms

### Requirement: An `Avr` uses one HTTP client on its port
With the `http` feature, the requests that an `Avr` sends on the port it connected on SHALL share
one client and its pacing, apart from the `Deviceinfo.xml` reads of the connect and of
`Avr::verify`, the device description and the web interface.

#### Scenario: Commands and the read after them
- **GIVEN** `Pacing::Fixed` with an interval of 50 ms
- **WHEN** a program sends two volume commands over HTTP
- **THEN** the starts of the two commands and of the read after them are at least 50 ms apart

### Requirement: Adaptive pacing follows the answer time of the receiver
With the `http` feature, with `Pacing::Adaptive`, the rate SHALL start at `initial_rate` and follow
`k` divided by an average of the answer times, where the newest time has the weight `alpha`, kept
between `min_rate` and `max_rate`. Answers of 2 s or more SHALL NOT count. The rate SHALL change at
most once per `adjust_interval`, and only by more than `threshold` of the old rate.

#### Scenario: A slow receiver
- **GIVEN** the default adaptive settings
- **WHEN** the answers take 400 ms for longer than 10 s
- **THEN** the rate falls to 5 requests per second, the lowest rate

### Requirement: A program can use the pacer on its own
With the `http` feature, `Pacer::new(pacing)` checks the pacing first, as the
errors-and-config-checks requirement "Settings are checked before anything is sent" says.
`Pacer::wait` SHALL wait until a request may be sent, and take the slot when the
wait ends. `Pacer::record_latency` SHALL report the answer time, which only adaptive pacing uses,
and `Pacer::interval` SHALL give the current least time between requests.

#### Scenario: Fixed pacing
- **GIVEN** `Pacer::new(Pacing::Fixed { interval })` with 100 ms
- **WHEN** a program calls `wait` twice in a row
- **THEN** the second call returns 100 ms after the first

### Requirement: Adaptive pacing has defaults
With the `http` feature, `Adaptive::default()` SHALL give an initial rate of 25, a minimum of 5 and
a maximum of 100 requests per second, `k` of 2, an adjust interval of 10 s, a threshold of 0.2 and
`alpha` of 0.2.

#### Scenario: The default rate
- **WHEN** a program reads `Adaptive::default()`
- **THEN** `initial_rate` is 25, `min_rate` is 5 and `max_rate` is 100

### Requirement: Adaptive settings are checked
With the `http` feature, `Adaptive::check` SHALL refuse rates or `k` not above zero, a minimum above
the maximum, an initial rate outside them, `alpha` not above 0 or above 1, and a threshold or
interval not above zero.

#### Scenario: An initial rate above the maximum
- **WHEN** `initial_rate` is 200 and `max_rate` is 100
- **THEN** `check` gives `Err(Error::InvalidConfig(ConfigRule::AdaptiveInitialRateOutOfRange))`

### Requirement: Commands over HTTP go before reads
With the `http` feature, one `Avr` SHALL send its HTTP commands one at a time, in call order. A read
(`AppCommand`, status pages, web interface) SHALL wait while a command waits or runs, and for the
background pause after the last one ended, as the start capability says. The read after a command
waits for the commands, not for the pause (commands-over-http capability), and the reads of "Some
reads of verify do not wait for commands" wait for neither. A read that has started SHALL NOT be
stopped.

#### Scenario: A command during the start
- **WHEN** a program sends a volume command over HTTP while the start reads the web interface pages
- **THEN** the command is sent before the next page, and the next page waits 250 ms after the
  command ended

### Requirement: Some reads of verify do not wait for commands
With the `http` feature, `Avr::verify` SHALL read `Deviceinfo.xml` on its own client, which does not
wait for commands. When the read gives another port than the one in `Avr::info`, its other reads
SHALL use another own client that does not wait either.

#### Scenario: A command during verify
- **WHEN** a program sends a command over HTTP while `Avr::verify` starts
- **THEN** the `Deviceinfo.xml` read of `verify` does not wait for the command

### Requirement: Telnet commands do not hold HTTP reads back
With the `http` and `telnet` features, a command on telnet SHALL NOT make HTTP reads wait.

#### Scenario: A volume command on telnet during the start
- **WHEN** a program sends a volume command on telnet while the start reads the web interface pages
- **THEN** the next page is asked without the background pause

### Requirement: The web interface can use HTTPS
With the `https` feature, a web interface port of 443 or one that ends in 443, for example 10443,
SHALL use HTTPS and accept any certificate, because receivers use self-signed ones. The TLS
handshake SHALL count in `request_timeout`.

#### Scenario: A self-signed certificate
- **GIVEN** a build with the `https` feature
- **WHEN** the web interface on port 10443 sends a self-signed certificate
- **THEN** the page is read over HTTPS

### Requirement: An HTTPS port without the feature is refused
Without the `https` feature, a web interface port of 443 or one that ends in 443, set with
`AvrBuilder::web_interface_port`, SHALL make `connect` fail with `ConfigRule::HttpsFeatureOff`.

#### Scenario: The feature is off
- **GIVEN** a build without the `https` feature
- **WHEN** a program calls `AvrBuilder::web_interface_port(10443)` and connects
- **THEN** `connect` returns `Err(Error::InvalidConfig(ConfigRule::HttpsFeatureOff))` and sends
  nothing
