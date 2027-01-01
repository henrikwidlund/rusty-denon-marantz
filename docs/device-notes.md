# Device notes

This document lists what was tested on a real receiver, what was not, and
what receivers and HEOS devices do that a program must know. The
[README](../crates/denon-marantz/README.md) explains how to use the
library.

Contents:

- [Tested](#tested)
- [Not tested](#not-tested)
  - [Marantz receivers](#marantz-receivers)
  - [Older receivers and other models](#older-receivers-and-other-models)
  - [Tuner](#tuner)
  - [Sound settings and zones](#sound-settings-and-zones)
  - [Signal and what plays](#signal-and-what-plays)
  - [Network and web interface](#network-and-web-interface)
  - [HEOS](#heos)
- [Notes about receivers](#notes-about-receivers)
- [Notes about HEOS](#notes-about-heos)

## Tested

All crates were tested on a Denon AVC-A10H, except the parts below.

## Not tested

These parts follow the protocol specifications and the other tested parts, but
have not run on a receiver.

### Marantz receivers

- Marantz receivers. The commands and queries follow the Marantz protocol
  sheets and the Denon ones, but no Marantz receiver was available.
- The station name query on Marantz receivers. The Marantz specification of
  2022 lists `TPANNAME?` for the CINEMA 60 and CINEMA 70s (Europe and
  Australia models). The library sends `TFANNAME?` to both brands and reads
  both answers. Not tested on a Marantz receiver.
- Auto lip sync on Marantz receivers. The Marantz specifications label
  `SSHOSALS ON` as "auto lip sync disable" and `SSHOSALS OFF` as "enable". The
  library treats `ON` as on. Not tested on a Marantz receiver.
- `PSRSZ ?`, `PSDEL ?`, `PSRSTR ?` and `PSEFF ?` on Marantz receivers. No
  Marantz specification lists them, so Marantz receivers do not get them. It
  is not known if some Marantz receivers answer them. See
  [What the receiver offers](../crates/denon-marantz/README.md#what-the-receiver-offers).
- The restorer mode of `AppCommand0300.xml` on Marantz receivers is read as
  MDAX, because their `Deviceinfo.xml` calls it M-DAX. No Marantz answer was
  captured.
- The speaker queries `SSSPC ?`, `SSCFR ?`, `SSAEQLRS ?` and `SSLEV ?` on
  Marantz receivers. No specification lists them; they come from the
  AVC-A10H.

### Older receivers and other models

- Receivers without `AppCommand`, which are read over the status pages. They
  are tested with captured pages and fake receivers.
- Tone control and the other `AppCommand0300.xml` reads (not the settings) on
  receivers older than the 2016 models. A receiver from about 2015 lists in
  `Deviceinfo.xml` which of these queries it answers, and only those are sent.
  Older receivers do not list them, so they are asked as on newer models. If a
  request with tone control fails on such a receiver and works without it,
  tone control is not asked again.
- The settings over `AppCommand0300.xml` on receivers older than the 2016
  models. These list version 1 of `GetSurroundParameter`, `GetHdmiSetup` and
  `GetAudioDelay`. Their other settings queries may answer differently, so no
  settings are read. A receiver counts as new enough when `Deviceinfo.xml`
  lists version 2 of `GetSurroundParameter`.
- Receivers that are older than the AVC-A10H. The effect speaker, center image
  and center gain texts (`PSEFF`, `PSCEI`, `PSCEG`) were confirmed by other
  users, not on a receiver here.
- Favorite 4 (`ZMFAVORITE4`) and the lowest volume as `99` and `995`, which
  receivers from before about 2013 send.
- The settings of older receivers: Pro Logic mode (`PSMODE`), surround back
  mode (`PSSB`), dynamic compression (`PSDCO`), auto flag detect (`PSAFD`),
  Dialog Level Adjust (`PSDIL`), Audyssey DSX (`PSDSX`, `PSSTW`, `PSSTH`), the
  Pro Logic IIz height gain (`PSPHG`), front height output (`PSFH`),
  InstaPrevue (`MNPRV`) and center gain (`PSCEG`). They follow the Denon
  protocol specifications of 2011 to 2016 and the Marantz ones of 2013 to
  2016, and are tested with unit tests only. `PSDIL` is in the Denon and
  Marantz specifications of 2014 to 2017. The AVC-A10H does not answer
  `PSFH: ?`.
- The network audio controls of older receivers: next, previous, repeat,
  random, cursor, pages and the preset names (`NSH`). The AVC-A10H gave no
  answer to the ones that were sent, and they had no effect.
- The features and value ranges in `Deviceinfo.xml` of receivers other than
  the AVC-A10H. They are tested with captured files only.
- Texts that other receivers use, from the protocol specifications only: the
  subwoofer on and off as `CVSW ON` and `CVSW OFF` (some stereo receivers),
  MDAX medium as `PSMDAX MID` and `PSMDAX MED`, subwoofer level adjust
  (`PSSWL ON` and `PSSWL OFF`), and the delay time steps of `PSDEL`.

### Tuner

- The tuner and HD Radio. The AVC-A10H has no tuner. On it, only the form of
  the preset names (`OPTPN ?`) was checked, and a preset select gave no error
  and no tuner event.
- The tuner status page while the tuner plays. All captured pages are from
  other sources and have no band or frequency.
- Balance (`BL`), the DAB tuner (`DA`) and `TPANOFF`. They follow the protocol
  specifications and are tested with unit tests and fake receivers only.
- Tuner presets in the form A1 to G8, and the preset limits of
  `SpecGeneration::network_presets`. They follow the protocol specifications.

### Sound settings and zones

- Center image, center width, channel expander, dimension and the IMAX
  filters are not read over `AppCommand0300.xml`. No tested receiver gave a
  value for them, so the form of the value is not known. For most other
  settings read over `AppCommand0300.xml`, the lists and ranges come from
  `Deviceinfo.xml`. No tested receiver gave a value other than 0 or none for
  them, for example for dialog control, Auro-3D, IMAX, the effect level, the
  room size and panorama. The LFE level is read only when the same answer
  gives an input mode other than the 7.1CH input, which has its own LFE level.
- The sound mode category query `SSSMG ?` on other receivers than the
  AVC-A10H. It is not sent to receivers whose `Deviceinfo.xml` lists the LFE
  level but not the sound mode genres.
- Which sound settings are answered in Super Stadium, Classic Concert, Wide
  Screen and the `PLII` Music, Neo:6 Music and Neo:X Music modes
  (`SoundModeUse`). These are based on the settings that each mode uses, not
  on a test. The AVC-A10H has none of these modes. The specs do not say in
  which modes center level (`PSCLV`) is answered, so a refresh or group wait
  does not wait for it while the sound mode is known.
- The query `MNZST?` and the `MNZST` event of all zone stereo on other
  receivers.
- The tactile transducer channel (`CVTTR`) with a connected transducer. The
  AVC-A10H has none, and it ignores `CVTTR` while the transducer is off.
- Bass and treble of zone 2 and zone 3 from -14 to +14 dB in steps of 2 dB.
  The AVC-A10H has -10 to +10 dB in steps of 1 dB.
- The LFE level of a 7.1 channel input (`PSLFL`). The AVC-A10H gave no answer
  to `PSLFL ?`, and the setter was not sent to it.
- The reset of the channel levels with `CVZRL`.
- `CV?` after a `PSSWR ?` without an answer, and in place of an absent
  `PSSWR ?`. It is tested with fake receivers only: the AVC-A10H answers
  `PSSWR ?`.
- Dirac filters other than Dirac ART. Only Dirac ART was tested for locking the
  channel levels and the crossovers.

### Signal and what plays

- What plays (`refresh_now_playing`, `update_now_playing`,
  `telnet_refresh_now_playing`, the `NSE` and `HD` events). The AVC-A10H does
  not give it, so it is tested with captured pages from other receivers and
  with fake receivers. The `NSA` text is not used.
- The sources `PANDORA`, `SIRIUSXM`, `LASTFM`, `NAPSTER` and `RHAPSODY` count
  as network audio for what plays. No specification or capture shows this.
  `USB`, `IPD`, `FVP`, `USB DIRECT` and `IPOD DIRECT` also count as network
  audio. This was not tested on a receiver.
- HDR, the FRL rate and the extended colorimetry added to `Info::absent` by
  the telnet connection after three queries in a row without an answer
  (`Avr::watch_absent`). The AVC-A10H answers these queries, so this is
  tested with fake receivers only.
- The signal pages of the web interface with an FRL rate: the rate was only
  seen as no signal. Colorimetry texts other than `BT.2020` were not seen.
  `ALLM` and `QFT` (1 is on) were only seen as off.

### Network and web interface

- The value `WhenOn` of the network control setting: the network answers only
  while the receiver is on. Only `Always` was seen.
- The XLR output assignment (`XlrAssign`) on a model that has XLR outputs. The
  AVC-A10H has none and answers the page with zeros.
- HTTPS for the web interface (`https` feature) and the port search with a
  receiver that uses HTTPS. Tests use fake receivers with a self-signed
  certificate.
- Receivers without the web interface. Tests use fake receivers. Each page
  read waits up to one second to connect (`AvrBuilder::web_interface_config`).
  After two connects in which every searched port refused the connection, no
  page is asked. This needs the stored `MissingSources`, see the rules at
  `MissingSources::web_interface`.
- TCP keepalive on the telnet and HEOS connections. A test checks that the
  options are set. Finding a receiver that loses power was not tested.

### HEOS

- HEOS: other HEOS devices, for example speakers, groups of players, and
  playing an input of another player. The AVC-A10H has one player and no
  groups.
- HEOS quick selects: the receiver accepts the call, but the effect was not
  checked.
- HEOS volume and mute commands of players and groups in
  `denon-marantz-heos-proto`. They follow the HEOS CLI specification and are
  tested with unit tests only.
- HEOS: connecting again after a lost connection, the heartbeat, sending a
  command again after a busy answer, and reading the players again after a
  failed read. They are tested with a fake device.

## Notes about receivers

What these notes describe was seen on a Denon AVC-A10H, unless the note
names another source.

- Some changes made in the receiver menu or with its remote are pushed on
  telnet, some are not. Changes from the web interface and the apps are
  pushed.
- The protocol specification says to wait 1 second after `PWON` before the next
  command (4 seconds for older models). A receiver that wakes up ignores
  commands that come too soon. After a power-on command while the state shows
  no zone on, the library holds the next telnet line for
  `TelnetConfig::power_on_hold` (0.5 seconds by default). A slower model may
  need a longer time.
- A receiver needs some time after power on before the network answers.
- `PWON` (the whole receiver) also switches on zone 2 and zone 3, and `ZMON`
  only the main zone. When the receiver comes on, it sets the volume to its
  power-on level, so the volume after a power on is not the one before.
- The receiver can ignore a source command that comes a few seconds after
  another source command, on telnet and over HTTP. This was seen with an input
  that switches a trigger output (to power on a device), and not with an input
  that does nothing else.
- The receiver ignores some sound settings in some modes, for example delay
  time, dialog control and effect level. It sends no answer or error, so the
  state shows no change.
- The receiver shows a new power state, source or sound mode in its `AppCommand`
  answers up to a few seconds late.
- A network restart of the receiver drops telnet after some time, and the
  receiver then accepts and resets the connection for a few seconds. The
  library tries again every `TelnetConfig::reconnect_min` (0.5 seconds by
  default) until it stays connected. With `TelnetConfig::stable_after` above
  zero, each such short connection makes the next wait longer.
- A Dirac ART filter locks the channel levels, the dial page (HTTP status 500)
  and the crossovers.
- After the subwoofers were turned off, a Denon AVC-A10H reported all Dirac
  Live filter slots as empty and ignored a filter selection until it was
  powered off and on. `denon_marantz_proto::telnet::changes_speaker_setting`
  tells which commands change a speaker setting.
- The sound mode list depends on the signal. With a Dolby Atmos signal, a
  Denon AVC-A10H lists `Dolby Atmos`; with a PCM signal, it lists
  `Dolby Surround` instead. With the list entry `Dolby Atmos`,
  `MSDOLBY DIGITAL` selects Dolby Atmos, and the receiver reports
  `DOLBY ATMOS`.
- The sound mode list comes in many lines and can be complete some seconds
  after the connect. `SoundModeList::name_for` gives the list name of a
  reported sound mode before the list is there.

## Notes about HEOS

- The AVC-A10H has one player for all its zones. Its HEOS volume events come
  from the main zone and from zone 2, and it sends no HEOS event for mute.
- A stopped player keeps its last item, also after the receiver changed to a
  source that is not HEOS. `PlayerState::current_media` hides it.
- The device can report the play state as not known. The state is then
  `None`, and the item can be old.
- Pausing a station that cannot pause stops it. `PlayerState::controls` says
  which controls work for the item.
- The device sends no event when the HEOS Favorites change. Read them again
  with `Heos::favorites` when they are needed.
- `AirPlay` shows as an item from local music, with no mark that it is
  `AirPlay`. In the first seconds after it starts, the item has no text and
  the position can jump.
- `Heos::play_stream` sends the URL as it is, and the device loads it. The
  device must be able to reach the URL.
- Reading the HEOS Favorites can take longer than other commands. The device
  first answers that it works on the command (`HeosConfig::slow_command_limit`).
- Text in the payload of answers, such as song names, is used as the device
  sends it. The AVC-A10H sends `&` as it is, not as `%26` as the HEOS CLI
  specification says. Values in the `message` part are decoded.
- After the device wakes up, it can take some time to find its players. A
  player that is not known yet comes later with `Change::Players`. With `Avr`,
  the status is `HeosPlayerStatus::WaitingForPlayer` until then.
