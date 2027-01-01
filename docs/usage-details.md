# Usage details

This document has more options of the library and explains more of its
behavior. Most programs do not need it. The
[README](../crates/denon-marantz/README.md) explains how to use the library.
[ARCHITECTURE.md](ARCHITECTURE.md#internals) explains how some parts work
inside.

Contents:

- [Settings without telnet](#settings-without-telnet)
- [Reads after a command over HTTP](#reads-after-a-command-over-http)
- [Connect from stored values](#connect-from-stored-values)
- [Quick select slots](#quick-select-slots)
- [Telnet probe](#telnet-probe)
- [Short network loss](#short-network-loss)
- [Telnet queries](#telnet-queries)
- [Signal changes](#signal-changes)
- [BT.2020](#bt2020)
- [Log spans](#log-spans)

## Settings without telnet

When telnet is not connected, the start reads some settings over
`AppCommand0300.xml` that otherwise only telnet gives. Examples are cinema EQ,
DRC, the Bluetooth output and the zone 2 and 3 tone.

- Only the queries that `Deviceinfo.xml` lists are sent, and only for the
  features that it lists. Values without a telnet query for the brand, and
  values of a zone that the receiver does not have, are left out.
- The queries are sent only if `Deviceinfo.xml` lists version 2 of
  `GetSurroundParameter` (the 2016 and newer models).
- The fast ones are read before `basic_synced()` returns. The slow ones (audio
  delay, auto lip sync, speaker preset, dialog enhancer, restorer or MDAX) are
  read after it, and `all_synced()` waits for them.
- Nothing is read if the signal request of the start
  (`update_signal_and_settings`) got no answer. The slow ones are not read if
  the fast ones failed.
- `refresh()` reads these settings again. `StartOptions::settings(false)`
  skips them at the start.

A value that the receiver leaves blank, or marks as not used in the current
sound mode, does not change the state. The receiver can also mark a setting as
not used in a mode where it applies, for example cinema EQ in Dolby Atmos.
Then the old value stays until telnet or a later read gives it.

## Reads after a command over HTTP

After a command over HTTP, the library reads the values that the command
changed.
[Without telnet](../crates/denon-marantz/README.md#without-telnet) lists
these reads. Their timing (change it with `AvrBuilder::follow_up_read`,
`None` turns the reads off):

- The read waits until no command came for 500 ms, and not longer than
  2 s, so a held key causes few reads. A read that is due also waits
  while a command over HTTP waits or runs. This wait has no time limit,
  so the read runs in the next gap between two commands.
- A call whose future is dropped before the request has ended gets no
  read.
- The receiver shows a new power state, source or sound mode late. So
  these are read again every 1.5 s until a read shows a change, at most 3
  times after the read for the last command for that value.
- Commands for other values that come in that time do not delay these
  reads: the first wait ends when such a read is due, and the values of
  the commands are read with it.
- A repeated read after a sound mode command or a source command of the
  main zone also reads the fast
  [settings without telnet](#settings-without-telnet).
- The sound mode after a source command is read with the source. It is not
  read again once a read shows the new source.

## Connect from stored values

`connect` asks the receiver for its type, its description and how to read it.
To skip these requests, store a copy of `avr.info()`
(`Info::clone(&avr.info())`; serialize `&*avr.info()` with serde) and pass it
to `AvrBuilder::known` next time. `connect` then sends nothing, and commands
can go out at once, over HTTP until telnet is open. To make an `Info` by
hand, start from `Info::new` and set the fields you need.

`start` reads the zones with the stored values and then checks the values in
the background. `started.info_check()` gives the result before the pages are
read. `Avr::verify` does the same without a start.

- If the receiver gives other values, connect again with the new `Info` and
  store it. A new name of the receiver counts as another value too.
- If `start` fails with stored values, for example because the port is
  wrong, call `Avr::verify` or connect without them.
- If `AppCommand.xml` fails during the check with another answer than status
  404, the check fails and reports no change.

The `serde` feature makes `Info` serializable. It leaves out `Info::host`,
which `connect` takes from the builder, and `Info::absent` (see
[Telnet probe](#telnet-probe)).

To find the stored receiver in a search, for example after its address
changed, compare `stored.ids().same(found.ids())`. It compares the MAC
addresses, else the serial numbers. It gives `None` if neither can be
compared.

Store `info.stable_id()` as the id of the receiver:

- It gives the MAC address, or the serial number of an old receiver, and
  does not change from one to the other.
- It gives an error (`MissingId`) if the receiver type is not proven or the
  receiver gives no id to store.
- Its text does not tell if it is a MAC address or a serial number, so store
  the kind too, or store it with the `serde` feature.
- Find the stored id again with `stable_id.same(found.ids())`.

`avr.missing_sources()` tells which HTTP sources the receiver does not have,
for example a web interface page (`MissingSources::all_web_pages`). Store it
with `Info` and pass it to `AvrBuilder::missing`. Then a new `Avr` does not
ask them again, and `http_reads` gives the same result from the start.

- The stored `MissingSources` is used only with `AvrBuilder::known`.
- Read it again after HTTP reads, because they can find more missing sources.
- Drop it when `started.info_check()` or `avr.verify()` gives changed
  values, and when the web interface port changes (see
  `AvrBuilder::missing`).
- The library never removes a missing source, except `web_interface` and its
  mark `web_interface_refused` (see the rules at
  `MissingSources::web_interface`). To find the sources again, connect
  without the stored `MissingSources`. Store the value of
  `missing_sources()` as it is, not combined with an old value by `|`.
- `web_pages` has the pages that answered 404, `web_pages_failed` the pages
  that answered HTTP 500 to both tries of a read and were never read before.
  A busy receiver can do this too, see `MissingSources::web_pages_failed`.
- `web_interface` is true for a receiver that has no web interface, see
  `MissingSources::web_interface`.

## Quick select slots

`Info::quick_select_slots()` tells how many quick selects the receiver has.
It is the highest of the listed count, 5 (`DEFAULT_QUICK_SELECTS`) and
`Info::reported_quick_selects`, at most 6 (`MAX_QUICK_SELECT`). The device
information can list fewer than the receiver has (some list 4 and accept
5). A listed `0` does not use the default of 5.

- `reported_quick_selects` is the highest quick select that the receiver
  has reported in its quick select names over telnet. The telnet connection
  raises it in `Avr::info()`: store `Avr::info()` again after a change of
  `Setting::QuickSelectNames` to keep it.
- `AvrBuilder::quick_selects` sets it for a connect without
  `AvrBuilder::known`, from `Probe::quick_selects` if that is not `None`. It
  replaces the value of `AvrBuilder::known`.
- `Avr::quick_select_slots()` gives the value of `Avr::info()`.
- Without an `Info`, the crate function
  `quick_select_slots(listed, reported)` gives the same, with `listed` as
  the listed count or `None`.

## Telnet probe

The specs list many values for some models only, and not every model tells
which ones it has. `avr.telnet_probe(limit)` asks each value that `Info::offers`
gives on telnet, also those of `Info::absent`, with read-only queries, and
gives a `Probe`:

- `answered`: the receiver answered.
- `absent`: no answer, and the conditions show that the receiver does not
  have the value (`Query::silence_proves_absent`): the main zone was on, the
  zone of the value was on, the sound mode answers the value, the value is
  one that a receiver answers when it has it, and the probe is complete (see
  `Probe::complete`).
- `unknown`: no answer, but the value may still be there, for example most
  signal values, or a value of a zone that was off.
- `quick_selects`: the highest quick select that the receiver has reported
  in its quick select names, also one with no name, or `None` if the probe
  did not ask them or got no answer. Names from before the probe count
  too. `reported_quick_selects` of `Avr::info()` is at least this value.
  For a connect without stored `Info`, store it and pass it to
  `AvrBuilder::quick_selects` if it is not `None`.

Telnet must be open (`Error::NotConnected`) and the main zone must be on
(`Error::MainZoneOff`). It sends one query for each
value, so it takes many seconds, and longer while the receiver sends many
lines. `probe.complete` is false if the time limit came first or the order of
the answers is not proven (see `Probe::complete`): probe again then, with a
larger limit after a time limit. The answer to the last query is matched by
its text, so in rare cases a power line that does not answer this query
counts too, for example after a power change by another client.

Store `probe.absent_after(stored)`. `stored` is the current set, for example
`avr.info().absent`. It is empty at first, and it also has the values that
the telnet connection added (see below). A value in `unknown` keeps what an
earlier probe found. A stored value that a probe never marks absent
(`Query::silence_can_prove_absent`) is dropped.

- Serde leaves `Info::absent` out, so store the set on its own.
- Pass the set to `AvrBuilder::absent` at the next connect.
- To use it on the running connection, pass it to `avr.set_absent`. Telnet
  queries and `Info` values made after that call use it. Queries that wait
  to be sent, and waits that run, keep the old set: call `telnet_refresh`
  after it if needed.

After a connect with the set, or after `set_absent` (read `avr.info()` again
after it), `Info::offers`, `Info::offers_line` and `Info::offers_command` are
false for these values, so a caller can hide their controls, and telnet does
not ask them. `Avr::send` does not check this. An absent `Z2?` or `Z3?` does
this for all values of that zone. HTTP reads still fill them, but
`Info::http_reads` gives nothing for them. Of the signal values, the probe
adds only HDR, the FRL rate and the extended colorimetry
(`Query::is_optional_signal`): a receiver that has them answers also without
a signal.

The telnet connection also adds these three values to `Info::absent` by
itself: after three queries in a row that the receiver handled without an
answer while the main zone was on. A line of the value removes it again. See
`Avr::watch_absent` for the details. Store the set again when the watch
changes.

`avr.firmware()` gives the firmware from each source: the HEOS player
version and the firmware in the device description. A connect with
`AvrBuilder::known` does not read the description again, so its value can be
old. Probe a receiver with HEOS after HEOS is ready, so that the `Probe` has
the HEOS version. `probe.firmware_changed(&avr.firmware())` gives `Some(true)`
if a source changed: probe again then. It gives `None` if no source is known
on both sides: check again later, for example when HEOS is ready. A receiver
without HEOS may give no firmware: probe again when `Started::info_check`
reports a change.

## Short network loss

If the network of the caller can be down for a moment, for example after the
device wakes up, set `HttpConfig::connect_retry`. A request whose connection
cannot be built is then tried again within that time. It was not sent, so this
is safe for commands too. With HTTPS, a failed TLS handshake is not tried
again: it gives `Error::InvalidResponse`. The TLS handshake counts in
`HttpConfig::request_timeout`, not in `HttpConfig::connect_timeout`.

A short `HttpConfig::connect_timeout` makes a lost connect attempt end sooner.
`Error::is_not_sent` tells if a failed request surely did not reach the
receiver, so that sending it again cannot run a command twice. It gives false
for a TLS error.

## Telnet queries

Without `start`, `update()` reads the zones over HTTP and `telnet_connect()`
opens telnet. The connection then fetches the groups in
`QueryGroup::START_ORDER` (core, names, toggles and signal). The other groups
are fetched with `telnet_refresh_group`, or all of them by setting
`TelnetConfig::query_groups` to `QueryGroup::DEFAULT_ORDER`.

Some receivers report the subwoofer as `CVSW ON` or `CVSW OFF` in the answer
to `CV?`, and may not answer `PSSWR ?`. The library then reads the subwoofer
from `CV?` (see [Subwoofer query](ARCHITECTURE.md#subwoofer-query)). If
the groups have `CV?`, refresh `QueryGroup::Sound` to read the subwoofer of
such receivers again.

The receiver does not send the values that depend on a changed value, for
example the Dirac Live filters when the speaker preset changes. The library
does not ask for them.

- A client that shows such values listens for the event and asks for exactly
  those values with `telnet_ask`, for example `Query::DiracFilter` and
  `Query::DiracSlots`. A client that does not show them does not need to.
- `Setting::quiet_changes` lists these values for a change.
- A busy receiver can leave such a query without an answer.
  `telnet_ask_wait` gives the queries that were not answered, to ask them
  once more. A receiver that does not have a value never answers its query.
- A `DC?` that counts as not answered is not given. `AskWait::quiet_missed`
  has it.

These items tell what a setting or a command line does:

- `denon_marantz_proto::BLOCK_RULES` lists the settings that stop others from
  changing, for example a Dirac filter that blocks tone control.
- `denon_marantz_proto::telnet::changes_speaker_setting` tells if a command
  line changes a speaker setting, for example a channel level.
- `selects_speaker_preset` and `selects_dirac_slot` tell if it selects a
  speaker preset or a Dirac Live filter slot.
- `turns_main_zone_on` and `selects_main_source` tell if it turns the main
  zone on or selects the source of the main zone.

`Command` has methods with the same names. The library sends these commands
like any other: a program decides what it does with the answer.

`Ask::Raw` asks a query as text, for a query of another model that the library
does not know. `telnet_refresh_group` and `Ask::Group` ask a whole group.

`telnet_ask_wait` asks like `telnet_ask` and waits until these queries are
answered, up to a time limit. It gives the queries that it waited for and the
ones without an answer, and tells if the time limit came first.
`AskWait::none_answered` tells if no query was answered. Read the answer
lines with `telnet_events`: subscribe before the call. `telnet_refresh_wait`
does the same for all queries of `telnet_refresh`, plus the queries that it is
given.

Some sound settings are only answered while the sound mode uses them, for
example room size (`PSRSZ`) in Rock Arena. Queries of the refresh and of
`Ask::Group` that the current sound mode does not answer are asked, but not
waited for (`denon_marantz_proto::SoundModeUse`). Queries given by
`Ask::Query` or `Ask::Raw` are always waited for.

`answered_query`, `is_list_end` and `answer_shape` in
`denon_marantz_proto::telnet` tell which query a line answers and how an answer
ends.

Some queries are not sent:

- A receiver from about 2016 lists its features in `Deviceinfo.xml`
  (`Info::features`). The queries of a feature that it does not list are not
  sent.
- Queries that the protocol specs of the receiver generation
  (`Info::spec_generation`) do not have are not sent.
- Queries of zone 2 or zone 3 are not sent to a receiver whose device
  information says that it does not have that zone (`Info::zone_count`).
- Queries of `Info::absent` are not sent, except by `telnet_probe`, `Ask::Query`
  and `Ask::Raw`, and lines sent with `Avr::send`. An absent `Z2?` or `Z3?`
  stops all queries of that zone. Of the `Signal` values, the probe and the
  telnet connection add only those of `Query::is_optional_signal` to
  `Info::absent`.

The power query of the main zone (`ZM?`, or `PW?` on a receiver with one
zone) is sent first after a connect and by `telnet_refresh` and
`telnet_refresh_wait`. It is not in a group or in the counts. The start on a
receiver with `AppCommand.xml` does not send it, because HTTP gives the power.

The table lists the query groups in the order of `QueryGroup::DEFAULT_ORDER`.
The counts are the queries for a Denon and for a Marantz receiver.

| Group | Default | Values | Denon | Marantz |
|---|---|---|---|---|
| `Core` | yes | Power, source, volume and mute of the zones, sound mode, quick select | 9 | 9 |
| `Names` | yes | Source names and hidden sources, sound mode list, friendly name, Dirac Live slots and selected filter, quick select names | 7 | 7 |
| `Toggles` | yes | On and off settings, for example tone control and Dynamic EQ | 19 | 23 |
| `Signal` | yes | Video and audio signal | 14 | 14 |
| `Device` | no | Device settings, for example dimmer, eco, sleep, standby, video and picture settings, Bluetooth level | 22 | 22 |
| `Sound` | no | Sound settings and levels | 41 | 37 |
| `Zones` | no | Volume settings, levels, tone, high pass filter, channel mode of the zones, HDMI audio of zone 2 | 14 | 14 |
| `Picture` | no | Picture mode and adjustments, receivers up to about 2020 only | 6 | 6 |
| `Speakers` | no | Speaker configuration, crossovers and graphic EQ | 3 | 3 |
| `Older` | no | Settings of receivers from about 2011 to 2016, for example Pro Logic mode, Audyssey DSX and InstaPrevue. Not in the command lists of receivers with HEOS, so not sent to them | 9 | 7 |

## Signal changes

Some receivers do not send all signal changes on telnet. Telnet finds these
changes in two ways:

- After a line that hints at a signal change, telnet waits a random time
  (`TelnetConfig::signal_wait_min` and `signal_wait_max`, 0.3 to 1.2 s). Then
  it asks for the video signal and the channels.
- On receivers with `CommApiVers` 0301 or higher, while the main zone is on,
  telnet asks for the input resolution, HDR, audio signal, sample rate, sound
  and channels every `TelnetConfig::signal_check` (5 s, `None` turns it off).
  There is no such check without telnet. If another client asked only for the
  resolution, the other video values can stay old. Call `Avr::refresh_signal`
  to read them all.

[Signal hints and checks](ARCHITECTURE.md#signal-hints-and-checks) lists
the lines and the rules.

## BT.2020

Receivers report BT.2020 in different ways: in the color space code
(`SSINFSIGCOS` `9` is 4:2:2 with BT.2020), with `SSINFSIGECI` or in the web
interface.

- If a receiver reports it, BT.2020 is off after the resolution, the HDR
  format or the color space changes, until the receiver says it is on.
- Telnet asks `SSINFSIGECI ?` after the video queries, and once more after
  such a change, unless `Info::absent` has it. If that query cannot be sent,
  for example while telnet connects again, BT.2020 stays off until the next
  change or `refresh_signal()`.
- If a receiver does not report it, an HDR format means BT.2020.

## Log spans

Logs of one `Avr` are in an `avr` span. The span has the host and an `id` that
is unique among the `avr` spans of the process. It covers:

- the connect and all HTTP requests of the `Avr`,
- the telnet task and the HEOS connection,
- the start and the check of stored values,
- the reads after commands,
- the reads of `update`, `refresh` and the `update_*` and `refresh_*` methods.

A HEOS client logs in a `heos` span with the same fields. The span of a HEOS
client that an `Avr` opens is in the `avr` span, if logs of `denon_marantz` are
on.

The spans have the error level and the crate name as target. So a filter for
the whole crate turns them on at every level. A filter for one module only, for
example `denon_marantz::telnet`, does not. Free functions such as `discover`
and `identify` log without a span when user code calls them.

