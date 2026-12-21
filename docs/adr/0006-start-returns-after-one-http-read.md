# ADR 0006 — The start returns after one HTTP read and fills the rest in the background in a fixed order

|                |                                                                  |
| -------------- | ---------------------------------------------------------------- |
| **Status**     | Accepted                                                         |
| **Supersedes** | — (none)                                                         |
| **Date**       | 2026-12-19                                                       |
| **Deciders**   | rusty-denon maintainers                                          |
| **Related**    | change `start-and-sync`; commits `a335e1f`, `1c3ee2d`, `9aa1a60`, `61eda5f`, `9869d8e`, `91013ed`, `465206a`, `8eaea39`; file `README.md` ("Start") |

## Context

A program that controls a receiver, for example the driver of a remote, needs the state before it
can show anything or send a command (doc of `Avr::start_with`: it returns "so the state is usable
then"). What is known about the receivers:

- One HTTP read (`AppCommand.xml`) gives the zones: power, volume, mute, source and sound mode
  (`a335e1f`).
- A full read over telnet takes many seconds, and longer while other clients use the receiver
  (`8eaea39`: answers to another client held each query up to 1 s).
- Some values come only from telnet (quick select, toggles, the sound mode list, the Dirac Live
  slots; README "Start"), and some come sooner over HTTP (the video signal page,
  `AppCommand0300.xml`; docs of `StartOptions::signal_pages` and
  `Avr::update_signal_and_settings`).
- Measured on a real receiver (stated by the maintainers at the time; not in a commit message):
  the receiver serves the pages of its web interface one at a time, so parallel HTTP reads are not
  faster. While telnet queries run, the pages are slower too. The same measurements compared the
  orders under "Alternatives considered".

The callers named their priorities (stated by the maintainers at the time; not in a commit message):
first the toggles, then the HDR format, the color space and the pixel depth, then the audio signal.
The HDMI output and the availability pages matter less.

## Decision

**`Avr::start` returns after the zones are read over HTTP and the telnet step has ended: this start
opened telnet, telnet was already open or being opened, or the connect failed and is in the
report.** With `StartOptions::telnet(false)` it opens no telnet. Everything else is read in the
background, and comes as changes.

**The background order is fixed.** On a receiver read with `AppCommand`:

1. When this start opened telnet, telnet starts at once with what HTTP does not give: quick
   select, toggles, sound mode list, Dirac Live slots and filter, and the telnet-only signal
   values. The telnet queries run beside the HTTP reads.
2. Over HTTP, one after the other: the video signal page, `AppCommand0300.xml` in up to two requests
   (first the audio signal, the input signal and the active speakers, then the rest), the
   availability pages, and the channels page only when `AppCommand0300.xml` gave no channels.
3. When this start opened telnet, telnet then asks only the signal values that HTTP did not
   give, and the extended colorimetry last.

A receiver read with the status pages gets the power query and the query groups on telnet, and
no `AppCommand0300.xml` reads.

HTTP reads stay at the start also with telnet open, because telnet gives these values slower (doc
of `StartOptions::signal_pages`).

**Only a refused connection skips the other pages at once.** After another error of the video
page, the first page after it decides whether the web interface is there. The network of a caller
can be down for a moment after a wake-up, so a video page that could not be sent is read again
after the other pages (`61eda5f`; doc of `VideoPage::NotSent` in `avr/start.rs`).

**The order changes only with new measurements on a real receiver.**

**The start is stopped on purpose.** Dropping `Started` does not stop it, so a caller that does not
wait can drop it (`465206a`); `Started::stop` and `StartStopper` end it (`91013ed`), also while a
page hangs.

Alternatives considered:

- **Read everything before the start returns.** Rejected: the caller waits many seconds for values
  it does not need yet (`a335e1f`; doc of `Avr::start_with`).
- **Other orders** (the video page after `AppCommand0300.xml`, the video page first with one
  `AppCommand0300.xml` request, the audio request first, telnet held back until after
  `AppCommand0300.xml`, the telnet audio queries right after the quick select, `GetOutputSettings`
  moved or dropped). Rejected: in the measurements (see Context), each made a value of a higher
  priority come later, or gave no gain. The maintainer on one of them (2026-11-21): "no, i do not
  think it's worth it to have hdr info come seconds later to have 3-4 toggles early."
- **Parallel HTTP reads.** Rejected: the receiver serves them one at a time (see Context).

## Consequences

**Positive**

- A caller can show the zones and send commands right after the start returns.
- The values that callers show first come first.
- `basic_synced` and `all_synced` are optional; values that come later arrive as changes
  (`465206a`; doc of `Avr::start_with`).

**Negative / costs**

- Values come in steps, so a caller sees the state fill over a few seconds.
- The order is tuned on the receivers that were measured; another receiver can be faster with
  another order (reconstructed; not written down at the time).
- A start that a caller does not stop runs to its end and holds the `Avr` until then.
