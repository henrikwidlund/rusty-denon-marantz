# Proposal

## Why

Some requirements of the living specs are true but say less than the code does. A reader who
relies on them can misread what the code does:

- signal-tracking: a line `SSINFSIGRES I` with an empty value counts as an unknown resolution, as
  `---` does. The specs name only `---`. A reader could think that an empty value cancels the video
  part of a hint.
- signal-tracking: a hint that comes while the second video read, or the read after a changed
  check answer, is due joins that read and does not move its time. No requirement says this, so a
  reader could expect a new random wait, or a third video read after the second one. When a read
  is already due and an answer without a resolution comes, no 1 s read is set: the due read asks
  the video signal.
- signal-tracking: a known resolution leaves the video queries out of any signal read that is due,
  also the read after a changed check answer. The specs name only the read of a hint, so the
  requirement "A changed resolution or HDR in a check reads the whole video signal" reads as if
  that read always asks the video signal.
- signal-tracking: when a known resolution from another client drops a second video read that has
  no channel queries, a later read after a changed check answer gets no once-more read for an
  answer without values. The requirement "A video read without values is asked once more" says it
  does. This is a fault in the code.
- zone-and-sound-controls: `press_marantz_code` refuses a key code that makes the line too long
  with `Error::InvalidCommand`. The requirement "Remote keys by brand" names only an empty text and
  a text that is not only digits.
- commands-over-http: the requirement "The tuner page is read only while the tuner plays" names
  only the band and frequency commands, but the preset commands read the tuner page too. The rule
  "only while the main zone plays the tuner" is also in the requirement "Analog tuner tuning
  commands read the tuner page", so two requirements own one rule.

## What Changes

- signal-tracking: the requirement "A signal hint makes the connection read the signal" says that
  its random wait starts only when no signal read is due. The two requirements on a known
  resolution and on a read without values say that an empty value counts like `---`, and the
  second requirement says that a read that is already due asks the video signal. A new requirement
  says that a hint joins a read that is due for another reason. A known resolution leaves the video
  queries out of any due read; "A changed resolution or HDR in a check reads the whole video
  signal" names this exception.
- commands-over-http: "The tuner page is read only while the tuner plays" is removed. Its scenario
  moves to "Analog tuner tuning commands read the tuner page", which owns the rule.
- zone-and-sound-controls: "Remote keys by brand" names a Marantz key code that is too long for one
  line, with a scenario.
- telnet: a known resolution that drops a second video read also clears its mark, so that a later
  first read after a changed check answer is asked once more when its answer has no values.

One line of library code changes; the rest is specs and tests. Not a breaking change. No
`CHANGELOG.md` entry: the first release is not out, and its entries do not describe the signal
reads.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `signal-tracking`: an empty input resolution counts as unknown; the random wait of a hint starts
  only when no signal read is due; a hint joins a read that is already due; a known resolution
  leaves the video queries out of any due read.
- `commands-over-http`: one requirement for the tuner page read.
- `zone-and-sound-controls`: a Marantz key code that is too long is refused.

## Impact

- Code: one line in `SignalHint::line` in `crates/denon-marantz/src/telnet.rs`. The other specs
  follow the code at `a473531`. Six unit tests in the telnet module cover the empty resolution, a
  hint during a read that is due for another reason, an answer without values while a read is due, a
  known resolution during the read of a changed check answer, and a once-more read after a dropped
  second read. A unit test in the telnet command module of the proto crate covers a Marantz key code
  that is too long.
- Protocols: no new line or request.
- Receivers: all with telnet. Only the once-more read after a dropped second read changes.
- Dependencies: none.
