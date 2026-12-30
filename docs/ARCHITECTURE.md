# Architecture

This document is for developers who change the library. It shows the crates,
how data moves between a receiver and a program, where the code is, and how
some parts work inside. The [README](../crates/denon-marantz/README.md) explains
how to use the library.

## Crates

The `*-proto` crates and `denon-marantz-discovery` have no IO. They parse and
build messages. The other crates do the IO with tokio.

Dashed arrows are optional dependencies. The label lists the features of
`denon-marantz` that turn them on directly. Any one of the listed features is
enough. `telnet`, `discovery`, `heos`, `mdns` and `https` turn on `http`, and
`mdns` turns on `discovery`.

```mermaid
flowchart TD
    dm[denon-marantz]
    proto[denon-marantz-proto]
    disc[denon-marantz-discovery]
    heos[denon-marantz-heos]
    heosproto[denon-marantz-heos-proto]
    shared[denon-marantz-shared]

    dm --> proto
    dm -.->|discovery| disc
    dm -.->|heos| heos
    dm -.->|"telnet, http"| shared
    heos --> heosproto
    heos --> shared
```

## Data flow in `denon-marantz`

1. `discover` finds receivers with SSDP and reads the device description of
   each answer over HTTP. With the `mdns` feature, `discover_all` uses mDNS
   too. The program passes the host of a found
   receiver to `Avr::builder`.
2. `AvrBuilder::connect` reads `Deviceinfo.xml` and the device description
   over HTTP to find the kind of receiver, its HTTP port, brand and model.
   With `AvrBuilder::known` it sends no request.
3. `Avr::start` reads the zones over HTTP. Telnet, the other HTTP reads and,
   with the `heos` feature, HEOS fill in the rest in the background. If the
   port of the web interface is not known (`AvrBuilder::web_interface_port`
   or a stored `Info`), its first read finds it: by default it asks port
   11080 and, with the `https` feature, port 10443 at the same time.
4. Every receiver value goes through `Channels`, which keeps the `State` and
   sends a `Change` for each change. HEOS has its own state and its own
   changes: `HeosLink` holds a `Heos` client of the `denon-marantz-heos`
   crate. The background task of that client owns two connections, one for
   commands and one for events.
5. Commands use telnet while it is open, and HTTP otherwise.

`discover` needs the `discovery` feature, the telnet task needs `telnet`, a
web interface on an HTTPS port needs `https`, and `Avr::heos` needs `heos` and
a receiver with HEOS.

```mermaid
flowchart LR
    subgraph receiver[Receiver]
        ssdp["SSDP 1900 / mDNS"]
        http["HTTP 80 or 8080: AppCommand, status pages,<br/>web interface 11080 or HTTPS 10443 (probed)"]
        telnet["Telnet 23"]
        heosport["HEOS 1255"]
    end

    subgraph dm[denon-marantz]
        discover["discover"]
        builder["AvrBuilder::connect<br/>(identify)"]
        avr["Avr"]
        controls["Controls: zone, sound,<br/>device, tone, tuner, video,<br/>audyssey, dirac"]
        httpclient["HttpClient<br/>(Pacer, Priority)"]
        telnettask["Telnet task"]
        channels["Channels"]
        heoslink["HeosLink"]
    end

    subgraph heos[denon-marantz-heos]
        heosclient["Heos<br/>(task with a command and<br/>an event connection)"]
    end

    subgraph proto[denon-marantz-proto]
        parsers["AppCommand and page parsers"]
        decoder["LineDecoder, Message"]
        state["State::apply_*"]
    end

    ssdp --> discover
    discover --> httpclient
    discover -->|"host"| builder
    builder --> avr
    builder --> httpclient

    controls --> avr
    avr -->|"reads; send: no telnet"| httpclient
    avr -->|"send: telnet open"| telnettask

    httpclient <--> http
    telnettask <--> telnet
    heoslink --> heosclient
    heosclient <--> heosport

    httpclient --> parsers --> state
    telnettask --> decoder --> state
    state --> channels

    channels -->|"state, snapshot, changes"| app([Program])
    avr --> heoslink
    heoslink -->|"heos, heos_changes"| app
```

