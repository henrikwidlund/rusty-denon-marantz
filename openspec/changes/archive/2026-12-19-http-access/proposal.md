# Proposal

## Why

Telnet gives most values of a receiver, and it sends changes at once. But some values come only over
HTTP: the zone names, the speaker distances and crossovers, and the default names and inputs of the
sources (README "What it does", doc of `Avr::refresh`). Some receivers also do not send all signal
changes on telnet (docs/ARCHITECTURE.md "Signal hints and checks"). Some programs also do not want
telnet at all (README "Without telnet"). The library reads these values over HTTP, sends commands
over HTTP (`Avr::http_send`, and `Avr::send` while telnet is not connected), and keeps the receiver
and other clients safe from too many requests. This change records how it does this today, so that
later changes have a base.

## What Changes

Backfill of existing behavior, measured at `aad53f3`. No code changes.

- The HTTP client: time and size limits, typed errors, `Error::is_not_sent`, the new connect tries,
  fixed and adaptive pacing, commands before reads, and HTTPS for the web interface.
- The reads over `AppCommand.xml` and `AppCommand0300.xml`, and over the status pages of receivers
  without `AppCommand`: what is asked, how answers are matched, and which sources are marked missing
  (`MissingSources`).
- The reads of the web interface: the pages, the port search, the missing web interface and pages,
  the retry, and the result of each page (`PageStatus`).
- Commands over HTTP (`Avr::send`, `Avr::http_send`) and the reads that follow them
  (`FollowUpRead`).

## Capabilities

### New Capabilities

- `http-client-and-pacing`: the HTTP client, its limits, errors and pacing.
- `appcommand-and-status-pages`: the reads over `AppCommand`, `AppCommand0300` and the status pages,
  and the missing HTTP sources.
- `web-interface`: the reads of the web interface pages.
- `commands-over-http`: commands over HTTP and the reads after them.

### Modified Capabilities

None.

## Impact

- Protocols: `POST /goform/AppCommand.xml` and `/goform/AppCommand0300.xml`, `GET` of the status
  pages (`/goform/form*Xml*.xml`), `GET /goform/formiPhoneAppDirect.xml?<line>` for commands, and
  `GET /ajax/<menu>/get_config?type=N` on the web interface port (11080, or 10443 with HTTPS).
  Proof: captures of tested receivers and the tests with captured pages. The library only reads the
  web interface.
- Receivers: all Denon and Marantz receivers with a network port. The `AppCommand` reads need the
  update method `AppCommand`; the settings over `AppCommand0300.xml` need version 2 of
  `GetSurroundParameter` in `Deviceinfo.xml`. Older receivers are read over the status pages.
- Features: `http` (all of it), `https` (the web interface over HTTPS), `serde` (stored
  `MissingSources`), `telnet` (the rules that skip HTTP reads while telnet is open).
- Dependencies, all already in use: `hyper` and `hyper-util` for HTTP, `hyper-rustls` and `rustls`
  with the `ring` provider for HTTPS, `quick-xml` for the XML pages. Their licenses pass
  `deny.toml`.
