# Architecture

This document is for developers who change the library. It shows the crates,
how data moves between a receiver and a program, where the code is, and how
some parts work inside. The [README](../crates/denon-marantz/README.md) explains
how to use the library.

The reasons for the design are in the [ADR index](adr/README.md). The
behavior is specified in [the specs](../openspec/README.md#the-specs).

Contents:

- [Terms](#terms): the words that this document, the ADRs and the specs use
- [Crates](#crates): the crates and which one depends on which
- [Data flow in `denon-marantz`](#data-flow-in-denon-marantz): how values
  move between a receiver and a program
- [Where the code is](#where-the-code-is): which file does what
- [Tasks](#tasks): the background tasks and what starts and stops them
- [TCP](#tcp): how telnet and HEOS connect, write and close
- [Limits](#limits): the sizes and counts, and what happens above them
- [Tests and tools](#tests-and-tools): where the tests, the fuzz targets and
  the examples are
- [Internals](#internals): how some parts work inside
  - [Subwoofer query](#subwoofer-query)
  - [Signal hints and checks](#signal-hints-and-checks)
  - [Close and connect again](#close-and-connect-again)

## Terms

- **`AppCommand`**, **status pages**, **device information**
  (`Deviceinfo.xml`), **device description**, **web interface**,
  **`CommApiVers`**, **quick select**, **query group**: see
  [Terms](../crates/denon-marantz/README.md#terms) in the README.
- **State**: the values of one receiver that are known now. The type is
  `State` in `crates/denon-marantz-proto/src/state.rs`. A value of `None`
  means that the receiver has not reported it yet, or does not have the
  setting. HEOS has its own state: `PlayerState` in
  `crates/denon-marantz-heos/src/state.rs`, one for each player.
- **Change**: a message that a value of the state changed. `Change` in
  `crates/denon-marantz-proto/src/state.rs` names the setting and the zone,
  not the new value. `denon-marantz-heos` has its own `Change` in its
  `state.rs`. An OpenSpec change is something else: the plan for one piece
  of work under `openspec/changes/`
  ([docs/workflow.md](workflow.md#what-is-a-change)).
- **`Info`**: what is known about a receiver after the connect, for example
  its type, its model and what it offers
  (`crates/denon-marantz/src/avr.rs`). A program can store it.
- **`Channels`**: the place in `denon-marantz` that keeps the `State` and
  sends each `Change` (`channels.rs`). In the parts about the signal, "the
  channels" are the audio channels of the signal.
- **Control**: a type with the typed setters of one area, for example
  `ZoneControl` from `avr.zone(..)`.
- **Command** and **query**: a command changes a setting. A query asks for
  a value. A telnet query is a line that ends with `?`. `Query` in
  `crates/denon-marantz-proto/src/telnet/query.rs` names each value that a
  receiver can be asked for on telnet. An `AppCommand` query is one item of
  an `AppCommand` request.
- **Probe**: this word has four uses.
  - The telnet probe (`Avr::telnet_probe`, `avr/probe.rs`) asks each value on
    telnet to find the values that a receiver does not have.
  - The tuner probe (`probe_tuner`, `tuner_probe.rs`) asks on its own telnet
    connection if a receiver has a tuner.
  - The port probe of the web interface (`avr/web_interface.rs`) finds the
    port of the web interface.
  - A keepalive probe is a TCP packet that tests if the other side is still
    there, see [TCP](#tcp).
- **Hint**: a telnet line that can mean that the signal changed, see
  [Signal hints and checks](#signal-hints-and-checks).
- **Check**: this word has three uses.
  - The signal check: the telnet connection of `denon-marantz` asks for the
    signal again every `TelnetConfig::signal_check`.
  - `check()` of a config, for example `TelnetConfig::check`, tells if the
    values of the config are valid.
  - A CI check is a command that CI runs for each pull request
    ([CONTRIBUTING.md](../CONTRIBUTING.md#checks-before-a-pull-request)).
- **Absent**: a value that a receiver does not have, so it never answers
  the query for it. `Info::absent` holds the set of these queries.
- **Missing**: a page or a file that a receiver does not have over HTTP
  (`MissingSources`). "Absent" is for telnet values.
- **Follow-up read**: a read over HTTP of the values that a command over
  HTTP changed (`avr/follow_up.rs`, config `FollowUpRead`).
- **Pacing**: the time that `denon-marantz` keeps between two things that
  it sends to a receiver. Telnet: `TelnetConfig::command_interval`,
  `query_interval` and `query_quiet`. HTTP: `Pacing` and `Pacer` in
  `pacer.rs`.
- **Fake receiver**: test code that answers like a receiver: an HTTP
  server, a telnet port and an SSDP port
  (`crates/denon-marantz/tests/common`). The fake HEOS device is in
  `crates/denon-marantz-heos/tests/common`.
- **Spec**: this word has two uses.
  - A protocol spec is a protocol specification for the Denon or Marantz
    receivers of some years, or the HEOS CLI protocol specification.
  - An OpenSpec spec is a file under `openspec/specs/` that says what the
    crates do.
- **Spec generation**: the protocol specs that a receiver follows, from
  `CommApiVers` and the brand. The type is `SpecGeneration` in
  `crates/denon-marantz-proto/src/spec.rs`.
- **HEOS player**: an entry in the list of players that a HEOS device
  gives, with a name and a player id. `denon-marantz-heos` keeps a
  `PlayerState` for each player. `HeosPlayer` in
  `crates/denon-marantz/src/heos_link.rs` is the player of the receiver of
  an `Avr`.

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

## Tasks

- Telnet has one background task (`telnet.rs`). It owns the socket and
  connects again after a loss
  ([ADR 0017](adr/0017-connections-come-back-by-themselves.md)).
- `Avr::start` starts one task that does the background reads of the start
  (`avr/start.rs`). `Started` holds its handle. Dropping `Started` does not
  stop the task; `Started::stop` does
  ([ADR 0006](adr/0006-start-returns-after-one-http-read.md)).
- One task reads the values that a command over HTTP changed
  (`avr/follow_up.rs`).
- A `Heos` client has one background task (`client.rs` and `worker.rs` of
  `denon-marantz-heos`). It owns the command connection and the event
  connection.
- `HeosLink` starts one task that watches the player of an open `Heos`
  client. For the start it opens HEOS in one more task, which also does the
  tries after a failed connect (`heos_link.rs`,
  [ADR 0018](adr/0018-heos-is-an-optional-part-opened-in-the-background.md)).
- A receiver search runs its SSDP searches and its description reads as
  tasks of a `JoinSet`. They end with the call. A search with mDNS
  (`discover_mdns`, `discover_all`) also starts the browsing thread of
  `mdns-sd`, which stops when the call ends.

## TCP

Every TCP connect and write of telnet and HEOS, and every close of a stop,
goes through three functions in
`crates/denon-marantz-shared/src/tcp.rs`. `clippy.toml` blocks the direct
calls. HTTP keeps the connector of hyper. See
[ADR 0016](adr/0016-all-tcp-goes-through-one-timed-helper.md).

| Function | What it does |
|---|---|
| `tcp::connect` | Connects with a time limit, turns off Nagle's algorithm and turns on keepalive. |
| `tcp::write_all` | Writes and flushes with a time limit. |
| `tcp::close` | Shuts down the write side, then reads until the receiver closes its side, for at most `CLOSE_LIMIT` (1 s). |

Keepalive finds a receiver that is gone without closing the connection, for
example after a power loss.

| Setting | Value | Where |
|---|---|---|
| Idle time before the first keepalive probe (`KEEPALIVE_TIME`) | 10 s | All systems |
| Time between probes | 5 s | The systems that `with_probes` lists. Other systems keep their own values. |
| Probes without an answer before the connection fails | 3 | The same systems |
| Time that sent data can wait for an acknowledgement (`USER_TIMEOUT`) | 25 s | Linux and Android only |

Options that the system refuses are skipped.

## Limits

This table has the sizes and counts of the connections and the searches. The
parsers bound their lists in their own files. The time limits are in the
configs (`TelnetConfig`, `HttpConfig`, `HeosConfig`) and in [TCP](#tcp).

| Limit | Constant | Value | File |
|---|---|---|---|
| One telnet line from the receiver | `MAX_LINE` | 8192 bytes | `crates/denon-marantz-proto/src/telnet/decoder.rs` |
| One telnet command | `MAX_LINE_LEN` | 135 bytes | `crates/denon-marantz-proto/src/telnet/command.rs` |
| Telnet lines from callers that wait to be sent | `MAX_QUEUED` | 256 | `crates/denon-marantz/src/telnet.rs` |
| Requests that wait for the telnet task | `REQUEST_CAPACITY` | 64 | `crates/denon-marantz/src/telnet.rs` |
| Telnet events for a slow subscriber | `EVENT_CAPACITY` | 256 | `crates/denon-marantz/src/telnet.rs` |
| Changes for a slow subscriber | `CHANGE_CAPACITY` | 256 | `crates/denon-marantz/src/channels.rs` |
| HEOS changes of an `Avr` for a slow subscriber | `CHANGE_CAPACITY` | 256 | `crates/denon-marantz/src/heos_link.rs` |
| Kinds of values that wait for a read after HTTP commands | none | one merged value | `crates/denon-marantz/src/avr/follow_up.rs` |
| One HTTP answer | `HttpConfig::max_response_bytes` | 4 MiB by default, 256 KiB for the web interface and the device description | `crates/denon-marantz/src/http.rs` |
| One SSDP datagram | `DATAGRAM_BYTES` | 4096 bytes | `crates/denon-marantz/src/discovery.rs` |
| SSDP answers that wait to be read | `ANSWER_QUEUE` | 32 | `crates/denon-marantz/src/discovery.rs` |
| Locations of one search whose description is read | `MAX_LOCATIONS` | 64 | `crates/denon-marantz/src/discovery.rs` |
| Services and addresses of one mDNS search that are used | `MAX_SERVICES` | 64 | `crates/denon-marantz/src/discovery/mdns.rs` |
| One HEOS line | `MAX_LINE` | 256 KiB | `crates/denon-marantz-heos-proto/src/decoder.rs` |
| HEOS jobs that wait to be sent | `MAX_QUEUED` | 256 | `crates/denon-marantz-heos/src/worker.rs` |
| Requests that wait for the HEOS task | `REQUEST_CAPACITY` | 64 | `crates/denon-marantz-heos/src/client.rs` |
| HEOS changes and events for a slow subscriber | `CHANGE_CAPACITY`, `EVENT_CAPACITY` | 256 each | `crates/denon-marantz-heos/src/state.rs` |

- A telnet or HEOS line above its limit is dropped.
- A telnet command above `MAX_LINE_LEN` gets `Error::InvalidCommandText` of
  `denon-marantz-proto`. Nothing is sent.
- A telnet line or a HEOS command beyond `MAX_QUEUED` gets `Error::QueueFull`.
- A request beyond `REQUEST_CAPACITY` makes the caller wait.
- A location or a service beyond its limit is skipped.
- A larger SSDP datagram is not read whole.
- While `ANSWER_QUEUE` answers wait, the search reads no more datagrams
  until one is taken.
- HTTP commands that come before a read are merged: the read has the values
  of all of them.
- A larger HTTP answer gives `Error::ResponseTooLarge`.
- A slow subscriber loses the oldest changes or events.

## Tests and tools

- The integration tests are in the `tests` folder of the crates that have
  one. The fake receivers are in `crates/denon-marantz/tests/common`, the
  fake HEOS device in `crates/denon-marantz-heos/tests/common`. The HEOS
  folder also has the helpers that both IO crates use (`wait.rs`, `local.rs`,
  `tasks.rs`, `closes.rs`, `logs.rs`).
- The allocation tests are `tests/allocations.rs` of the two `*-proto`
  crates.
- The fuzz targets are in `fuzz/fuzz_targets`
  ([ADR 0026](adr/0026-fuzz-targets-run-a-second-time-with-seed-inputs.md)).
- The benchmarks are in `benches` of the two `*-proto` crates.
- The examples are in `examples` of `denon-marantz` and `denon-marantz-heos`.
  They are test tools, not production code.
- [CONTRIBUTING.md](../CONTRIBUTING.md) has the rules and the commands.

## Internals

The user docs give a short form of these parts:
[Telnet queries](usage-details.md#telnet-queries),
[Signal changes](usage-details.md#signal-changes) and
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

The exact rules, also for a hint while a read is already due, are in the spec
[signal-tracking](../openspec/specs/signal-tracking/spec.md).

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
