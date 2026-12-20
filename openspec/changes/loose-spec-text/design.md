# Design

## Context

Current State Analysis at `a473531`:

- `SignalHint::line` (`crates/denon-marantz/src/telnet.rs:1401`) treats the value of
  `input_resolution` (`telnet.rs:1568`) as unknown when it is empty or `---` after trim
  (`telnet.rs:1417`). A known value clears the video part of any due read, whatever started it, and
  drops a read that has no channels (`telnet.rs:1420-1428`); the own answer to a check that waits
  for its video answers does not (`telnet.rs:1419`). An unknown value in an answer to the first
  video read after a hint sets the second read after 1 s (`SIGNAL_AGAIN`, `telnet.rs:1430-1439`).
  When the known value drops a read with no channels, `again_due` stays set (`telnet.rs:1424-1426`).
  A later read after a changed check answer then counts as a second read in `take_due`
  (`telnet.rs:1506`), and an answer without values to it gets no once-more read. The unit test
  `only_a_known_input_resolution_cancels_the_hint` (`telnet.rs:2850`) has the case `("SSINFSIGRES
  I", false)`.
- A hint sets a new due time only when no read is due (`telnet.rs:1440-1450`); else it adds the
  video signal and the channels to the due read. A read after a changed check answer is due at once,
  unless a read is already due (`check_line`, `telnet.rs:1473`, `:1489`: `due.get_or_insert(now)`).
  After the second read, `take_due` (`telnet.rs:1506`) allows no further read for an answer without
  values (`again_due`).
- `Reads::after` (`crates/denon-marantz/src/command.rs:144-153`) gives the tuner read for the
  frequency, band and preset commands. `read_tuner_page`
  (`crates/denon-marantz/src/avr/follow_up.rs:612-624`) reads the page only while the main zone
  plays the tuner.
- `ZoneControl::press_marantz_code` (`crates/denon-marantz/src/zone_control.rs:323`) sends
  `Command::MarantzKeyCode`. `write_marantz_code`
  (`crates/denon-marantz-proto/src/remote_key.rs:202`) checks the brand, then refuses an empty or
  non-digit text. `Command::write_line` (`crates/denon-marantz-proto/src/telnet/command.rs:207`)
  refuses a line longer than `MAX_LINE_LEN` (135, `command.rs:29`, `:212`) with
  `InvalidCommandText`, which `Error::from_command` (`crates/denon-marantz/src/error.rs:656`,
  `:661`) turns into `Error::InvalidCommand`. No test has a Marantz key code that is too long.
- Living specs: signal-tracking `openspec/specs/signal-tracking/spec.md:26-54` and `:86-95`;
  commands-over-http `openspec/specs/commands-over-http/spec.md:193-200` and `:241-256`;
  zone-and-sound-controls `openspec/specs/zone-and-sound-controls/spec.md:128-137`.

## Goals / Non-Goals

**Goals:**

- The specs say what the code does for an empty resolution, a hint during a due read, a known
  resolution during any due read, the tuner page read and a Marantz key code that is too long, with
  one requirement for each rule.

**Non-Goals:**

- Library code changes beyond the fix of `again_due`.
- Loose texts in accepted ADRs and archived changes. These are known and left on purpose: ADRs are
  frozen, the archive is history, and no decision changes. The living specs are exact for each:
  - ADR 0006: the title "after one HTTP read", and line 38 does not name a build without the
    `telnet` feature. ADR 0004 lines 34 and 69: "one HTTP read" (an `AvrX` can send a second
    request; status-page receivers read two pages per zone).
  - ADR 0009 line 33: "A sound mode line" (every line that starts with `MS` is a hint, also a quick
    select line); line 22 names only `---`; line 41, "asked once more after 1 s", leaves out the
    empty value and a read that is already due.
  - ADR 0015 lines 38-40: the retries count from the read for the last command for a value.
  - Archived start-and-sync design: the heading "The start returns after one HTTP read", and the
    part "Telnet asks only what HTTP does not give" (lines 68-74).
  - Archived receiver-capabilities design line 111: "the quick selects that telnet reports" (the
    count is `Info::reported_quick_selects`).
  - Archived heos design line 160, the table row "Commands that wait to be written | 256", and
    line 185, "256 wait, the rest get `QueueFull`" (the queue also holds reads of the client and
    refreshes, which are never refused).

## Decisions

- An empty value goes into the two existing requirements, with a scenario, since it is the same
  rule as `---`.
- The hint during a read that is due for another reason (the second video read, or the read after
  a changed check answer) gets its own ADDED requirement. The requirement "A signal hint makes the
  connection read the signal" keeps the rules for a read that a hint started, and says that its
  random wait starts only when no signal read is due, so the two do not contradict.
- The rule that a known resolution leaves the video queries out has one owner, "A known resolution
  cancels the video part of a hint", which covers any due read. "A changed resolution or HDR in a
  check reads the whole video signal" names the exception and does not repeat it. The header of the
  first stays as it is, so that the delta modifies it in place.
- "Remote keys by brand" names the line that is too long and leaves the limit of 135 bytes to the
  telnet-protocol requirement "Each command is one line of at most 135 bytes".
- The `Some(false)` arm of `SignalHint::line` clears `again_due` where it clears `due`, so that a
  dropped second read leaves no mark. Alternative: clear it in `check_line`. Rejected: the mark
  belongs to the read that the arm drops, and other paths that set `due` would still see it.
- "Remote keys by brand" and "A changed resolution or HDR in a check reads the whole video signal"
  use short words to stay within 500 characters; the cross reference of the second names the
  telnet-connection capability, not its requirement.
- The tuner rule keeps the requirement that names all tuner commands. The other one is removed, and
  its scenario moves.
- Alternative: modify "The tuner page is read only while the tuner plays" to name all commands.
  Rejected: two requirements would still own one rule.

Public API: no changes. Bounds: none. Behavior: a first video read after a changed check answer
gets its once-more read also after a dropped second read.

## Risks / Trade-offs

- [A reader reads the old archived texts or ADRs] → The living specs say what the code does; this
  design names the loose texts.

No parser changes, so no fuzz target changes.

## Migration Plan

Verification target: `openspec validate --changes --strict` and `--specs --strict`, and the unit
tests `an_empty_resolution_asks_once_more`, `a_hint_during_the_second_read_wait_joins_it`,
`a_hint_during_the_read_of_a_changed_check_joins_it`,
`an_answer_without_values_while_a_read_is_due_sets_no_second_read` and
`a_known_resolution_cancels_the_video_of_a_changed_check_read`,
`a_dropped_second_read_does_not_block_a_later_one` (fails without the fix) in
`crates/denon-marantz/src/telnet.rs` with all features, and
`remote_keys_depend_on_the_brand_and_the_zone` in
`crates/denon-marantz-proto/src/telnet/command.rs`. No manual test with a real receiver.
