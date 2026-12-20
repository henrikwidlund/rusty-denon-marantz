# Design

## Context

This is a backfill: the design describes the code as it is. See proposal.md for the scope.

Current State Analysis, measured at commit `aad53f3` (`main`):

- SSDP: `discover` and `discover_until` (`crates/denon-marantz/src/discovery.rs:302`, `:335`) share
  `search_ssdp` (`:349`). It sends from `local_addresses` (`:439`) or `DiscoveryConfig::interfaces`,
  one task per address (`search`, `:460`), and fetches each description in `describe` (`:520`).
  Bounds: `DATAGRAM_BYTES` 4096, `ANSWER_QUEUE` 32, `MAX_LOCATIONS` 64 (`:27`, `:30`, `:34`); up to
  8 Windows resets are skipped per address. `LocationPolicy` (`:43`), `DiscoveryConfig` (`:99`),
  `Probes` (`:139`), `DiscoveredReceiver` (`:178`), `sort_by_address` (`:431`).
- The SSDP messages are in the crate with no IO: `SearchTarget::ALL`, `MAX_WAIT_SECONDS` 2,
  `Response::parse`, `Location::parse` (`crates/denon-marantz-discovery/src/ssdp.rs:51`, `:24`,
  `:98`, `:165`). The default wait is `MAX_WAIT_SECONDS` plus 0.5 s.
- mDNS: `discover_mdns`, `discover_all`, `discover_all_until`
  (`crates/denon-marantz/src/discovery/mdns.rs:102`, `:122`, `:156`), `search_mdns` (`:240`),
  `receiver` (`:328`), `is_proven_receiver` (`:381`), `combine` and `join` (`:194`, `:215`),
  `MAX_SERVICES` 64 (`:20`). The service type and the address choice are in
  `crates/denon-marantz-discovery/src/mdns.rs` (`SERVICE_TYPE`, `Service::from_properties` at `:28`,
  `choose_address` at `:51`). The `mdns-sd` daemon runs a thread for each search and is shut down on
  drop.
- Identification: `identify`, `identify_on`, `ask_ports` (`crates/denon-marantz/src/identify.rs:75`,
  `:91`, `:105`), `CANDIDATES` (`:57`), `TypeProof` (`:29`). The test for an `AvrX` or `AvrX2016`
  receiver is `DeviceInfo::is_avr_x` (`crates/denon-marantz-proto/src/device_info.rs:460`) with the
  `CommApiVers` values 0210, 0220, 0250, 0300 and 0301 (matched as parts of the text) and the model
  parts; `is_av_receiver` (`:449`) and `is_old_model_page` (`:474`).
- The description parser: `DeviceDescription::parse` and `MANUFACTURERS`
  (`crates/denon-marantz-proto/src/device_description.rs:51`, `:19`). Brand rules:
  `Brand::from_code`, `Brand::from_manufacturer` (`crates/denon-marantz-proto/src/brand.rs:29`,
  `:55`). Ports and paths by type: `ReceiverType::port`, `description_port`, `description_path`
  (`crates/denon-marantz-proto/src/zone.rs:76`, `:95`, `:104`).
- Connect: `Avr::builder` (`crates/denon-marantz/src/avr.rs:1354`) removes brackets with
  `host::into_bare` (`crates/denon-marantz-shared/src/host.rs:15`); `AvrBuilder::connect`,
  `connect_in` (`avr.rs:3645`, `:3652`), `description` with `DESCRIPTION_TIMEOUT` 2 s (`:3849`,
  `:1161`), `detect_update_method` (`:3899`), `info_from` (`:3948`), `brand_and_name` (`:3994`),
  `assemble` (`:3740`). `Info` (`:350`), `Info::new` (`:504`), `Info::stable_id` (`:577`),
  `MissingId` (`:937`).
- Stored values: `AvrBuilder::known` (`avr.rs:3561`), `Avr::verify` (`:1508`); the start sends the
  check through a oneshot in `finish_reads` (`crates/denon-marantz/src/avr/start.rs:666`) and
  `Started::info_check` reads it (`start.rs:333`); `InfoCheck` (`start.rs:219`).
- Ids: `MacAddress`, `ReceiverIds::same`, `StableId`, `same_serial`
  (`crates/denon-marantz/src/ids.rs:20`, `:135`, `:165`, `:214`).
- Tests: 17 in `crates/denon-marantz/tests/discovery.rs` and 18 in `tests/identify.rs` (fake
  receivers over HTTP and UDP); unit tests: 7 in `discovery.rs`, 14 in `discovery/mdns.rs`, 18 in
  the discovery crate, 1 in `identify.rs`, 7 in `ids.rs`. Fuzz targets: `ssdp`, `mdns_address` and
  `device_xml` (device information and description).

## Goals / Non-Goals

**Goals:**

- Record how receivers are found, identified and known again, with every bound.

**Non-Goals:**

