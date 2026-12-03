# Changelog

All notable changes to this project are listed in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- `denon-marantz`: async client to monitor and control Denon and Marantz AV
  receivers.
- `denon-marantz-proto`: protocol without I/O for the receivers: telnet,
  AppCommand XML, the web interface and the state.
- `denon-marantz-discovery`: SSDP and mDNS helpers without I/O to find the
  receivers.
- `denon-marantz-heos`: async client for the HEOS CLI.
- `denon-marantz-heos-proto`: protocol without I/O for the HEOS CLI.
- `denon-marantz-shared`: internal helpers of `denon-marantz` and
  `denon-marantz-heos` (TCP connect, write and close, host names,
  deadlines, helpers of the background tasks).

[Unreleased]: https://github.com/henrikwidlund/rusty-denon-marantz/commits/main
