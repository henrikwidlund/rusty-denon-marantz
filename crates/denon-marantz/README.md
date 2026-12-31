# denon-marantz

Async Rust library to monitor and control Denon and Marantz AV receivers.
The HEOS crates read what plays on HEOS devices and control the playback.

Contents:

- [What it does](#what-it-does)
- [Supported receivers](#supported-receivers)
- [Receiver setup](#receiver-setup)
- [Install](#install)
- [Usage](#usage)
  - [Start](#start)
  - [Waits after the start](#waits-after-the-start)
  - [Close](#close)
  - [What the receiver offers](#what-the-receiver-offers)
  - [Web interface](#web-interface)
  - [Signal](#signal)
  - [What plays](#what-plays)
  - [Method names and errors](#method-names-and-errors)
- [Without telnet](#without-telnet)
- [HEOS](#heos)
- [Features of the `denon-marantz` crate](#features-of-the-denon-marantz-crate)
- [Crates](#crates)
- [Examples](#examples)
- [Logging](#logging)
- [Tested](#tested), [Not tested](#not-tested) and
  [Notes about receivers](#notes-about-receivers)
- [Details](#details): more options and more about the behavior
  - [Connection settings](#connection-settings)
  - [Settings without telnet](#settings-without-telnet)
  - [Connect from stored values](#connect-from-stored-values)
  - [Telnet probe](#telnet-probe)
  - [Short network loss](#short-network-loss)
  - [Telnet queries](#telnet-queries)
  - [Signal changes](#signal-changes)
  - [BT.2020](#bt2020)
  - [Log spans](#log-spans)
- [Links](#links), [Development](#development), [Credits](#credits) and
  [License](#license)

## What it does

The client keeps one state of the receiver. Telnet events change it at once.
The web interface fills the parts that telnet does not report. You read the
state with `Avr::snapshot` and watch it with `Avr::changes`. You control the
receiver with typed setters (`avr.zone(..)` and others). They use telnet, or
HTTP when there is no telnet. Telnet connects again by itself after a drop and
reads the state again.

- Zones: main, zone 2 and zone 3. Power, volume, mute, source, quick select.
- Sound: sound mode, tone control, Audyssey, Dirac Live, tactile transducer,
  speaker preset, channel levels, dialog enhancer and other sound settings.
  - Older receivers: Dialog Level Adjust, Audyssey DSX with its stage width
    and height, the Dolby Pro Logic IIz height gain, the Pro Logic mode, the
    surround back mode, dynamic compression, auto flag detect, center gain
    and front height output. Dialog Level Adjust is only in the protocol
    specifications of 2014 to 2017.
- Speakers: crossovers, distances, channel level dials, subwoofer output and
  bass settings, read from the web interface.
- Sources: names (user, default and automatic), hidden sources and the
  physical input of each source.
- Video and signal: HDMI output, video mode, scaler, input and output signal.
- Receiver: eco, dimmer, locks, triggers, Bluetooth transmitter, video select,
  remote keys. For older receivers also REC SELECT and InstaPrevue.
- Tuner: band, mode, frequency, presets and preset names. Presets work in the
  form 01 to 56 and in the form A1 to G8 of older receivers. The library uses
  the form that the receiver reports, else a form that the caller gives, else
  01 to 56 on current receivers.
  - HD Radio in North America models: frequency, multicast channel, presets,
    signal level and station information.
- Settings with two values: `Avr::toggle` sends the other value and returns
  the command that it sent. `Avr::toggle_from` takes the value from a copy of
  the state, and `State::apply_command` adds sent commands to that copy.
- Network audio of older receivers: next, previous, repeat, random, cursor,
  pages and presets with their names.
- Which settings the receiver offers or blocks now, for example the crossovers
  while a Dirac ART filter is on, or the dialog control in a sound mode that
  has none.
- HDMI control, menu lock, firmware update permission, when the network
  answers, and the streaming services (AirPlay, Spotify Connect, Roon Ready,
  TIDAL Connect, Qobuz Connect).
- Menu settings that only the web interface has: the on-screen display, TV
  format, screen saver, HDMI upscaler, HDCP and the 4K/8K format of each input,
  the levels of the current source, how two-channel sources are played, what
  the XLR outputs carry (models with XLR outputs only), the language, the
  firmware update settings, usage data and what switches each trigger output.
- What plays: title, artist, album and station of network audio and HD radio,
  band and frequency of the tuner, and the address of the picture. A receiver
  that uses HEOS for network audio does not give this: use the
  [HEOS crates](#heos) for it.
- How many quick selects the receiver lists (`Info::quick_select_count`).
- Whether the receiver answers the HDMI output over HTTP
  (`Info::hdmi_output_over_http()`). Receivers from about 2016 do.
- Which `AppCommand` queries the receiver lists (`Info::queries`). Receivers
  from about 2015 list them. The library leaves out the tone control query and
  the `AppCommand0300.xml` queries that are not in the list.
- Whether the receiver has a tuner and which bands it has (`Info::tuner`,
  `Avr::tuner_info`, `probe_tuner`).
  - `Info::tuner` is known only when the device information says it.
    Receivers older than about 2013 do not say it. Newer receivers list a
    tuner source also when only the models of some regions have a tuner.
  - `probe_tuner` asks on telnet. The receiver can tell only while the
    source is the tuner.
  - `Avr::tuner_info` uses what the tuner reports when `Info::tuner` is
    unknown.
- Discovery with SSDP, and with mDNS when the `mdns` feature is on.

A command that the receiver would ignore without an answer is not sent when the
state shows why. The call returns an error that names the reason, for example
a Dirac filter that blocks tone control or Audyssey settings. The tactile
channel setters send anyway; `Avr::setting_status(Feature::TactileChannel)`
tells if the tactile transducer is off.

## Supported receivers

Denon and Marantz AV receivers with a network port. `connect` finds out the
type of the receiver, and the library adapts to it. The receiver generations
differ like this:

| Receivers | Differences |
|---|---|
| Without `AppCommand` | Read over the status pages. |
| From about 2011 to 2016 | More settings, see the `Older` query group in [Telnet queries](#telnet-queries). |
| Before about 2013 | Send `99` for the lowest volume and `995` for -80.5 dB. Both are read as the lowest volume. |
| From about 2015 | List in `Deviceinfo.xml` which `AppCommand` queries they answer. The tone control query and the `AppCommand0300.xml` queries are sent only if listed. |
| From about 2016 | HTTP on port 8080. List their features and value ranges in `Deviceinfo.xml`. Answer the HDMI output over HTTP. Give more settings over `AppCommand0300.xml`. |
| `CommApiVers` 0301 or higher | Have HEOS. Telnet checks the signal, see [Signal changes](#signal-changes). |

The library was tested on a Denon AVC-A10H. See [Not tested](#not-tested) for
the parts that did not run on a receiver.

## Receiver setup

- Set network control on the receiver so that the network stays on in
  standby (`NetworkControl::Always`). Then telnet answers also in standby.
  With `NetworkControl::WhenOn`, the network answers only while the receiver
  is on.
- The library uses these ports of the receiver: telnet on 23, HTTP on 80 or
  8080 (by model), the device description on 8080 or 60006 (by model), the
  web interface on 11080 or with HTTPS on 10443 (by model, see the `https`
  feature in [Features](#features-of-the-denon-marantz-crate)) and HEOS on
  1255. Discovery uses SSDP, and mDNS with the `mdns` feature.

## Install

The crates are not on crates.io yet. Use the repository:

```toml
[dependencies]
denon-marantz = { git = "https://github.com/henrikwidlund/rusty-denon-marantz" }
# What plays on HEOS, and the playback
denon-marantz-heos = { git = "https://github.com/henrikwidlund/rusty-denon-marantz" }
```

The library needs a tokio runtime. Add `features = ["heos"]` (or `mdns`,
`https`, `serde`) to the `denon-marantz` line for the parts that are off by
default, see [Features](#features-of-the-denon-marantz-crate). With the `heos`
feature, `denon_marantz::heos` is the `denon-marantz-heos` crate, so the second
line is not needed.

## Usage

`discover` searches the network for receivers with SSDP:

```rust,no_run
use denon_marantz::{DiscoveryConfig, discover};

async fn find() -> Result<(), denon_marantz::Error> {
    for receiver in discover(&DiscoveryConfig::default()).await? {
        println!("{} at {}", receiver.display_name(), receiver.host);
    }
    Ok(())
}
```

Pass the `host` of a receiver, or an address that you know, to `Avr::builder`:

```rust,no_run
use std::sync::Arc;
use denon_marantz::{Avr, Zone};
use tokio::sync::broadcast::error::RecvError;

async fn run() -> Result<(), denon_marantz::Error> {
    let avr = Arc::new(Avr::builder("192.0.2.20").connect().await?);
    let mut changes = avr.changes(); // subscribe before the start, so no change is missed
    let mut started = avr.start().await?; // the zones are in the state when this returns

    avr.zone(Zone::Main)?.set_volume_db(-35.0).await?;
    let _report = started.all_synced().await; // optional: wait for the telnet answers too

    loop {
        match changes.recv().await {
            Ok(change) => println!("{change:?}: {:?}", avr.snapshot().zone(Zone::Main)),
            // Some changes were lost. The state is still right, so read it again.
            Err(RecvError::Lagged(_)) => println!("{:?}", avr.snapshot().zone(Zone::Main)),
            Err(RecvError::Closed) => break,
        }
    }
    Ok(())
}
```

`Avr::with_state` reads the state without a copy, for example
`avr.with_state(|state| state.zone(Zone::Main).power)`.
`Avr::is_telnet_connected` tells if the telnet connection is open now.
While telnet waits to connect again after a drop, `Avr::telnet_connect` ends
the wait, so it tries at once, for example when the device that runs the
program wakes from standby. It does not try sooner than
`TelnetConfig::reconnect_min` after the drop or the last try.

### Start

`start` reads the zones over HTTP, opens telnet and returns. If the telnet port
does not answer, it waits for the connect timeout first. With the `heos`
feature, it also opens HEOS in the background on a receiver that has HEOS.
The waits do not wait for HEOS, see `Avr::watch_heos_status`.

In the background, the start then reads:

- On telnet first, on a receiver that is read with `AppCommand`: what HTTP
  does not give (quick select, toggles, the sound modes and the Dirac Live
  slots). Other receivers get the [query groups](#telnet-queries).
- Over HTTP, one after the other: the video signal page, the audio signal and
  the channels, the Audyssey settings, the video values and the HDMI output,
  and the web interface pages that say which settings are available. The
  channels page is read only if the audio signal request did not give the
  channels. A page that fails is asked once more.
- On telnet, if this start opened it and the receiver is read with
  `AppCommand`: the signal values that the other requests did not give.

A second `start` while one still runs gives `Error::StartRunning` and reads
nothing.

Pass `StartOptions` to `avr.start_with(..)` to:

- leave telnet or HEOS closed,
- skip the signal pages or the
  [settings without telnet](#settings-without-telnet),
- change how long `all_synced` waits (`StartOptions::telnet_wait`, 10 s).

More [query groups](#telnet-queries) in `TelnetConfig::query_groups` are asked
after the first queries, and `all_synced()` then takes longer. Commands go
before the queries, and the queries wait 250 ms after a command
(`AvrBuilder::background_pause`).

Dropping the `Started` value does not stop the start. `Started::stop()` stops
it, also while a page or the slow
[settings without telnet](#settings-without-telnet) wait for an answer.
`Started::stopper()` gives a handle that stops it from another task.

### Waits after the start

`start` returns when the zones are read and telnet is open, or its connect
has failed. Two waits can follow:

- `basic_synced()` waits until the HTTP reads and the pages are done.
- `all_synced()` also waits until the receiver has answered the telnet queries
  of the start, and each list answer has its `END` line. Then the values that
  only telnet gives are in the state.

Both are optional: values that arrive later come as events. Both return the
`StartReport`, which says what happened to each part. Both keep the report,
so `basic_synced()` and then `all_synced()` works. A wait that was stopped by
a timeout can be called again.

The report lists the start queries that got no answer in
`telnet_not_answered`:

- A query without an answer for `TelnetConfig::answer_quiet` (2 s) counts as
  not answered.
- A query whose answer comes late, but before the report, is not listed.
- If `StartOptions::telnet_wait` ends first, the list has all queries that
  were still open then.
- Queries that the library asks by itself, for example for a signal check, are
  not listed.
- `DC?` (digital codec) is not listed when it counts as not answered: many
  receivers that have the value do not answer it. `telnet_sync`,
  `telnet_ask_wait` and `telnet_refresh_wait` leave it out in the same way. A
  `DC?` that is still open when a time limit ends the wait is listed.
  `telnet_probe` gives it in `Probe::unknown`.

### Close

`avr.telnet_disconnect()` and `avr.heos_disconnect()` close the connections.
They wait up to one second for the receiver to close its side, so that it does
not lose the last command. `heos_disconnect` does not wait while a client from
`HeosPlayer::client` is kept.

Dropping the `Avr` closes them too, in the background, while the runtime
runs. The `Avr` is dropped only when nothing holds it. The start task holds
it until it ends, and with the `telnet` feature the `Started` value holds it
too. So call `Started::stop()` if the start still runs, and drop the
`Started` value.

### What the receiver offers

To decide what to show, ask `Info`:

- `offers(query)`, `offers_command(zone, &command)` and `offers_line(line)`:
  the receiver may have the value or accept the command. A value that the
  brand has no query for counts as missing, and so does a value of
  `Info::absent` (see [Telnet probe](#telnet-probe)). What the receiver does
  not tell counts as present.
- `offers_toggle(toggle)`: `offers` for the query of the toggle
  (`Toggle::query`). The subwoofer toggle also counts when `CV?` is offered,
  and the power of the main zone always counts.
- `supports(feature)`: a spec of the receiver generation has the feature.
  True if no spec is known.
- `readable_over_http(query)`: the receiver offers the value and an HTTP read
  gives it, so it is known without telnet.
- `http_reads(query)`: the `Avr` methods that read the value over HTTP, as
  `HttpReads` (`UPDATE`, `REFRESH`, `SIGNAL_AND_SETTINGS`, `SIGNAL_PAGES`).
  A caller that polls checks `intersects` with the methods it calls.
  `Avr::http_reads(query)` also leaves out what the receiver does not have,
  for example a missing web interface page. Ask it after the start.
  `http_reads_without(query, missing)` does the same with stored
  `MissingSources`.
- `quick_select_slots()`: how many quick selects the receiver has. It is
  the highest of the listed count, 5 (`DEFAULT_QUICK_SELECTS`) and
  `Info::reported_quick_selects`, at most 6 (`MAX_QUICK_SELECT`). The device
  information can list fewer than the receiver has (some list 4 and accept
  5). A listed `0` does not use the default of 5.
  `reported_quick_selects` is the highest quick select that the receiver
  has reported in its quick select names over telnet. The telnet connection
  raises it in `Avr::info()`: store `Avr::info()` again after a change of
  `Setting::QuickSelectNames` to keep it. `AvrBuilder::quick_selects` sets
  it for a connect without `AvrBuilder::known`, from `Probe::quick_selects`
  if that is not `None`. It replaces the value of `AvrBuilder::known`.
  `Avr::quick_select_slots()` gives the value of `Avr::info()`. Without an
  `Info`, the crate function `quick_select_slots(listed, reported)` gives
  the same, with `listed` as the listed count or `None`.
- `allows_quick_select(slot)`: the number is at most
  `quick_select_slots()`. `Info::offers_command` uses it.
  `Avr::has_quick_select(slot)` gives the same for `Avr::info()`.

### Web interface

The web interface is read on request, because it does not send changes.

- Port: if it is not known, the first read of the web interface finds it and
  sets `Info::web_interface_port` (see
  `AvrBuilder::web_interface_probe_ports`). The start can be this first read.
  Store `avr.info()` again after it if the port changed.
  `AvrBuilder::web_interface_port` sets the port. A port with HTTPS needs the
  `https` feature.
- Missing pages: a page that answers 404, or HTTP 500 to both tries of a
  read before it was ever read, is not asked again. If the receiver has no
  web interface, no page is asked. See `MissingSources::all_web_pages` and
  `MissingSources::web_interface`.

The calls:

```rust,no_run
async fn read_pages(avr: &denon_marantz::Avr) -> Result<(), denon_marantz::Error> {
    avr.update_speaker_details().await?;
    avr.update_source_details().await?;
    avr.update_settings_availability().await?;
    // Surround parameters, HDMI setup, video output.
    avr.update_detailed_availability().await?;
    // On-screen display, TV format, HDCP, 4K/8K per input.
    avr.update_video_details().await?;
    // Language, firmware update, triggers.
    avr.update_general_settings().await?;
    avr.update_system_settings().await?;
    // Not a web interface page: one request to AppCommand0300.xml for the
    // signal, the channels, Audyssey and the HDMI output.
    avr.update_signal_and_settings().await?;
    Ok(())
}
```

To read the values again, call `avr.refresh().await?`. If telnet is open, it
asks on telnet. On a receiver with `AppCommand.xml`, it also reads over HTTP
what telnet does not report: the zone names, and the dimmer, eco and auto
standby if `TelnetConfig::query_groups` has no `Device` group. If telnet is
not open, or closes before the queries are sent, it reads the zones over HTTP
and then the [settings without telnet](#settings-without-telnet). Your code
does not choose the way. The web interface pages and what plays have their
own calls.

### Signal

To see the video and audio signal now, call `avr.refresh_signal().await?`. Your
code does not choose the way:

- If telnet is open, it asks only telnet.
- If not, it reads the resolution, the audio signal and the channels with one
  fast request (`update_signal_and_settings`) if the receiver has it. It reads
  the HDR and color values from the web interface.

Auto low latency mode and quick frame transport come only from the web
interface. To read these pages also while telnet is open, for example after a
page failed at the start, call `refresh_signal_pages`.

The signal fields keep the values as the receiver sends them. Two methods of
`SignalState` add what the receiver leaves out:

- `effective_pixel_depth()` uses the output depth for the input when the
  receiver sends `0` (unknown) for an input signal. It gives no value for a side
  without a video signal, as the web interface does.
- `video_color()` joins the color space and BT.2020, for example
  `4:4:4/BT.2020`.

[Signal changes](#signal-changes) explains how the library finds signal
changes that the receiver does not send. [BT.2020](#bt2020) explains how it
reports BT.2020.

### What plays

To see what plays, call `avr.refresh_now_playing().await?`. It asks on telnet if
the connection is open and reads the status page if not, so your code does not
choose. The values reach `snapshot()` and `changes()` either way. Nothing asks
again by itself: call it again to see changes, for example on a timer.

### Method names and errors

The names say which way a call uses. `update_*` reads over HTTP, `telnet_*` uses
telnet, and `refresh`, `refresh_signal` and `refresh_now_playing` pick the way
for you. `refresh_signal_pages` always reads over HTTP. The setters are in the
controls: `avr.zone(..)`, `sound()`, `device()`, `tone()`, `tuner()`,
`video()`, `audyssey()` and `dirac()`. The values that the setters take are in
`denon_marantz::proto`.

`Avr::send` sends a `Command`: on telnet while it is open, over HTTP if not.
`Avr::telnet_send` and `Avr::http_send` always use one way.
`Avr::telnet_status` gives a watch channel that tells if telnet is connected.

The `update_*` calls that read pages say what happened to each page. A page
that the receiver does not have or refuses is not an error. A receiver that
cannot be reached is an error, see `Error::is_unreachable`.

`Error` has checks that tell what to do next:

- `Error::is_transient`: another try can work. The receiver could not be
  reached, telnet is not open now, or too many lines wait.
- `Error::is_unreachable`: the receiver did not answer in time
  (`is_timeout`) or the connection failed (`is_network`). Try again later.
- `Error::is_not_connected`: telnet is not open, so nothing was sent. After
  a lost connection the library opens it again by itself. If telnet was never
  opened or the program closed it, call `Avr::telnet_connect`.
- `Error::is_not_sent`: the request surely did not reach the receiver.
  Sending it again cannot run a command twice.
- `Error::is_invalid_input`: the value cannot be sent, for example a number
  out of range. Nothing was sent. Fix the value.
- `Error::is_invalid_config`: a setting is not valid. Fix the config.
- `Error::is_blocked`: the state of the receiver does not allow the call,
  for example tone control while a Dirac filter blocks it. Nothing was sent.
  The error names the reason. Change the other setting, or turn on the main
  zone, first.
- `Error::is_state_unknown`: the call needs a value that the state does not
  have yet, for example the value of a toggle. Try again after the receiver
  reports it.
- `Error::is_unsupported`: this receiver or zone does not have the function,
  or the call is a query, which works only over telnet. Another try the same
  way gives the same error.
- `Error::is_not_possible`: the HEOS item that plays does not allow the
  command, for example a pause of a station.
- `Error::is_rejected`: the receiver answered that it did not do the
  request: an HTTP error status (`is_status`, with `is_forbidden` for 403),
  or a HEOS command that failed.
- `Error::is_invalid_response`: the receiver answered, but the answer could
  not be used, or a TLS error came before the answer.

## Without telnet

The setters work over HTTP too. `avr.send(..)` and the controls use telnet while
it is open, and HTTP otherwise, with `GET /goform/formiPhoneAppDirect.xml`.
A program that does not want telnet never opens it: use
`avr.start_with(StartOptions::new().telnet(false))`. Over HTTP:

- The receiver answers `200` whether or not it did the command. On telnet it
  does not answer a command either. At a high rate, for example a held key,
  a command can be lost without an error.
- The receiver sends no events over HTTP.
- Queries (`PW?`) need telnet. They give `Error::QueryNeedsTelnet` whenever
  telnet is not connected, also while it connects again.
- After a command, the values that it changed are read. For example:
  - the power after a power command,
  - the volume and mute after a volume command,
  - the source and the sound mode after a source command or a quick select
    of the main zone, because the receiver keeps a sound mode for each
    source,
  - the dimmer, eco and auto standby after a command for one of them,
  - tone control, bass and treble after a tone control, bass or treble
    command of `avr.tone()`, or after `avr.send(..)` with such a command
    (these are of the main zone, whatever the zone of the call),
  - the Audyssey settings after an Audyssey command (not while telnet is open,
    which reports them),
  - the HDMI output after an HDMI output command (not while telnet is open,
    which reports it),
  - the band and frequency after an analog tuner command that tunes (band,
    frequency or preset) while the tuner plays,
  - the [settings without telnet](#settings-without-telnet) (not while telnet
    is open): the part with the setting after a command for one of them, the
    fast ones after a sound mode command, and all after a source command or a
    quick select of the main zone.

  The reads also follow a request that failed after it was sent: the
  receiver may have done the command. No read follows a power, volume,
  source or auto standby command for a zone that is not in `Info::zones`:
  the HTTP reads do not have that zone.

  The timing of these reads (change it with `AvrBuilder::follow_up_read`,
  `None` turns the reads off):

  - The read waits until no command came for 500 ms, and not longer than
    2 s, so a held key causes few reads.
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
- Commands go before the reads that wait, also those of the web interface.
  A read waits while a command waits or runs, and for 250 ms after it, so
  the receiver does the command first.
  - A read that has started is not stopped.
  - The read after a command does not wait for the pause.
  - Change the pause with `AvrBuilder::background_pause`. It is the same pause
    that telnet queries wait after a telnet command.
- Settings that no read after a command covers change in the state when you
  read them, for example with `update_signal_and_settings()`.
- The list of sound modes of the receiver needs telnet. Without it, select a
  mode by its name, for example `select_sound_mode("MOVIE")`, or by its group,
  for example `select_sound_mode_group(SoundModeGroup::Movie)`.

## HEOS

The `denon-marantz-heos` crate is a client for the HEOS CLI on TCP port 1255.
It keeps the state of each player: what plays, the play state, the position
and the repeat and shuffle modes. You read the state with `Heos::players` and
watch it with `Heos::changes`. It also:

- Controls the playback: play, pause, stop, next, previous, repeat and
  shuffle.
- Reads the queue, plays an item of it, removes items and clears it.
- Reads and plays HEOS Favorites and quick selects.
- Plays a stream from a URL, and an input of the device.

The client does not keep or control the volume and mute. Use the
`denon-marantz` crate for the volume and mute of a receiver: on the AVC-A10H,
the HEOS volume is shared by the zones. For other HEOS devices,
`denon-marantz-heos-proto` has the volume and mute commands of players and
groups, and `Heos::send` sends them.

```rust,no_run
use denon_marantz_heos::Heos;
use tokio::sync::broadcast::error::RecvError;

async fn run() -> Result<(), Box<dyn std::error::Error>> {
    let heos = Heos::connect("192.0.2.20").await?; // the state is read when this returns
    // `None` for some time after the device wakes up, see the notes below.
    let pid = heos.player_by_ip("192.0.2.20".parse()?).ok_or("no player")?;
    let mut changes = heos.changes();
    heos.play_preset(pid, 1).await?; // the first HEOS Favorite

    loop {
        match changes.recv().await {
            Ok(_) | Err(RecvError::Lagged(_)) => {
                // Reads the state without a copy.
                heos.with_player(pid, |state| {
                    println!("{:?}: {:?}", state.play_state, state.current_media());
                });
            }
            Err(RecvError::Closed) => break,
        }
    }
    Ok(())
}
```

The client keeps two connections: one for commands and one for events.

- It sends one command at a time. A command whose future is dropped before it
  is sent is not sent.
- If the device answers that it is busy, the command is sent once more after
  a short wait, before the commands behind it (`HeosConfig::busy_retry`,
  `None` turns it off). If the device is still busy, the command fails with
  `Error::Failed`, and `Error::is_busy` and `Error::is_transient` are true.
- It connects again after a drop, waits longer after each failed try, and then
  reads the state again.
- If the players cannot be read, the list stays as it was and the change is
  `Change::PlayersNotRead`. The client reads them again after a wait that
  starts at `HeosConfig::reconnect_min` and doubles up to 30 seconds (a
  longer `reconnect_min` stays as it is).
- If the device refuses to send change events, it connects again too, and
  waits longer after each refusal in a row. A refusal during `Heos::connect`
  can make the connect fail.
- `Heos::close` closes both connections and waits up to one second for the
  device to close its side. On a shared `Heos`, `Heos::shutdown` closes them
  without the wait. Dropping the `Heos` value closes them in the background,
  while the runtime runs.
- The timeouts and waits are fields of `HeosConfig`. Pass it to
  `Heos::connect_with`.

The `denon-marantz-heos-proto` crate has the protocol without IO.

With the `heos` feature, `Avr` opens HEOS too:

- The start opens it in the background on receivers with HEOS
  (`Info::has_heos`). Neither the start nor its waits wait for it.
- If the first connect fails, the status is `HeosPlayerStatus::Failed` with
  the reason, and `Avr::heos_start_error` has the error. The start then tries
  again after 1, 2, 5, 10 and 30 seconds, and then every 30 seconds, until a
  connect works, `Avr::heos_connect` opens HEOS, `Avr::heos_disconnect` runs
  or the `Avr` is dropped. In the first 3 seconds after the start, a receiver
  that is not reachable or a host name that is not resolved is tried again
  every 50 ms: the network is often not ready right after a wake-up.
  `Avr::heos_next_try` gives the time of the next try. `AvrBuilder::heos_retry`
  changes the waits or turns the tries off. A failed `Avr::heos_connect` does
  not try again.
- `StartOptions::heos(false)` turns off the HEOS start. `Avr::heos_connect`
  opens HEOS later, and `Avr::heos_disconnect` closes it.
- `Avr::watch_heos_status` says when the player of the receiver is found by
  its address or its serial number. `Avr::heos` then gives it for playback.
  `HeosPlayer::with_state` reads its state without a copy.
  `PlayerState::position_at` gives a `Position` that moves forward by itself
  while the player plays.
- `HeosPlayer::play_pause`, `play_next` and `play_previous` check the controls
  of the item that plays. `set_repeat` and `set_shuffle` keep the other mode.
- `Avr::heos_in_use` tells if HEOS plays in the main zone.
- `Avr::heos_changes` gives the changes of the players, also after HEOS was
  closed and opened again.
- Volume and mute stay on telnet and HTTP.

The `denon_marantz::heos` module is the `denon-marantz-heos` crate.

Notes about HEOS:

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

## Features of the `denon-marantz` crate

| Feature | Default | Adds |
|---|---|---|
| `telnet` | yes | Live events and commands on port 23, and `probe_tuner`. Needs `http`. |
| `http` | yes | AppCommand XML, the web interface and commands over HTTP. |
| `https` | no | HTTPS for the web interface. Port 443 and ports that end in 443 use it (`AvrBuilder::web_interface_port`), and the port search also tries 10443 (`AvrBuilder::web_interface_probe_ports`). Without it, a set HTTPS port makes `connect` fail. Accepts any certificate, because receivers use self-signed ones. Builds C code (`ring`): a cross build needs a C compiler for the target. Needs `http`. |
| `discovery` | yes | Receiver search with SSDP (`discover`, `discover_until`). Needs `http`. |
| `mdns` | no | Receiver search with mDNS too (`discover_mdns`, `discover_all`, `discover_all_until`). Starts a thread for each search. Needs `discovery`. |
| `heos` | no | The HEOS player of the receiver for playback (`Avr::heos`). Needs `http`. |
| `sensitive-logs` | no | Full messages in trace logs. With `heos`, also the text of JSON errors in HEOS debug logs. They can have personal data. |
| `serde` | no | `Serialize` and `Deserialize` for the values that a program stores: `Info` (for `AvrBuilder::known`), `MissingSources` (for `AvrBuilder::missing`), `Probe`, `FirmwareIds`, `QuerySet`, `StableId` and `PresetForm`. Also for `MacAddress`, `Source`, `ListedQuery` and `SamplingRate`. |

The `denon-marantz-heos` crate has one feature, `sensitive-logs` (off by
default): full lines in trace logs, and the text of JSON errors in debug
logs. They can have personal data.

## Crates

| Crate | Role |
|---|---|
| `denon-marantz` | Async client (tokio). |
| `denon-marantz-proto` | Protocol without IO. |
| `denon-marantz-discovery` | SSDP messages and mDNS service records, without IO. |
| `denon-marantz-heos` | Async HEOS client (tokio). |
| `denon-marantz-heos-proto` | HEOS protocol without IO. |
| `denon-marantz-shared` | Internal helpers of `denon-marantz` and `denon-marantz-heos`. No stable API. |

The `denon-marantz` crate re-exports the types that most programs need, for
example `Zone` and `Volume`. All others are in `denon_marantz::proto`.
The `denon-marantz-heos` crate does the same with `denon_marantz_heos::proto`.

Minimum supported Rust version: 1.100.

Client platforms: Linux, macOS and Windows, on x64 and arm64. CI builds and
tests on Linux and Windows; macOS is not tested in CI. The `https` feature
builds C code.

## Examples

Run them from the repository root. Replace the address with the one of your
receiver.

```sh
cargo run -p denon-marantz --example discover
cargo run -p denon-marantz --example status -- 192.0.2.20
cargo run -p denon-marantz --example watch -- 192.0.2.20
cargo run -p denon-marantz --example start -- 192.0.2.20
cargo run -p denon-marantz --example remote -- 192.0.2.20 volume -35
cargo run -p denon-marantz-heos --example heos_watch -- 192.0.2.20
cargo run -p denon-marantz-heos --example heos_remote -- 192.0.2.20
```

`http_check` tests commands over HTTP on a real receiver. It changes settings
and can switch power, so read the header of the file before you run it. The
header has the command to run it.

`status` prints the serial number of the receiver, and `discover` prints the
serial number and the MAC address of each receiver. Remove them before you
share the output. The output of `start` and `watch` can have personal data
too, for example the source of the main zone or a title that plays.

`start` shows how long `Avr::start` takes and what it read. `remote` runs one
command. The header of the file lists the commands.

`heos_watch` prints what changes. `heos_remote` reads commands from the
standard input, one per line. The header of the file lists the commands. The
output of both can have personal data, for example a title that plays.

## Logging

The crates use `tracing`. Your program needs a subscriber to see the logs, for
example `tracing-subscriber`. The examples, except `start`, read the level
from `RUST_LOG`:

- `RUST_LOG=denon_marantz=debug` shows the connect steps and the pages that
  could not be read.
- `RUST_LOG=denon_marantz_heos=debug` does the same for HEOS.
- `trace` shows each message, and for telnet the state of the open queries
  after each line. The `sensitive-logs` feature adds the full message text.
- `warn` also shows when two telnet connections in a row get no answer to the
  keep-alive query and no data in between. The receiver may need a restart.

[Log spans](#log-spans) explains which logs are in which span.

## Tested

All crates were tested on a Denon AVC-A10H, except the parts below.

## Not tested

These parts follow the protocol specifications and the other tested parts, but
have not run on a receiver:

- Marantz receivers. The commands and queries follow the Marantz protocol
  sheets and the Denon ones, but no Marantz receiver was available.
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
- The tuner and HD Radio. The AVC-A10H has no tuner. On it, only the form of
  the preset names (`OPTPN ?`) was checked, and a preset select gave no error
  and no tuner event.
- The tuner status page while the tuner plays. All captured pages are from
  other sources and have no band or frequency.
- Receivers that are older than the AVC-A10H. The effect speaker, center image
  and center gain texts (`PSEFF`, `PSCEI`, `PSCEG`) were confirmed by other
  users, not on a receiver here.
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
- The query `MNZST?` and the `MNZST` event of all zone stereo on other
  receivers.
- The tactile transducer channel (`CVTTR`) with a connected transducer. The
  AVC-A10H has none, and it ignores `CVTTR` while the transducer is off.
- Bass and treble of zone 2 and zone 3 from -14 to +14 dB in steps of 2 dB.
  The AVC-A10H has -10 to +10 dB in steps of 1 dB.
- The LFE level of a 7.1 channel input (`PSLFL`). The AVC-A10H gave no answer
  to `PSLFL ?`, and the setter was not sent to it.
- Favorite 4 (`ZMFAVORITE4`) and the lowest volume as `99` and `995`, which
  receivers from before about 2013 send.
- Balance (`BL`), the DAB tuner (`DA`) and `TPANOFF`. They follow the protocol
  specifications and are tested with unit tests and fake receivers only.
- The features and value ranges in `Deviceinfo.xml` of receivers other than
  the AVC-A10H. They are tested with captured files only.
- The reset of the channel levels with `CVZRL`.
- Texts that other receivers use, from the protocol specifications only: the
  subwoofer on and off as `CVSW ON` and `CVSW OFF` (some stereo receivers),
  MDAX medium as `PSMDAX MID` and `PSMDAX MED`, subwoofer level adjust
  (`PSSWL ON` and `PSSWL OFF`), and the delay time steps of `PSDEL`.
- The station name query on Marantz receivers. The Marantz specification of
  2022 lists `TPANNAME?` for the CINEMA 60 and CINEMA 70s (Europe and
  Australia models). The library sends `TFANNAME?` to both brands and reads
  both answers. Not tested on a Marantz receiver.
- Auto lip sync on Marantz receivers. The Marantz specifications label
  `SSHOSALS ON` as "auto lip sync disable" and `SSHOSALS OFF` as "enable". The
  library treats `ON` as on. Not tested on a Marantz receiver.
- `CV?` after a `PSSWR ?` without an answer, and in place of an absent
  `PSSWR ?`. It is tested with fake receivers only: the AVC-A10H answers
  `PSSWR ?`.
- Marantz receivers do not get `PSRSZ ?`, `PSDEL ?`, `PSRSTR ?` and
  `PSEFF ?`, because no Marantz specification lists them. It is not known if
  some Marantz receivers answer them. See
  [What the receiver offers](#what-the-receiver-offers).
- The restorer mode of `AppCommand0300.xml` on Marantz receivers is read as
  MDAX, because their `Deviceinfo.xml` calls it M-DAX. No Marantz answer was
  captured.
- The speaker queries `SSSPC ?`, `SSCFR ?`, `SSAEQLRS ?` and `SSLEV ?` on
  Marantz receivers. No specification lists them; they come from the
  AVC-A10H.
- Sound settings that the receiver ignores in some modes, for example delay
  time, dialog control and effect level. The receiver sends no answer or
  error, so the state shows no change.
- The settings of older receivers: Pro Logic mode (`PSMODE`), surround back
  mode (`PSSB`), dynamic compression (`PSDCO`), auto flag detect (`PSAFD`),
  Dialog Level Adjust (`PSDIL`), Audyssey DSX (`PSDSX`, `PSSTW`, `PSSTH`), the
  Pro Logic IIz height gain (`PSPHG`), front height output (`PSFH`),
  InstaPrevue (`MNPRV`) and center gain (`PSCEG`). They follow the Denon
  protocol specifications of 2011 to 2016 and the Marantz ones of 2013 to
  2016, and are tested with unit tests only. `PSDIL` is in the Denon and
  Marantz specifications of 2014 to 2017. The AVC-A10H does not answer
  `PSFH: ?`.
- Which sound settings are answered in Super Stadium, Classic Concert, Wide
  Screen and the `PLII` Music, Neo:6 Music and Neo:X Music modes
  (`SoundModeUse`). These are based on the settings that each mode uses, not
  on a test. The AVC-A10H has none of these modes. The specs do not say in
  which modes center level (`PSCLV`) is answered, so a refresh or group wait
  does not wait for it while the sound mode is known.
- Tuner presets in the form A1 to G8, and the preset limits of
  `SpecGeneration::network_presets`. They follow the protocol specifications.
- The network audio controls of older receivers: next, previous, repeat,
  random, cursor, pages and the preset names (`NSH`). The AVC-A10H gave no
  answer to the ones that were sent, and they had no effect.
- Dirac filters other than Dirac ART. Only Dirac ART was tested for locking the
  channel levels and the crossovers.
- The value `WhenOn` of the network control setting: the network answers only
  while the receiver is on. Only `Always` was seen. A receiver needs some time
  after power on before the network answers.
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
- TCP keepalive on the telnet and HEOS connections. A test checks that the
  options are set. Finding a receiver that loses power was not tested.

## Notes about receivers

- Some changes made in the receiver menu or with its remote are pushed on
  telnet, some are not. Changes from the web interface and the apps are.
- The protocol specification says to wait 1 second after `PWON` before the next
  command (4 seconds for older models). A receiver that wakes up ignores
  commands that come too soon. After a power-on command while the state shows
  no zone on, the library holds the next telnet line for
  `TelnetConfig::power_on_hold` (0.5 seconds by default). A slower model may
  need a longer time.
- `PWON` (the whole receiver) also switches on zone 2 and zone 3, and `ZMON`
  only the main zone. When the receiver comes on, it sets the volume to its
  power-on level, so the volume after a power on is not the one before.
- The receiver can ignore a source command that comes a few seconds after
  another source command, on telnet and over HTTP. This was seen with an input
  that switches a trigger output (to power on a device), and not with an input
  that does nothing else.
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
- The library only reads from the web interface. It never writes to it.

## Details

This part has more options and explains more of the behavior. Most programs do
not need it. [docs/ARCHITECTURE.md][internals] explains
how some parts work inside.

### Connection settings

`TelnetConfig`, `HttpConfig`, `Adaptive`, `FollowUpRead`, `HeosConfig`,
`HeosRetry` and `DiscoveryConfig` can get new fields in later versions.
Start from `Default::default()` and set the fields you need:

```rust,no_run
use std::time::Duration;
use denon_marantz::{Avr, TelnetConfig};

async fn connect() -> Result<Avr, denon_marantz::Error> {
    let mut telnet = TelnetConfig::default();
    telnet.reconnect_max = Duration::from_secs(10);
    Avr::builder("192.0.2.20").telnet_config(telnet).connect().await
}
```

`AvrBuilder` takes the configs with `telnet_config`, `http_config`,
`web_interface_config`, `heos_config`, `heos_retry` and `follow_up_read`.
For `AvrBuilder::web_interface_config`, start from
`HttpConfig::web_interface()`. For `DiscoveryConfig::http`, start from
`HttpConfig::description()`.

The library spaces what it sends, so that a receiver is not overloaded.
`HttpConfig::pacing` sets the time between HTTP requests: `Pacing::Fixed`, or
`Pacing::Adaptive`, which follows how fast the receiver answers.
`TelnetConfig::command_interval` and `TelnetConfig::query_interval` (50 ms
each) set the shortest time between two telnet lines.

Each config has `check()`. `AvrBuilder::connect`, discovery and
`Heos::connect_with` check the configs first and return an `InvalidConfig`
error if a value is not valid.

### Settings without telnet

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

### Connect from stored values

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

### Telnet probe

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

### Short network loss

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

### Telnet queries

Without `start`, `update()` reads the zones over HTTP and `telnet_connect()`
opens telnet. The connection then fetches the groups in
`QueryGroup::START_ORDER` (core, names, toggles and signal). The other groups
are fetched with `telnet_refresh_group`, or all of them by setting
`TelnetConfig::query_groups` to `QueryGroup::DEFAULT_ORDER`.

Some receivers report the subwoofer as `CVSW ON` or `CVSW OFF` in the answer
to `CV?`, and may not answer `PSSWR ?`. The library then reads the subwoofer
from `CV?` (see [Subwoofer query][subwoofer-query]). If
the groups have `CV?`, refresh `QueryGroup::Sound` to read the subwoofer of
such receivers again.

The receiver does not send the values that depend on a changed value, for
example the Dirac Live filters when the speaker preset changes. The library
does not ask for them. A client that shows such values listens for the event
and asks for exactly those values with `telnet_ask`, for example
`Query::DiracFilter` and `Query::DiracSlots`. A client that does not show them
does not need to. `Setting::quiet_changes` lists these values for a change. A
busy receiver can leave such a query without an answer. `telnet_ask_wait` gives
the queries that were not answered, to ask them once more. A receiver that does
not have a value never answers its query. A `DC?` that counts as not answered
is not given. `AskWait::quiet_missed` has it.
`denon_marantz_proto::BLOCK_RULES` lists the settings that stop others from
changing, for example a Dirac filter that blocks tone control.
`denon_marantz_proto::telnet::changes_speaker_setting` tells if a command line
changes a speaker setting, for example a channel level. `selects_speaker_preset`
and `selects_dirac_slot` tell if it selects a speaker preset or a Dirac Live
filter slot. `turns_main_zone_on` and `selects_main_source` tell if it turns
the main zone on or selects the source of the main zone. `Command` has methods
with the same names. The library sends these commands like any other: a
program decides what it does with the answer.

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

### Signal changes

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

[Signal hints and checks][signal-hints] lists
the lines and the rules.

### BT.2020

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

### Log spans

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

## Links

- [CHANGELOG.md][changelog]: changes of each version.
- [CONTRIBUTING.md][contributing]: how to help.
- [SECURITY.md][security]: how to report a security problem.
- [docs/ARCHITECTURE.md][architecture]: how the crates and the
  connections work together, and how some parts work inside.
- API documentation: run `cargo doc --open --all-features` in the repository.

## Development

Comments wrap at 100 columns. Stable rustfmt cannot do this, so
`tools/fmt-comments.sh` formats the code and wraps the comments with nightly
rustfmt of a fixed date. CI checks it. The pre-commit hook in `.githooks`
checks it before each commit, once it is turned on with
`git config core.hooksPath .githooks`.

```sh
rustup toolchain install "$(tools/fmt-comments.sh --toolchain)" --profile minimal --component rustfmt
git config core.hooksPath .githooks # optional: turns the pre-commit hook on
```

[CONTRIBUTING.md][checks] has the full list of checks to run before a PR,
with the checks for each feature set and for the fuzz crate.

Fuzz targets for the parsers are in `fuzz/`. Benchmarks use `criterion`.

## Credits

This library is not a port, but parts of it are based on
[denonavr](https://github.com/ol-iver/denonavr) (MIT), a Python library by
Oliver Götz and contributors. Some of the logic for how the receivers work
comes from that project, for example how `AppCommand` requests are built.
The HEOS crates follow the HEOS CLI protocol specification.

This project is not made or supported by Denon or Marantz. Denon and Marantz
are trademarks of their respective owners. Other names are the property of
their respective owners.

## License

MIT ([LICENSE][license]).

[internals]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/ARCHITECTURE.md#internals
[subwoofer-query]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/ARCHITECTURE.md#subwoofer-query
[signal-hints]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/ARCHITECTURE.md#signal-hints-and-checks
[changelog]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/CHANGELOG.md
[contributing]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/CONTRIBUTING.md
[security]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/SECURITY.md
[architecture]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/ARCHITECTURE.md
[checks]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/CONTRIBUTING.md#checks-before-a-pull-request
[license]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/LICENSE