## Where the code is

`denon-marantz` (`crates/denon-marantz/src`):

| Files | Job |
|---|---|
| `lib.rs` | The public exports and the feature gates. |
| `avr.rs` | `Avr` and `AvrBuilder`: connect, state, reads over HTTP, `send`. |
| `avr/start.rs` | `Avr::start`, `Started` and the background reads of the start. |
| `avr/follow_up.rs` | Reads of the values that a command over HTTP changed. |
| `avr/probe.rs` | The firmware id and `Avr::telnet_probe`. |
| `avr/web_interface.rs` | The client of the web interface, its port and its pages. |
| `identify.rs` | Finds the kind of receiver on a host. |
| `telnet.rs` | The telnet task: connection, queries, pacing, signal hints and checks. |
| `tuner_probe.rs` | `probe_tuner`, with its own telnet connection. |
| `http.rs`, `http/tls.rs`, `pacer.rs`, `priority.rs` | `HttpClient`, the spacing of requests, and commands before reads. |
| `channels.rs` | Keeps the `State` and publishes each `Change`. |
| `command.rs` | Commands as text, for telnet and for HTTP. |
| `zone_control.rs`, `sound_control.rs`, `device_control.rs`, `tone_control.rs`, `tuner_control.rs`, `video_control.rs`, `audyssey.rs`, `dirac.rs` | The controls with the typed setters. |
| `status.rs` | Tells if a setting can be changed now. |
| `details.rs` | What happened to each page of a web interface read. |
| `ids.rs` | Tells if two receivers are the same one. |
| `discovery.rs`, `discovery/mdns.rs` | The receiver search. |
| `heos_link.rs` | The HEOS connection of an `Avr`. |
| `error.rs`, `log.rs` | Errors and log spans. |

The other crates:

| Crate | Files | Job |
|---|---|---|
| `denon-marantz-proto` | `telnet/` | Telnet lines: decoder, events, commands, queries and the query groups. |
| | `appcommand/`, `status_page.rs` | The HTTP requests and answers for the state. |
| | `device_info.rs`, `device_description.rs`, `capabilities.rs`, `spec.rs` | What a receiver is and what it offers. |
| | `state.rs` | `State` and its `apply_*` functions. |
| | the other files | Most hold one kind of value or one web interface page. Some are small helpers. |
| `denon-marantz-discovery` | `ssdp.rs`, `mdns.rs` | SSDP search requests and answers, and the mDNS service records. |
| `denon-marantz-heos` | `client.rs`, `worker.rs`, `state.rs` | `Heos`, its background task and the state of the players. |
| `denon-marantz-heos-proto` | `command.rs`, `response.rs`, `event.rs`, `decoder.rs` | HEOS commands, answers and events. |
| `denon-marantz-shared` | `tcp.rs`, `task.rs`, `host.rs`, `time.rs` | Helpers of the two IO crates. |

## Internals

