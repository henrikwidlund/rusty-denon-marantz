# Tasks

## 1. Spec deltas

- [x] 1.1 signal-tracking: an empty input resolution counts like `---` in "A known resolution
  cancels the video part of a hint" and "A video read without values is asked once more"
- [x] 1.2 signal-tracking: ADDED "A hint joins a signal read that is already due"; MODIFIED "A
  signal hint makes the connection read the signal": its random wait starts only when no signal
  read is due; "A video read without values is asked once more": a read that is already due asks
  the video signal
- [x] 1.3 signal-tracking: MODIFIED "A known resolution cancels the video part of a hint" covers any
  due signal read; MODIFIED "A changed resolution or HDR in a check reads the whole video signal"
  names that exception
- [x] 1.4 commands-over-http: REMOVED "The tuner page is read only while the tuner plays"; its
  scenario moves to "Analog tuner tuning commands read the tuner page"
- [x] 1.5 zone-and-sound-controls: MODIFIED "Remote keys by brand": a Marantz key code that makes
  the line too long gives `Error::InvalidCommand`

## 2. Code fix

- [x] 2.1 `SignalHint::line` in `crates/denon-marantz/src/telnet.rs`: the `Some(false)` arm clears
  `again_due` where it clears `due`

## 3. Tests

- [x] 3.1 Unit tests in `crates/denon-marantz/src/telnet.rs`:
  `an_empty_resolution_asks_once_more`, `a_hint_during_the_second_read_wait_joins_it`,
  `a_hint_during_the_read_of_a_changed_check_joins_it`,
  `an_answer_without_values_while_a_read_is_due_sets_no_second_read`,
  `a_known_resolution_cancels_the_video_of_a_changed_check_read` and
  `a_dropped_second_read_does_not_block_a_later_one` (fails without 2.1)
- [x] 3.2 Unit test in `crates/denon-marantz-proto/src/telnet/command.rs`
  (`remote_keys_depend_on_the_brand_and_the_zone`): the longest Marantz key code fills the line,
  one more digit gives `Error::InvalidCommandText`

## 4. Checks

- [x] 4.1 `openspec validate --changes --strict` and `openspec validate --specs --strict` pass
- [x] 4.2 No library code beyond 2.1, no doc edits of its own; no fuzz target changes
- [x] 4.3 No `CHANGELOG.md` entry: the first release is not out, and its entries do not describe
  the signal reads
- [x] 4.4 Touched tests and clippy for `denon-marantz`

## Workflow follow-up

- No pull request: the change is in commit `599be37` on `main`; archived after it was pushed.
