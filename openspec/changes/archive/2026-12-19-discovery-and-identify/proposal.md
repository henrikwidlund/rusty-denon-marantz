# Proposal

## Why

Before a program can read or control a receiver, it must find it on the network, find out which kind
of receiver it is, and know it again after its address changed. Receivers differ by age: the newest
answer on port 8080 and list their features in `Deviceinfo.xml`, older ones answer on port 80, and
the oldest have no `Deviceinfo.xml` at all (docs of `identify` and `TypeProof`). This change records
how the library finds receivers and identifies them today, so that later changes have a base.

## What Changes

Backfill of existing behavior, measured at `aad53f3`. No code changes.

- SSDP discovery (`discover`, `discover_until`, `DiscoveryConfig`), with the rules for which answers
  are used and which devices are kept.
- mDNS discovery with the `mdns` feature (`discover_mdns`, `discover_all`, `discover_all_until`),
  and how its results are joined with those of SSDP.
- Identification at connect (`AvrBuilder::connect`, `identify`, `identify_on`, `TypeProof`), the
  optional device description, the update method, brand and name.
- Connect from stored values (`AvrBuilder::known`) and the checks of stored values (`Avr::verify`,
  `Started::info_check`).
- The ids of a receiver (`ReceiverIds`, `MacAddress`, `StableId`, `MissingId`), blank ids as `None`,
  and `Info::new`.

## Capabilities

### New Capabilities

- `discovery`: finding receivers on the local network with SSDP and mDNS.
- `receiver-identification`: the type, ports, brand, names and ids of a receiver, connect from
  stored values, and the check of stored values.

### Modified Capabilities

None.

## Impact

- Protocols: SSDP `M-SEARCH` on UDP 239.255.255.250:1900 and the UPnP device description
  (`/description.xml` on port 8080, `/upnp/desc/aios_device/aios_device.xml` on port 60006); mDNS
  service `_heos-audio._tcp.local.`; `GET /goform/Deviceinfo.xml` on port 80 or 8080; one
  `AppCommand.xml` request for the friendly name; the main zone page for receivers without
  `AppCommand`. Proof: the Denon and Marantz protocol specifications and captures of tested
  receivers. All requests are reads.
- Receivers: all Denon and Marantz AV receivers with a network port. Receivers without
  `Deviceinfo.xml` are identified as the type `Avr` and read over the status pages.
- Features: `discovery` (SSDP), `mdns` (mDNS, turns on `discovery`), `serde` (stored values). The
  identification needs `http`.
- Dependencies, all already in use: `socket2` and `if-addrs` for the SSDP sockets, `mdns-sd` for
  mDNS (feature `mdns`), `quick-xml` for the XML documents, `hyper` for HTTP. Their licenses pass
  `deny.toml`.
