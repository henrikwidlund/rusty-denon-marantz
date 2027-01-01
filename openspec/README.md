# OpenSpec

New here? Start with [docs/workflow.md](../docs/workflow.md).

This project plans non-trivial work with [OpenSpec](https://openspec.dev), a small
spec-driven-development workflow for AI-assisted coding: _what_ and _why_ are agreed on before
code is written. Project & docs: <https://openspec.dev> · <https://github.com/Fission-AI/OpenSpec>.

## What is in this folder

- **`changes/`** — open change proposals, each a folder of artifacts
  (`proposal → specs → design → adr → tasks`). A completed change is archived into
  `changes/archive/`.
- **`specs/`** — the living capability specs: the main record of what the library does.
  Archiving a change merges its spec deltas in. [The specs](#the-specs) lists them.
- **`schemas/spec-driven-with-adr/`** — the project's own copy of the workflow schema (from
  [intent-driven-dev/openspec-schemas](https://github.com/intent-driven-dev/openspec-schemas)).
  Its [README.md](schemas/spec-driven-with-adr/README.md) is the README of the upstream schema.
- **`config.yaml`** — project context and per-artifact rules (public API, bounds, failure modes,
  fuzz targets, tests with a real receiver, verification), injected into every artifact so
  authors (human or agent) share the same conventions.

Outside this folder:

- **[`docs/adr/`](../docs/adr/README.md)** — the durable Architecture Decision Records (ADRs).
  An ADR is immutable: supersede it, never edit it.

## The specs

`specs/` has one folder per capability, 23 in all. Each `spec.md` starts with a `## Purpose` and
then lists the requirements with their scenarios. The terms that the specs use are explained in
[docs/ARCHITECTURE.md](../docs/ARCHITECTURE.md#terms). When a change that adds a capability is
archived, add its row to the tables here and update the count.

### Receiver

| Spec | What it covers |
| --- | --- |
| [receiver-identification](specs/receiver-identification/spec.md) | Finds out which kind of receiver answers at a host and what it tells about itself, and gives the ids that a program stores to find the receiver again |
| [receiver-capabilities](specs/receiver-capabilities/spec.md) | Tells a program what a receiver has, from its device information, its protocol spec generation and stored probe results, and whether a setting can change now |
| [receiver-state](specs/receiver-state/spec.md) | Gives a program one typed state of a receiver that telnet events and HTTP reads keep up to date, and tells it each change |

### Telnet

| Spec | What it covers |
| --- | --- |
| [telnet-protocol](specs/telnet-protocol/spec.md) | Defines the telnet lines of the receivers as the library reads and writes them: lines and events, commands and queries, the query groups and the form of each answer; no IO |
| [telnet-connection](specs/telnet-connection/spec.md) | Keeps the telnet connection of an `Avr`: how it is opened, kept alive, opened again after a loss and closed, and how the lines of the receiver reach the state and the caller |
| [telnet-queries-and-pacing](specs/telnet-queries-and-pacing/spec.md) | Orders and paces what the telnet connection writes: commands before queries, which queries are sent, how the answer to each written query is found, and what the calls that wait for answers give |
| [telnet-probe](specs/telnet-probe/spec.md) | Lets a program find out on telnet which values a receiver does not have, with read-only queries and only from proven silence, and store the result for later connects |
| [signal-tracking](specs/signal-tracking/spec.md) | Keeps the audio and video signal in the state current: hints and checks on telnet, the signal values that a receiver does not have, BT.2020 after a change, and the calls that read the signal again |

### HTTP

| Spec | What it covers |
| --- | --- |
| [http-client-and-pacing](specs/http-client-and-pacing/spec.md) | Sends HTTP requests to a receiver with time and size limits, spaces them, lets commands go before reads, and tells a caller whether a failed request may have reached the receiver |
| [appcommand-and-status-pages](specs/appcommand-and-status-pages/spec.md) | Reads the zones and the settings that a receiver gives over its `AppCommand` XML files or its status pages, and tells a program which HTTP sources a receiver does not have |
| [commands-over-http](specs/commands-over-http/spec.md) | Sends commands to a receiver over HTTP, and after them reads the changed values that HTTP has |
| [web-interface](specs/web-interface/spec.md) | Reads the pages of the receiver's web interface, finds the port of the web interface, remembers the pages that a receiver does not have, and reports for each page what happened |

### Controls

| Spec | What it covers |
| --- | --- |
| [zone-and-sound-controls](specs/zone-and-sound-controls/spec.md) | Typed setters for each zone, the sound settings, tone control, Audyssey and Dirac Live, which check the value before it is sent and refuse what the receiver would ignore |
| [device-video-tuner-controls](specs/device-video-tuner-controls/spec.md) | Typed setters for the settings of the whole receiver, the video settings and the tuner, a guarded factory reset, and a way to find out if a receiver has a tuner |

### Start and discovery

| Spec | What it covers |
| --- | --- |
| [start](specs/start/spec.md) | `Avr::start` returns after the zones are read over HTTP and the telnet connect has ended; the rest is filled in the background in a fixed order; the waits, the report and the stop |
| [discovery](specs/discovery/spec.md) | Finds Denon and Marantz AV receivers on the local network with SSDP and, with the `mdns` feature, with mDNS, and gives the values to connect to each one and to find it again |

### HEOS

| Spec | What it covers |
| --- | --- |
| [heos-protocol](specs/heos-protocol/spec.md) | Builds the command lines of the HEOS CLI and reads the lines that a HEOS device sends, without IO |
| [heos-client](specs/heos-client/spec.md) | Keeps the state of the players of one HEOS device, reports each change, and sends playback commands, over connections that come back by themselves after a loss |
| [heos-in-avr](specs/heos-in-avr/spec.md) | Lets a program that uses an `Avr` play and watch what the HEOS player of the receiver plays, without a second connect step and without a wait at the start |

### Crates and shared parts

| Spec | What it covers |
| --- | --- |
| [crate-layout-and-features](specs/crate-layout-and-features/spec.md) | Which crates the library has, what each one does, which feature flags turn on which parts, and on which Rust versions and platforms it builds |
| [tcp-connections](specs/tcp-connections/spec.md) | One set of rules for the TCP connections of telnet, HEOS and the tuner probe: time limits, socket options that find a lost receiver, and a close that does not make the receiver lose the last command |
| [errors-and-config-checks](specs/errors-and-config-checks/spec.md) | Errors that a program can act on without matching each variant, and settings that are checked before anything is sent |
| [logging](specs/logging/spec.md) | Logs that show what the library does for each receiver, without personal data unless the developer turns it on |

### Where is ...?

Some topics are spread over several specs:

- **The signal:** the hints, the checks and the calls that read the signal again in
  [signal-tracking](specs/signal-tracking/spec.md), the one `AppCommand0300.xml` request for the
  signal in [appcommand-and-status-pages](specs/appcommand-and-status-pages/spec.md), the signal
  pages in [web-interface](specs/web-interface/spec.md), the signal queries and their parts in
  [telnet-protocol](specs/telnet-protocol/spec.md), what the start reads of the signal in
  [start](specs/start/spec.md).
- **What a receiver offers:** the `offers` calls, the features, the spec generation, the quick
  select slots and the absent values in
  [receiver-capabilities](specs/receiver-capabilities/spec.md), what `Info` has from
  `Deviceinfo.xml` and the device description in
  [receiver-identification](specs/receiver-identification/spec.md), the probe that finds the
  absent values in [telnet-probe](specs/telnet-probe/spec.md), the signal values that the telnet
  connection marks absent by itself in [signal-tracking](specs/signal-tracking/spec.md), the
  HTTP sources that a receiver does not have in
  [appcommand-and-status-pages](specs/appcommand-and-status-pages/spec.md) and
  [web-interface](specs/web-interface/spec.md).
- **Pacing:** the time between telnet lines in
  [telnet-queries-and-pacing](specs/telnet-queries-and-pacing/spec.md), the time between HTTP
  requests in [http-client-and-pacing](specs/http-client-and-pacing/spec.md).
- **Connect again and close:** the rules for the TCP connections of telnet, HEOS and the tuner
  probe in [tcp-connections](specs/tcp-connections/spec.md), telnet in
  [telnet-connection](specs/telnet-connection/spec.md), a HEOS client in
  [heos-client](specs/heos-client/spec.md), HEOS of an `Avr` in
  [heos-in-avr](specs/heos-in-avr/spec.md).

## Working on it

**Reading needs nothing** — it is all Markdown. **Authoring** needs Node 22.20+ and the CLI:

```shell
npx @fission-ai/openspec@2.4.1 new change <slug>      # start a change (or /openspec-propose)
npx @fission-ai/openspec@2.4.1 status --change <slug> # which artifacts are done
OPENSPEC_TELEMETRY=0 npx --yes --ignore-scripts @fission-ai/openspec@2.4.1 validate --changes --strict --no-interactive   # open changes, every check
OPENSPEC_TELEMETRY=0 npx --yes --ignore-scripts @fission-ai/openspec@2.4.1 validate --specs --strict --no-interactive     # living specs
OPENSPEC_TELEMETRY=0 npx --yes --ignore-scripts @fission-ai/openspec@2.4.1 schema validate spec-driven-with-adr           # workflow schema
npx @fission-ai/openspec@2.4.1 archive <change>       # on completion (or /openspec-archive-change)
npx @fission-ai/openspec@2.4.1 init --tools <tool> --scope project   # skills for your AI tool (untracked)
```

## Validation

`--strict` turns warnings into failures. Two of them matter when writing a requirement: its
description (the text between `### Requirement:` and its first scenario) is at most 500 characters,
and every scenario has a WHEN or GIVEN step and a THEN step. CI validates the open changes and the
living specs with `--strict`, and the workflow schema.

## Matching the workflow schema to OpenSpec

`schemas/spec-driven-with-adr/` is a copy. It comes from the community schema in
[intent-driven-dev/openspec-schemas](https://github.com/intent-driven-dev/openspec-schemas),
which is OpenSpec's built-in `spec-driven` schema plus an `adr` step. The CLI reads the copy, so
what OpenSpec changes in the instructions and templates of its built-in schema never reaches this
project by itself: updating the CLI or regenerating the skills does not change them, because the
skills fetch their instructions from the copy. Only the validation follows the CLI.

The CLI is pinned: every command in this repository names the same version, so a new OpenSpec
release changes nothing until it is adopted on purpose. CI checks on each pull request that every
command names a version, the same one (job `OpenSpec` of `ci.yml`). The "OpenSpec version" workflow
fails once a week while OpenSpec has a newer release, with these steps in its job summary
(`python3 tools/openspec-version.py --latest` runs the same check locally). To adopt a release, read
its release notes, compare the copy with its built-in `spec-driven` schema, and then change the
version:

1. `npx @fission-ai/openspec@<new version> schema which spec-driven` prints where the built-in
   schema of that release is. Compare its `schema.yaml` and `templates/` with the copy. The copy has
   an extra `adr` artifact; its other artifacts follow the built-in ones.
2. Port what this project needs into the matching artifact of the copy. A rule the project wants
   whatever the schema says goes into `config.yaml` (`rules`) instead, where a re-sync cannot
   overwrite it.
3. Check the community schema for changes to the `adr` step as well.
4. Keep the local edit: ADRs live in `docs/adr/`, where the community schema writes `<repo>/adr/`.
   Keep the note at the top of the `README.md` of the copy, which points to this file. Keep the
   `LICENSE` file of the copy as well: it holds the license notices of both sources.
5. Change the version in every command: `python3 tools/openspec-version.py --set <new version>`.
   Regenerate your local skills with the new version as well.
6. Check the result with the new version: `schema validate spec-driven-with-adr` passes;
   `openspec instructions <artifact> --change <change>` shows the expected text and no "could not
   parse" warning for `config.yaml` (a `config.yaml` the CLI cannot parse is ignored with nothing
   but that warning); `validate --changes --strict` and `validate --specs --strict` pass.

The copy matches the built-in `spec-driven` schema of the pinned OpenSpec version, plus
the `adr` step and the ADR paragraphs of the proposal, design and tasks steps.
