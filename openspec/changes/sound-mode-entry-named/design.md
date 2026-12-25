# Design

## Context

Current State Analysis at `faf3a5b`:

- `SoundModeList::entry_for` (`crates/denon-marantz-proto/src/sound_mode_list.rs:142`) first
  looks for an entry with the same words as the raw text, then for the first entry of the
  `SoundModeGroup` of the raw text. So `MCH STEREO` gives `Multi Ch Stereo`.
- The word compare `words_eq_ignore_case` (`crates/denon-marantz-proto/src/sound_mode.rs:450`)
  is `pub(crate)`. A program outside the crate has no way to ask only for the first step.

## Goals / Non-Goals

**Goals:**

- A lookup that never gives an entry of another mode than the raw text names.

**Non-Goals:**

- A change to `entry_for`.
- A public word compare: the method is the use that a program needs.

## Decisions

- A method of `SoundModeList`, next to `entry_for`, so that a program finds both.
  Alternative: make `words_eq_ignore_case` public. Rejected: a program would write the loop
  over the list itself.
- `entry_for` calls `entry_named`, so that the two cannot give different entries for the same
  words.
- With the same name in more than one category, the first entry in the list comes back, as in
  `entry_for`. The `MS` text does not say the category.

## Risks / Trade-offs

- None known. The method does not allocate; the allocation test checks it.

## Open Questions

None.
