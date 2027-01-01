# Changelog

All notable changes to this project are listed in this file.
The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project uses [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

First release, version 0.1.0.

### Added

**Overview**

- Async library (tokio) to monitor and control Denon and Marantz AV receivers
  with a network port. The client keeps one state of the receiver: telnet
  events change it, and HTTP reads fill the parts that telnet does not report.
- `denon-marantz`: the async client. All of `Avr` needs feature `http`.
- `denon-marantz-proto`: protocol without I/O for the receivers: telnet,
  AppCommand XML, the web interface and the state.
- `denon-marantz-discovery`: SSDP and mDNS helpers without I/O to find the
  receivers.
- `denon-marantz-heos`: async client for the HEOS CLI.
- `denon-marantz-heos-proto`: protocol without I/O for the HEOS CLI.
- `denon-marantz-shared`: internal helpers of `denon-marantz` and
  `denon-marantz-heos` (TCP connect, write and close, host names,
  deadlines, helpers of the background tasks). No stable API.
- Features of `denon-marantz`: `telnet`, `http` and `discovery` (on by
  default), `https`, `mdns`, `heos`, `sensitive-logs` and `serde`.
- Feature `serde` of `denon-marantz-proto` and feature `sensitive-logs` of
  `denon-marantz-heos`, both off by default.
- Platforms: Linux, macOS and Windows, on x64 and arm64.
- Minimum supported Rust version: 1.100.

**Connect and start**

- `Avr::builder` gives an `AvrBuilder`. `AvrBuilder::connect` finds the type
  of the receiver and gives the `Avr`.
- `Avr::start` reads the zones over HTTP, opens telnet and returns. The rest
  is read in the background. `Avr::start_with` takes `StartOptions`.
- `Started::basic_synced` and `Started::all_synced` wait for the start and
  give the `StartReport`. `Started::stop` and `StartStopper` stop the start.
- `AvrBuilder::known` connects from a stored `Info` and sends no request.
  `Started::info_check` and `Avr::verify` check the stored values
  (`InfoCheck`).
- `Avr::missing_sources` gives the HTTP sources that the receiver does not
  have (`MissingSources`, `WebPages`). `AvrBuilder::missing` takes them.
  `WebPages::union` and `WebPages::intersection` combine two sets of pages,
  also as `|`, `|=`, `&` and `&=`.

**State and what the receiver offers**

- `Avr::snapshot` gives a copy of the `State`, and `Avr::with_state` reads
  it without a copy. `Avr::changes` gives each `Change`.
- State types: `ZoneState`, `DeviceState`, `SignalState`, `NowPlaying` and
  `Setting`.
- `Avr::info` gives the `Info`. `Info::offers`, `offers_command`,
  `offers_line`, `offers_toggle` and `supports` tell if the receiver has a
  value, a command or a feature. `Info::http_reads` (`HttpReads`) tells
  which HTTP reads give a value.
- `Info::quick_select_slots` and `Info::allows_quick_select`.
- `Info::comm_api_number` gives `CommApiVers` as a number, for example 301
  for `0301`. `DeviceInfo::comm_api_number` gives the same, and
  `comm_api_number` reads it from a text.
- `Avr::setting_status` tells if a setting can be changed now (`Feature`,
  `SettingStatus`, `Blocker`).

**Telnet** (feature `telnet`)

- `Avr::telnet_connect`, `telnet_disconnect` and `telnet_status`
  (`TelnetStatus`). `Avr::is_telnet_connected` needs no feature. Settings
  are in `TelnetConfig`. The connection opens again after a drop and reads
  the state again. While it waits to open again, `telnet_connect` ends the
  wait. `TelnetConfig::stable_after` makes the waits grow over connections
  that the receiver closes at once.
- `Avr::telnet_events` gives each `TelnetEvent` as the receiver sent it.
- `Avr::telnet_send` sends a `Command`. `telnet_refresh` and
  `telnet_refresh_group` (`QueryGroup`) ask for values, and `telnet_ask`
  asks for chosen values (`Ask`).
- `Avr::telnet_ask_wait`, `telnet_refresh_wait` and `telnet_sync` wait for
  the answers (`AskWait`). A `DC?` that counts as not answered is not
  reported. `AskWait::quiet_missed` has it for `telnet_ask_wait` and
  `telnet_refresh_wait`. `AskWait::none_answered` tells if no query was
  answered.
- Signal changes that the receiver does not send are found with queries
  (`TelnetConfig::signal_check`).

**HTTP and the web interface** (feature `http`)

- `Avr::update` reads the zones. `Avr::update_signal_and_settings` reads
  `AppCommand0300.xml`.
- `Avr::refresh`, `refresh_signal` and `refresh_now_playing` use telnet
  while it is open, and HTTP otherwise. `refresh_signal_pages` reads the
  signal pages over HTTP.
- Web interface pages: `Avr::update_speaker_details`,
  `update_source_details`, `update_settings_availability`,
  `update_detailed_availability`, `update_video_details`,
  `update_general_settings` and `update_system_settings`. The results are
  `PageResults` and `PageStatus`.
- `AvrBuilder::web_interface_port` and `web_interface_probe_ports` set the
  port of the web interface. HTTPS needs feature `https`.
- `Avr::send` sends a command over telnet while it is open, and over HTTP
  otherwise. `Avr::http_send` always uses HTTP. After a command over HTTP,
  the values that it changed are read (`FollowUpRead`).
- `HttpClient` and `HttpConfig` send your own requests.

**Controls**

- `Avr::zone` (`ZoneControl`): power, volume, mute, source, quick select,
  sound mode and remote keys (`RemoteKey`) of a `Zone`.
- `Avr::sound` (`SoundControl`), `Avr::tone` (`ToneControl`), `Avr::video`
  (`VideoControl`), `Avr::tuner` (`TunerControl`), `Avr::device`
  (`DeviceControl`), `Avr::audyssey` (`Audyssey`) and `Avr::dirac`
  (`Dirac`).
- `Avr::toggle` and `Avr::toggle_from` send the other value of a `Toggle`.
- A command that the receiver would ignore is not sent when the state shows
  why, for example `Error::ToneControlBlocked` and
  `Error::AudysseyBlockedByDirac`.
- The values that the setters take are in `denon_marantz::proto`.
- `proto::telnet::changes_speaker_setting`, `selects_speaker_preset`,
  `selects_dirac_slot`, `turns_main_zone_on` and `selects_main_source` tell
  if a command line changes a speaker setting, selects a speaker preset,
  selects a Dirac Live filter slot, turns the main zone on or selects the
  source of the main zone. `Command` has methods with the same names for a
  typed command. A line with a value in front of the `?`, such as
  `PSBSC 8?`, counts as a change.
- `proto::SoundModeList::entry_for` gives the list entry for the sound mode
  that the receiver reports, or else the first entry of its group. The list
  entry `Dolby Atmos` has the code `DOLBY DIGITAL`, so
  `select_sound_mode_entry` selects it. It is its own mode: `entry_for`
  does not give it for another mode of its group, and gives no other entry
  for `DOLBY ATMOS`.
  `SoundModeList::entry_named` gives only an entry with the same words, for
  example `Dolby Atmos` for `DOLBY ATMOS`, and `None` for `MCH STEREO`.
  `SoundModeList::name_for` gives the list name, also before the list
  arrives: a built-in name for some common modes, for example `Stereo` for
  `STEREO` and `Multi Ch Stereo` for `MCH STEREO`.

**HEOS** (feature `heos`)

- The start opens HEOS in the background on a receiver with HEOS
  (`Info::has_heos`). `Avr::heos_connect` and `Avr::heos_disconnect` open
  and close it.
- `Avr::watch_heos_status` gives the `HeosPlayerStatus`. `Avr::heos` gives
  the `HeosPlayer` for playback, the queue, HEOS Favorites and quick
  selects. `Avr::heos_changes` gives the changes of the players.
- The start tries HEOS again after a failed connect (`HeosRetry`,
  `AvrBuilder::heos_retry`). `Avr::heos_next_try` gives the time of the next
  try.
- `denon_marantz::heos` is the `denon-marantz-heos` crate.

**Discovery, identification and probes**

- SSDP (feature `discovery`): `discover` and `discover_until`, with
  `DiscoveryConfig`. They give each `DiscoveredReceiver`.
- mDNS (feature `mdns`): `discover_mdns`, `discover_all` and
  `discover_all_until`.
- `identify` and `identify_on` read the type of a receiver (`Identified`,
  `TypeProof`).
- `probe_tuner`, `probe_tuner_on` (feature `telnet`) and `Avr::tuner_info`
  tell if the receiver has a tuner and which bands it has (`TunerInfo`).
- `Avr::telnet_probe` (feature `telnet`) asks which values the receiver
  answers and gives a `Probe`. Store `Probe::absent_after` and pass it to
  `AvrBuilder::absent` or `Avr::set_absent`. `Avr::watch_absent` (feature
  `telnet`) reports changes of the set.
- `Avr::firmware` gives the `FirmwareIds`. `Probe::firmware_changed` tells
  if the firmware changed after the probe.

**Ids**

- `Info::ids` and `DiscoveredReceiver::ids` give the `ReceiverIds`.
  `ReceiverIds::same` tells if two values are of the same receiver.
- `Info::stable_id` gives a `StableId` to store, or the error `MissingId`.
- `MacAddress`, with `MacAddress::parse`.

**Pacing**

- `Pacer` spaces the HTTP requests: `Pacing::Fixed` or `Pacing::Adaptive`
  (`Adaptive`), set in `HttpConfig::pacing`.
- `TelnetConfig::command_interval` and `query_interval` space the telnet
  lines. `AvrBuilder::background_pause` makes queries and reads wait after a
  command.

**Errors, serde and logs**

- `Error` helpers: `is_not_connected`, `is_invalid_input`, `is_blocked`,
  `is_state_unknown`, `is_not_possible`, `is_unsupported`,
  `is_invalid_config`, `is_transient`, `is_timeout`, `is_unreachable`,
  `is_network`, `is_not_sent`, `is_rejected`, `is_status`, `is_forbidden`
  and `is_invalid_response`.
- Each config has `check`. A value that is not valid gives
  `Error::InvalidConfig` with the `ConfigRule`.
- Feature `serde`: `Serialize` and `Deserialize` for `Info`,
  `MissingSources`, `Probe`, `FirmwareIds`, `QuerySet`, `StableId`,
  `PresetForm`, `MacAddress`, `Source`, `ListedQuery`, `SamplingRate` and
  the types of their fields.
- Logs with `tracing`. The logs of one `Avr` are in an `avr` span. The full
  message text is in the trace logs only with feature `sensitive-logs`.
- A warning when two telnet connections in a row get no answer to the
  keep-alive query and no data in between: the receiver may need a restart.

**Other crates**

- `denon-marantz-proto`, also as `denon_marantz::proto`: the modules
  `telnet`, `appcommand`, `status_page`, `zone` and `setting_names`, the
  parsers of the web interface pages, the value types of the setters and
  `State`.
- `denon-marantz-discovery`: the modules `ssdp` (`SearchTarget`, `Response`,
  `Location`) and `mdns` (`SERVICE_TYPE`, `Service`, `choose_address`).
- `denon-marantz-heos`: `Heos::connect` and `Heos::connect_with`
  (`HeosConfig`). `Heos::players` and `Heos::with_player` read the
  `PlayerState`, and `Heos::changes` gives the changes.
  `PlayerState::position_at` gives a `Position` that moves forward while the
  player plays. Playback, queue, HEOS Favorites and quick selects,
  `Heos::play_stream` and `Heos::play_input`. `Heos::send` sends any
  `Command`. `Error::is_busy` tells if the device answered that it is busy.
- `denon-marantz-heos-proto`, also as `denon_marantz_heos::proto`: `Command`
  builds the lines, `LineDecoder` splits the received bytes into lines, and
  `Response` and `Event` parse them. `PORT` is the TCP port.
  `NowPlaying::has_text` tells if an item has a song, station, album or
  artist. `NowPlaying::is_empty` tells if it has none of them and no image
  URL. The text of `Error::InvalidJson` shows only its line and column; its
  `what` field has the message of the JSON parser.

[Unreleased]: https://github.com/henrikwidlund/rusty-denon-marantz/commits/main
