# ADR 0019 — The public API is typed: no raw strings for receiver values, unknown names kept, configs start from `Default`

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-19                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | changes `discovery-and-identify`, `http-access`, `receiver-state`; commits `fa21b33`, `3dbec0f`, `89cf1c9`, `3d824cb`; file `README.md` ("Install", "Connection settings") |

## Context

The users of the library are programs that control a receiver. Early versions gave many receiver
values as text: the source of a zone, the names of settings on the web interface pages, the
`AppCommand` queries that `Deviceinfo.xml` lists, and the sampling rate. A program had to know the
exact text, and a receiver can also send names that no table knows, for example a source that the
user renamed (`fa21b33`, doc of `Source::Other`).

The configs (`TelnetConfig`, `HttpConfig`, `DiscoveryConfig` and others) and the output structs
`Info` and `DiscoveredReceiver` were plain structs, so code outside the crate built them with struct
literals, and every new field broke that code. The crates are not published yet (README "Install":
not on crates.io yet), so a breaking change was still possible.

The commits record what changed (`fa21b33`, `3dbec0f`, `89cf1c9`). The README ("Connection
settings") records the reason for non-exhaustive configs: they can get new fields in later versions.
For `Info` and `DiscoveredReceiver`, `89cf1c9` records only the change.

## Decision

**Receiver values in the public API are types, not raw strings.**

1. **Sources are a `Source` enum**, built from one table of telnet names, display names and XML
   names. A name that the table does not know, and a name that the user gave a source, is
   `Source::Other` with the text, and it can still be selected.
2. **Other names are typed too:** `SettingName` constants for each settings page, `ListedQuery` for
   the queries that `Deviceinfo.xml` lists, `SamplingRate` in Hz. Their `from_*` functions that read
   text give `Option`; they never panic on an unknown text.
3. **Errors are typed.** `Error::InvalidConfig` holds a `ConfigRule`. Most out-of-range numbers
   name an `Argument`. A volume in dB outside -80 to +18, a tone level, a containment amount and a
   Dirac slot have their own variant with the number and its range; a volume above the highest
   volume of the zone names an `Argument`.
4. **Configs are `#[non_exhaustive]`.** A program starts from `Default::default()` (or a named base
   such as `HttpConfig::web_interface()`) and sets fields. Each config has `check()`, and every
   entry point checks its config before it sends anything.
5. **`Info` and `DiscoveredReceiver` are `#[non_exhaustive]`**, with `Info::new` and
   `DiscoveredReceiver::new` for values made by hand. Doc tests check that a struct literal does not
   compile outside the crate.
6. **Raw text stays possible** for commands that have no type yet: `Command::Raw` and the raw key
   codes.

Reason for typed values: raw strings can drift from the protocol and make the API harder to use. The
maintainer (2026-11-29): "does this repo have any raw strings in its apis that could risk drifting
or makes the apis more difficult to use?" The same day the maintainer said, for the Apple TV library
ratv, that strings "probably should be avoided to prevent drift", and a type is "easier to reason
about". The analysis that the maintainer then asked to apply named typos that the compiler catches.

Reason (reconstructed), also: the compiler finds every place that must handle a new value, and a
program does not depend on the text forms of the protocol.

Reason for item 5: a choice of 2026-12-04: "New fields later = no breaking release."

Alternatives considered:

- **Text values with documented constants.** Rejected: a program can still pass any text
  (reconstructed; not written down at the time).
- **Plain config structs built with struct literals.** Rejected: each new field breaks code outside
  the crate, see the README ("Connection settings").
- **Clamp a config value that is out of range, with no error.** Rejected (a choice of 2026-12-02):
  it "hides a wrong value". Each entry point checks its config at the top (a choice of the same
  day).
- **Fail on an unknown source name.** Rejected: receivers send names that the table does not know,
  and the user can rename sources (`fa21b33`, doc of `Source::Other`).

## Consequences

**Positive**

- The compiler checks the names of known sources and settings. Text that no table knows goes in
  only on purpose, through `Source::Other` or `SettingName::new`.
- New config fields and new fields of `Info` and `DiscoveredReceiver` do not break callers.
- With the `serde` feature, `Source`, `ListedQuery` and `SamplingRate` are stored as text or Hz.

**Negative / costs**

- Each new value of the protocol needs a new variant or constant before a program can use it in a
  typed form.
- A program cannot build `Info` or `DiscoveredReceiver` in one expression; it calls `new` and sets
  fields.
- The tables that map types to protocol texts must be kept complete by hand.
