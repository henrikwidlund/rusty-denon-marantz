# Proposal

## Why

A program that uses the library has to repeat four small rules of the library, and can get them
wrong:

- `CommApiVers` is public only as text (`0301`). To compare it, a program parses the text itself,
  and its rule can differ from the rule that the spec generation uses.
- To tell a busy HEOS device from other errors where another try can work, a program matches
  `Error::Failed` and the two busy error codes itself.
- `WebPages` tells if two sets share a page, but does not give the shared pages.
- `NowPlaying::is_empty` also counts the image URL. A program that wants to know if an item has
  a text to show repeats the blank rule for song, station, album and artist.

`Position::secs_at` has no caller in the workspace. It rounds to the nearest second, and a
program can want to round down. One fixed rounding rule in the library does not fit every
program; `Position::ms_at` gives the value, and the program rounds it.

## What Changes

- New function `comm_api_number(text) -> Option<u16>` in `denon-marantz-proto`, also exported by
  `denon-marantz`. `SpecGeneration::of` uses it. New methods `DeviceInfo::comm_api_number` and
  `Info::comm_api_number` give the number of the stored version.
- New method `Error::is_busy` of the HEOS client error. `Error::is_transient` uses it.
- New method `WebPages::intersection`, and the operators `&` and `&=` for `WebPages`.
- New method `NowPlaying::has_text` in `denon-marantz-heos-proto`. `NowPlaying::is_empty` uses it
  and gives the same result as today.
- **BREAKING**: `Position::secs_at` is removed. `Position::ms_at` and `Position::duration_secs`
  stay. A program divides the milliseconds and picks its rounding. The crates are not published
  yet, so this is allowed (CONTRIBUTING.md "Breaking Changes").

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `receiver-capabilities`: a new requirement for `CommApiVers` as a number.
- `heos-client`: the requirement "The position moves forward while the player plays" loses the
  rule for whole seconds.
- `errors-and-config-checks`: a new requirement for `Error::is_busy` of the HEOS client.
- `web-interface`: a new requirement for the pages that two sets share.
- `heos-protocol`: a new requirement for `NowPlaying::has_text`.

## Impact

- Code: `crates/denon-marantz-proto/src/spec.rs`, `device_info.rs` and `lib.rs`;
  `crates/denon-marantz/src/avr.rs`, `lib.rs` and `avr/web_interface.rs`;
  `crates/denon-marantz-heos/src/error.rs` and `state.rs`, and `tests/client.rs`;
  `crates/denon-marantz-heos-proto/src/types.rs`. Docs: `CHANGELOG.md`, README (the busy note of
  the HEOS client).
- Protocols: none. The change touches no receiver protocol: no new telnet line, AppCommand
  request, web interface page, status page, HEOS CLI command, SSDP or mDNS message, and no change
  to what is parsed. So no proof under ADR 0012 is needed.
- Receivers: all. `comm_api_number` gives none on a receiver that does not send `CommApiVers` or
  sends a text that is not a number. `Error::is_busy`, `NowPlaying::has_text` and the position
  apply to devices with HEOS (`CommApiVers` 0301 or higher). `WebPages` applies to receivers with
  the web interface; on others the sets are empty or hold the missing pages as today.
- Dependencies: none.
