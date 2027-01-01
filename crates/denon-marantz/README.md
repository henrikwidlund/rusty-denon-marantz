# denon-marantz

Async Rust library to monitor and control Denon and Marantz AV receivers.
The HEOS crates read what plays on HEOS devices and control the playback.

Contents:

- [Terms](#terms)
- [What it does](#what-it-does)
- [Supported receivers](#supported-receivers)
- [Receiver setup](#receiver-setup)
- [Install](#install)
- [Quick start](#quick-start)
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
- [Tested devices](#tested-devices)
- [Details](#details): the connection settings, and links to more options
  and more about the behavior
  - [Connection settings](#connection-settings)
- [Links](#links), [Development](#development), [Credits](#credits) and
  [License](#license)

## Terms

- **`AppCommand`**: XML requests that a receiver answers over HTTP. One
  request asks for several values. The library sends them to
  `AppCommand.xml` and, for more settings of receivers from about 2016, to
  `AppCommand0300.xml`.
- **Status pages**: XML pages that older receivers give over HTTP, for
  example `formMainZone_MainZoneXmlStatus.xml`. The library reads a receiver
  without `AppCommand` from them. What plays is also read from a status page
  (network audio, HD radio, tuner).
- **Device information** (`Deviceinfo.xml`): an XML file that a receiver
  gives over HTTP. It names the model, the zones and `CommApiVers`. On newer
  receivers it also lists the features, the value ranges and the `AppCommand`
  queries that the receiver answers.
- **Device description**: the UPnP description of a receiver
  (for example `description.xml`). It names the manufacturer, the model, the
  serial number and the name that the user sees. It is not the same as the
  device information.
- **Web interface**: pages that a receiver gives over HTTP on a separate
  port (11080, or 10443 with HTTPS). They have values that telnet and
  `AppCommand` do not give. The library only reads them.
- **`CommApiVers`**: the version of the communication API of a receiver, for
  example `0301`. It is a value of the device information
  (`Info::comm_api_version`). With the brand, it tells which protocol
  specifications the receiver follows.
- **Quick select**: a numbered slot of a zone in which the receiver stores
  the current settings of the zone. A command calls them again. Marantz
  receivers call it SMART select. HEOS has its own quick selects, see
  [HEOS](#heos).
- **Query group** (`QueryGroup`): a group of telnet queries that ask for
  related values, for example `Core` or `Signal`. A program chooses which
  groups the telnet connection asks.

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
| From about 2011 to 2016 | More settings, see the `Older` query group in [Telnet queries][telnet-queries]. |
| Before about 2013 | Send `99` for the lowest volume and `995` for -80.5 dB. Both are read as the lowest volume. |
| From about 2015 | List in `Deviceinfo.xml` which `AppCommand` queries they answer. The tone control query and the `AppCommand0300.xml` queries are sent only if listed. |
| From about 2016 | HTTP on port 8080. List their features and value ranges in `Deviceinfo.xml`. Answer the HDMI output over HTTP. Give more settings over `AppCommand0300.xml`. |
| `CommApiVers` 0301 or higher | Have HEOS. Telnet checks the signal, see [Signal changes][signal-changes]. |

The library was tested on a Denon AVC-A10H. See
[docs/device-notes.md][not-tested] for the parts that did not run on a
receiver.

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

## Quick start

This program connects to a receiver and prints the state of the main zone.
It needs `tokio` with the `macros` and `rt` features in `Cargo.toml`:

```toml
tokio = { version = "1", features = ["macros", "rt"] }
```

```rust,no_run
use std::sync::Arc;
use denon_marantz::{Avr, Zone};

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<(), denon_marantz::Error> {
    // Replace the address with the one of your receiver.
    let avr = Arc::new(Avr::builder("192.0.2.20").connect().await?);
    let _started = avr.start().await?; // the zones are in the state when this returns
    println!("{:?}", avr.snapshot().zone(Zone::Main));
    Ok(())
}
```

[Usage](#usage) shows how to find a receiver, watch changes and send
commands. [Examples](#examples) has programs that you can run.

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
feature, it also opens HEOS in the background, and the waits do not wait for
it, see [HEOS](#heos).

In the background, the start then reads:

- On telnet first, on a receiver that is read with `AppCommand`: what HTTP
  does not give (quick select, toggles, the sound modes and the Dirac Live
  slots). Other receivers get the [query groups][telnet-queries].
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
  [settings without telnet][settings-without-telnet],
- change how long `all_synced` waits (`StartOptions::telnet_wait`, 10 s).

More [query groups][telnet-queries] in `TelnetConfig::query_groups` are asked
after the first queries, and `all_synced()` then takes longer. Commands go
before the queries, and the queries wait 250 ms after a command
(`AvrBuilder::background_pause`).

Dropping the `Started` value does not stop the start. `Started::stop()` stops
it, also while a page or the slow
[settings without telnet][settings-without-telnet] wait for an answer.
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
  `Info::absent` (see [Telnet probe][telnet-probe]). What the receiver does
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
- `quick_select_slots()`: how many quick selects the receiver has, at most 6
  (`MAX_QUICK_SELECT`). [Quick select slots][quick-select-slots] has the
  rules.
- `allows_quick_select(slot)`: the number is at most
  `quick_select_slots()`. `Info::offers_command` uses it.
  `Avr::has_quick_select(slot)` gives the same for `Avr::info()`.

### Web interface

The web interface is read on request, because it does not send changes. The
library only reads from it. It never writes to it.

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
and then the [settings without telnet][settings-without-telnet]. Your code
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

[Signal changes][signal-changes] explains how the library finds signal
changes that the receiver does not send. [BT.2020][bt2020] explains how it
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
  - the [settings without telnet][settings-without-telnet] (not while telnet
    is open): the part with the setting after a command for one of them, the
    fast ones after a sound mode command, and all after a source command or a
    quick select of the main zone.

  The reads also follow a request that failed after it was sent: the
  receiver may have done the command. No read follows a power, volume,
  source or auto standby command for a zone that is not in `Info::zones`:
  the HTTP reads do not have that zone.

  [Reads after a command over HTTP][follow-up-reads] has the timing of
  these reads. Change it with `AvrBuilder::follow_up_read`; `None` turns the
  reads off.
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
    // `None` for some time after the device wakes up, see docs/device-notes.md.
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

[docs/device-notes.md][heos-notes] has notes about what HEOS devices do, for
example after a wake-up.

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

[Log spans][log-spans] explains which logs are in which span.

## Tested devices

All crates were tested on a Denon AVC-A10H. Some parts follow the protocol
specifications and the other tested parts, but have not run on a receiver,
for example Marantz receivers, receivers without `AppCommand`, the tuner and
HEOS devices other than the receiver.

[docs/device-notes.md][device-notes] has the full lists: what was tested,
what was not, and what receivers and HEOS devices do that a program must
know.

## Details

Most programs do not need this part. It has the connection settings.
[docs/usage-details.md][usage-details] has more options and explains more of
the behavior:

- [Settings without telnet][settings-without-telnet]: the settings that the
  start reads over HTTP when telnet is not connected.
- [Reads after a command over HTTP][follow-up-reads]: when the changed
  values are read.
- [Connect from stored values][stored-values]: a connect without requests,
  the id of a receiver, and the HTTP sources that a receiver does not have.
- [Quick select slots][quick-select-slots]: how the count is found.
- [Telnet probe][telnet-probe]: find the values that a receiver does not
  have.
- [Short network loss][network-loss]: try a request again when the network
  is down for a moment.
- [Telnet queries][telnet-queries]: the query groups, the waits for answers
  and the queries that are not sent.
- [Signal changes][signal-changes]: how signal changes are found.
- [BT.2020][bt2020]: how BT.2020 is reported.
- [Log spans][log-spans]: which logs are in which span.

[docs/ARCHITECTURE.md][internals] explains how some parts work inside.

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

## Links

- [CHANGELOG.md][changelog]: changes of each version.
- [CONTRIBUTING.md][contributing]: how to help.
- [SECURITY.md][security]: how to report a security problem.
- [docs/ARCHITECTURE.md][architecture]: how the crates and the
  connections work together, and how some parts work inside.
- [docs/usage-details.md][usage-details]: more options and more about the
  behavior.
- [docs/device-notes.md][device-notes]: what was tested, what was not, and
  notes about receivers and HEOS devices.
- [docs/adr/README.md][adr]: the decisions and their reasons.
- [docs/workflow.md][workflow]: how work is planned.
- [openspec/README.md][openspec]: the specs of the behavior.
- [AGENTS.md][agents]: rules for coding agents and contributors.
- API documentation: run `cargo doc --open --all-features` in the repository.

## Development

For developers. How to set up the tools and which checks to run:
[CONTRIBUTING.md, Setup][setup].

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
[usage-details]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md
[settings-without-telnet]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md#settings-without-telnet
[follow-up-reads]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md#reads-after-a-command-over-http
[stored-values]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md#connect-from-stored-values
[quick-select-slots]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md#quick-select-slots
[telnet-probe]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md#telnet-probe
[network-loss]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md#short-network-loss
[telnet-queries]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md#telnet-queries
[signal-changes]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md#signal-changes
[bt2020]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md#bt2020
[log-spans]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/usage-details.md#log-spans
[changelog]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/CHANGELOG.md
[contributing]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/CONTRIBUTING.md
[security]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/SECURITY.md
[architecture]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/ARCHITECTURE.md
[device-notes]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/device-notes.md
[not-tested]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/device-notes.md#not-tested
[heos-notes]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/device-notes.md#notes-about-heos
[setup]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/CONTRIBUTING.md#setup
[adr]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/adr/README.md
[workflow]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/docs/workflow.md
[openspec]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/openspec/README.md
[agents]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/AGENTS.md
[license]: https://github.com/henrikwidlund/rusty-denon-marantz/blob/main/LICENSE
