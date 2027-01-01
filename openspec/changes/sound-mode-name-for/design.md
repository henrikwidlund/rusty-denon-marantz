# Design

## Context

Current State Analysis at `808f467`:

- `SoundModeList::entry_named` (`crates/denon-marantz-proto/src/sound_mode_list.rs:158`) finds
  the first entry with the same words as a raw text. With an empty list it gives `None`.
- The list changes only at `OPSMLALL END` (`sound_mode_list.rs:174`). A finished list stays
  across the reconnects of one state: `State::connection_started`
  (`crates/denon-marantz-proto/src/state.rs:575`) forgets only the lines of a list that did not
  end. A new `Avr`, for example after a program restarts or builds a new client, starts with an
  empty list.
- `OPSMLALL ?` is in the `Names` group (`crates/denon-marantz-proto/src/telnet/query.rs:985`),
  the second group of `QueryGroup::START_ORDER`.
- `LIST_NAMES` (`sound_mode_list.rs:37`) maps 23 list names to a `SoundModeGroup`. It holds no
  `MS` texts.
- The word compare is `words_eq_ignore_case`
  (`crates/denon-marantz-proto/src/sound_mode.rs:450`).

## Goals / Non-Goals

**Goals:**

- A list name for the common sound modes from the first `MS` event after a connect.
- No name of another mode, and no table name when the list has the mode in other words.
- A name also while the list is still the one of another input: the list depends on the input,
  and after an input change the receiver can report the new mode before it sends the new list.

**Non-Goals:**

- State that survives a restart of the program, or a builder option to pass in a saved list.
  The owner decided against state that must survive restarts in the library.
- An earlier `OPSMLALL ?`: the receiver sends the list lines slowly, so the list still comes
  late.
- Names for modes without proof. The program maps those itself.
- A change to `entry_named`, `entry_for` or `LIST_NAMES`.

## Decisions

- A method of `SoundModeList`, next to `entry_named`:

  ```rust
  impl SoundModeList {
      /// The list name for a sound mode as the receiver reports it in
      /// `ZoneState::sound_mode`, for example `Stereo` for `STEREO`.
      #[must_use]
      pub fn name_for(&self, raw: &str) -> Option<&str>;
  }

  let name = list.name_for(raw).unwrap_or(raw);
  ```

  No feature flag. Not a breaking change. Alternative: a free function for the table only.
  Rejected: each program would then write the same rule for list and table.
- The order: the list entry with the same words; then the list entry with the words of the
  table name, so the list spelling comes back; then the table name, when no list entry has the
  `SoundModeGroup` of the table name (`SoundModeGroup::from_list_name`, and
  `SoundModeEntry::group` for each entry). An empty list has no such entry. So a receiver whose
  list writes `Multi Channel Stereo` gets `None` for `MCH STEREO`, and `entry_for` finds that
  entry. A list of another input without a `Multi Ch In` entry still gives `Multi Ch In` for
  `MULTI CH IN`.
  Alternatives: the table only while the list is empty, or with a list only when the list has
  the table name. Rejected: after an input change the old list is still there, and `MULTI CH
  IN` would show in capitals until the new list arrives.
- The group of the table name, not of the `MS` text (`SoundModeGroup::from_raw`). The group of
  the `MS` text can be wider: `DOLBY ATMOS` is in the Dolby Digital group, so an old list with
  `Dolby Surround` would block `Dolby Atmos`, which is another mode. `Dolby Atmos` is not in
  `LIST_NAMES`, so it has no group, and no entry blocks it. For the other 10 pairs both groups
  are the same; a unit test checks it.
- An entry whose name is not in `LIST_NAMES` has no group, so it does not block a table name.
- The table is a `const` array of 11 pairs `(MS text, list name)` in `sound_mode_list.rs`, next
  to `LIST_NAMES`. The comment of the table says the proof rule. A lookup goes through the
  11 pairs with the word compare. Alternative: a map. Rejected: 11 pairs need no map, and a
  `const` array does not allocate.
- The returned `&str` borrows from the list or is `'static`; the method does not allocate.

## Risks / Trade-offs

- [A receiver writes a table name in another way] → Only while its list has no entry of that
  group, for example until the list arrives. Then the list decides. The pairs are proven on an
  AVC-A10H only. For `Dolby Atmos`, which has no group, a list that writes it in other words
  does not stop the table name; there is no proof of such a list.
- [A list entry has a name that the library does not know, in the same group] → The entry has
  no group, so the table name comes back next to it. The table name is still the right mode.
- [The group check costs a scan] → At most 256 entries, each compared with the 23 names of
  `LIST_NAMES`; no allocation. It runs only for a table text that the list does not have.
- [A pair is wrong] → Each pair has proof from an `OPSMLALL` answer and an `MS` event or a
  spec; the proposal names it.
- No new bound: the table has a fixed size.
- No parser changes: the method reads the parsed list. The fuzz target `sound_mode_list` gets a
  check of the new method (tasks.md); no new target.

## Migration Plan

Verification target: unit tests and the allocation test of `denon-marantz-proto`, and the fuzz
target `sound_mode_list` (built with `cargo fuzz`). The verification lines of the project
context, over all feature sets. No manual test with a real receiver: nothing is sent.
