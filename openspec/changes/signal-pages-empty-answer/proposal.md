# Proposal

## Why

`Avr::refresh_signal_pages` can return `Ok` when it read nothing. It counts an answer of
`AppCommand0300.xml` as read when the answer parses, also when it has no values: only error items,
or no items. When the video and channels pages also give nothing, the caller gets `Ok` and does not
try again, and the signal values stay old. The rustdoc of the method says that it returns
`Error::NothingRead` in this case, but the signal-tracking capability says the answer counts as
read. The two do not agree. An answer without values was not seen on a real receiver yet. One
receiver was seen to put an item of another request in the place of one asked item, which the
library leaves out. The change does not work around a fault; it makes the result say what was read.

## What Changes

- `refresh_signal_pages` counts the `AppCommand0300.xml` answer as read only when it has an item
  that is not an error item. A channels page that is skipped because of the answer counts only
  through that answer.
- When nothing else was read either, it fails as for other pages: with the error of a request that
  did not reach the receiver, or with `Error::NothingRead`.
- The rule for when the channels page is read does not change: an answer without the channels still
  keeps the channels of the start, so that the page cannot clear them.

Not a breaking change in the API. A caller can get `Err(Error::NothingRead)` where it got `Ok`.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `signal-tracking`: the requirement "refresh_signal_pages fails only when nothing was read" no
  longer counts an `AppCommand0300.xml` answer without values as read.

## Impact

- Code: `refresh_signal_pages_in` in `crates/denon-marantz/src/avr/start.rs`, and the helper in
  `crates/denon-marantz/src/avr.rs` that gives the answered commands. Rustdoc of
  `Avr::refresh_signal_pages`.
- Protocols: no new request. `AppCommand0300.xml` and the two web interface pages exist already
  (the http-access change names their proof).
- Receivers: `AppCommand` receivers with `AppCommand0300.xml`. A receiver without it reads only the
  pages, as today.
- Dependencies: none.