The README gives a short form of these parts:
[Telnet queries](../crates/denon-marantz/README.md#telnet-queries),
[Signal changes](../crates/denon-marantz/README.md#signal-changes) and
[Close](../crates/denon-marantz/README.md#close).

### Subwoofer query

Some receivers report the subwoofer as `CVSW ON` or `CVSW OFF` in the answer
to `CV?`, and may not answer `PSSWR ?`. So if the groups do not have `CV?` and
the receiver offers it, the connection asks `CV?` each time `PSSWR ?` gets no
answer. If `Info::absent` has `Query::Subwoofer`, `CV?` takes the place of
`PSSWR ?` in each list of group queries, with the same conditions. If the
groups have `CV?`, refresh `QueryGroup::Sound` to read the subwoofer of such
receivers again.

### Signal hints and checks

Some receivers do not send all signal changes on telnet. Two things fill the
gaps: hints and checks.

**Hints.** When the signal changes, some receivers send one of these lines:

- a line that starts with `MS` (the sound mode, also a quick select) or
  `SSINFAISSIG`, also with the same value,
- a new audio sample rate (`SSINFAISFSV`).

After the first such line, telnet waits a random time
(`TelnetConfig::signal_wait_min` and `signal_wait_max`, 0.3 to 1.2 s). Then it
asks for the video signal and the channels. Answers to queries of this
connection are not hints.

- A line with a known input resolution in the meantime, for example the answer
  to another client's query, leaves out the video queries. The receiver sends
  answers to every telnet client.
- When the answer has no input resolution yet (`---` or empty), telnet asks
  for the video signal once more after 1 s.

The exact rules, also for a hint while a read is already due, are in
`openspec/specs/signal-tracking/spec.md`.

**Checks.** Some changes come without any line, for example a PCM start
without a sample rate, or SDR to Dolby Vision with the same audio. So on
receivers with `CommApiVers` 0301 or higher, while the main zone is on, telnet
asks for the input resolution, HDR, audio signal, sample rate, sound and
channels every `TelnetConfig::signal_check` (5 s, `None` turns it off).

- There is no such check without telnet.
- It leaves out a query when its line came since the last check and this
  connection did not ask for it, for example because another client or the
  web interface asked.
- If the resolution or HDR changed, it asks for the whole video signal. If
  another client asked only for the resolution, the other video values can
  stay old.
- A query that was not answered three times in a row is left out until a line
  for it comes.
- The video queries are left out while a video read is due or waits for its
  write or its answers.
- Values of `Info::absent` are left out.
- A random wait of up to 0.5 s is added to each wait before a check.

**Absent values.** Some receivers do not have HDR (`SSINFSIGHDR ?`), the FRL
rate (`SSINFSIGFRL ?`) or the extended colorimetry (`SSINFSIGECI ?`), and
never answer these queries.

- Telnet counts each such query that the receiver handled without an answer,
  while the main zone is on. A query counts as handled when a query that was
  written after it is answered, and no older query is answered after that.
  A line of a list does not count as an answer to an older query.
- After three such misses in a row, telnet adds the value to `Info::absent`
  and leaves its query out.
- Any line of the value removes it from `Info::absent` and starts the count
  again.
- The count is kept over the connections of one `Avr`.
- `Avr::watch_absent` gives each change.
- `telnet::Absent` holds the set. It shares the `Info` of the `Avr`.

### Close and connect again

Telnet and HEOS connect again by themselves after a lost connection. The wait
grows after each failed try (`reconnect_min` to `reconnect_max` in
`TelnetConfig` and `HeosConfig`). A lost connection is dropped at once,
without `tcp::close`. A failed first HEOS connect of the start is tried again
by the start task (`HeosRetry`). During each wait, `Avr::heos_connect` and
`Avr::heos_disconnect` do not wait for it.

For telnet, the worker keeps the wait over connections: a connection shorter
than `TelnetConfig::stable_after` makes the next wait twice the wait before
it, and a longer one starts again at `reconnect_min`. The default of
`stable_after` is zero, so every connection counts as long enough. The first
connection of a task had no wait before it, so the wait after it starts at
`reconnect_min`.
`Avr::telnet_connect` and `Avr::start` end a telnet wait through a `Notify`
that the worker listens to only while it waits, never sooner than
`reconnect_min` after the loss or the last try. A call during a try is kept
in a flag and ends the wait after that try. A call while the connection is
open is dropped when it is lost.

A stop closes the connection with `tcp::close`: it shuts down the write side
and reads until the receiver closes its side, for at most `CLOSE_LIMIT` (1 s).
A socket that is closed with unread data sends a reset, and the receiver can
then lose the last command. A stop comes from `Avr::telnet_disconnect`,
`Avr::heos_disconnect`, `Heos::shutdown`, `Heos::close`, or the drop of an
`Avr` or a `Heos`. The disconnect calls and `Heos::close` wait for the close,
except `Avr::heos_disconnect` while a client from `HeosPlayer::client` is kept.
A drop only tells the task to stop, and the task closes in the background while
the runtime runs. `probe_tuner` closes its connection the same way.