- What the listed features, ranges and queries mean for the offered values: see the
  receiver-capabilities capability.
- The start that follows the connect: see the start capability.
- HTTP limits and pacing of the requests: see the http-client-and-pacing capability.

## Decisions

### Identify in parallel, first proof wins

All candidate ports are asked at the same time, and the first answer that proves an `AvrX` or
`AvrX2016` receiver ends the wait (`6f4c129`). A receiver whose ports answer, but with nothing that
proves the type, is reported as `Avr` with `TypeProof::Failed`, and the type proof tells a program
that the type can be wrong (`3804fdf`, doc of `TypeProof::Failed`). The oldest receivers still
connect this way, as the type `Avr` on port 80 (doc of `identify`, `6f4c129`, `3804fdf`).
Alternatives considered: ask the ports one after the other. Rejected: it makes the connect slower
(`6f4c129`), because a port that does not answer costs a full timeout (reconstructed; not written
down at the time).

### The description is optional

The description adds only the brand, manufacturer, model, serial number, firmware and a fallback
friendly name. A receiver sometimes does not answer it, so it has a short time limit and one more
try that is not made after a timeout (`a335e1f`, `6f4c129`). Alternatives considered: fail the
connect. Rejected: the description is optional, and the receiver can be read without it (doc of
`DESCRIPTION_TIMEOUT` in `avr.rs`, `a335e1f`).

### Discovery keeps only Denon and Marantz AV receivers

Devices from the same makers, for example HEOS speakers, answer the same searches. A device is kept
only if its description names a supported maker, and it is dropped when `Deviceinfo.xml` says it is
not an AV receiver. Over mDNS, a device without a description is kept only when its type is proven
(docs of `discover` and `discover_mdns`, `147d664`).

### Locations are checked before they are fetched

Any device on the network can answer a search with any location. The library fetches only IP
addresses in local ranges by default, and a loopback address only from an answer that came from the
loopback address, so that a device on the network cannot make the client send requests to the
loopback address (`c091065`, doc of `LocationPolicy::LocalNetwork`).

### Typed values and stored values

`Info` and `DiscoveredReceiver` are non-exhaustive and are made by hand with `new`, see ADR 0019.
The caller stores `Info` and the stable id and connects from them with no request, see ADR 0021.

## Risks / Trade-offs

Failure Mode Analysis (discovery sockets, parsers of receiver input):

- [A device answers with a location on the internet or on this computer] → only local addresses;
  loopback only from loopback.
- [A device sends very many answers or locations] → at most 64 locations and 64 mDNS services per
  call; a queue of 32 answers; datagrams of at most 4096 bytes.
- [A description or `Deviceinfo.xml` is huge or malformed] → the HTTP size limit (256 KiB for
  discovery) and the XML parser; covered by the `device_xml` fuzz target.
- [Windows reports ICMP port unreachable as a reset] → up to 8 resets per address are skipped.
- [No multicast permission on macOS] → SSDP returns `Error::Network`; mDNS returns an empty list;
  `discover_all` returns the SSDP error when mDNS found nothing.
- [The description port does not answer] → 2 s limit, no second try after a timeout; connect goes on
  without it.
- [A receiver answers no candidate port in a usable way] → type `Avr` with `TypeProof::Failed` and a
  warning; `Info::stable_id` refuses to give an id.
- [A stored `Info` is out of date] → `Started::info_check` and `Avr::verify` report the change; a
  short failure gives `Error::NothingRead`, not a change, as the receiver-identification
  requirement "A short failure is not a change" says.
- [A link-local IPv6 address with a zone] → not supported; mDNS leaves IPv6 link-local addresses
  out.

Bounds:

| Bound | Value | When exceeded |
|---|---|---|
| SSDP wait | 2.5 s (`DiscoveryConfig::wait`) | the search ends; running fetches finish |
| Description locations per search | 64 | new locations are skipped |
| mDNS services and addresses per call | 64 each | new ones are skipped |
| SSDP answer queue | 32 | the socket task waits |
| SSDP datagram | 4096 bytes | the rest is cut (on Windows the address stops reading) |
| Windows resets per address | 8 | the address stops reading |
| Discovery HTTP request | 5 s, 256 KiB (`HttpConfig::description`) | description: the device is skipped (over mDNS unless its type is proven); `Deviceinfo.xml`: the type is not proven |
| Device description at connect | 2 s, one more try unless it timed out | connect goes on |

## Migration Plan

Nothing to migrate. Verification target: the unit tests and the tests with fake receivers named
above, which CI runs with all features; clippy, the build checks and the doc tests, which CI runs
for each feature set of its loop, among them `discovery`, `mdns` and `serde`; the fuzz targets
`ssdp`, `mdns_address` and `device_xml`. Discovery and connect ran on a tested receiver; Marantz
receivers and receivers without `AppCommand` are tested with captured files and fake receivers only
(README, "Not tested").

## Open Questions

None.
