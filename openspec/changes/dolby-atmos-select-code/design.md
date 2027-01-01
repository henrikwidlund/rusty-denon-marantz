# Design

## Context

Current State Analysis at `d82ef26`:

- `LIST_NAMES` (`crates/denon-marantz-proto/src/sound_mode_list.rs:37`) maps 23 list names to a
  `SoundModeGroup`. `Dolby Atmos` is not in it.
- `SoundModeGroup::from_list_name` (`sound_mode_list.rs:92`) reads `LIST_NAMES`.
  `SoundModeEntry::group` (`sound_mode_list.rs:104`) calls it, and `SoundModeEntry::code`
  (`sound_mode_list.rs:118`) gives the `select_code` of that group.
- `ZoneControl::select_sound_mode_entry` (`crates/denon-marantz/src/zone_control.rs:259`) sends
  `entry.code()`, and gives `Error::UnknownSoundMode` when it is `None`.
- `SoundModeList::entry_for` (`sound_mode_list.rs:160`): the entry of `entry_named`, else the
  first entry whose `group()` is `SoundModeGroup::from_raw(raw)`.
- `SoundModeList::name_for` (`sound_mode_list.rs:197`), step 3: the table name of
  `REPORTED_NAMES` (`sound_mode_list.rs:67`) when no entry has the group of that name; a name
  without a group is never blocked. `Dolby Atmos` is the only table name without a group.
- `SoundModeGroup::from_raw("DOLBY ATMOS")` is `DolbyDigital`
  (`crates/denon-marantz-proto/src/sound_mode.rs:147`).
- The fuzz target `sound_mode_list` (`fuzz/fuzz_targets/sound_mode_list.rs:53`) checks that a
  `name_for` result that the list does not have has no entry of its group, with the public
  `entry.group()`.

## Goals / Non-Goals

**Goals:**

- `select_sound_mode_entry` selects the list entry `Dolby Atmos`.
- `entry_for` never gives the `Dolby Atmos` entry for another reported mode, and never gives
  another entry for `DOLBY ATMOS`.
- `name_for("DOLBY ATMOS")` gives `Dolby Atmos` also while an old list with `Dolby Surround` is
  there, as it does now.

**Non-Goals:**

- Other list names of one group that are other modes, for example `Dolby Surround` and
  `Dolby Digital`, or `DTS Neural:X` and `DTS Surround`. They keep their behavior; no capture
  shows a wrong result for them.
- A new `SoundModeGroup` variant for Dolby Atmos.
- New public API.

## Decisions

- One table. Each row of `LIST_NAMES` gets a mark, a private enum. The rows are a private
  struct built by two `const fn`, so that each row stays on one line after `cargo fmt`:

  ```rust
  /// How an entry with a list name stands for a reported mode.
  #[derive(Clone, Copy, PartialEq, Eq)]
  enum Stands {
      /// For every mode of its group, also one that the receiver reports in other words.
      ForGroup,
      /// Only for the mode with its own words.
      ForItself,
  }

  struct ListName { name: &'static str, group: SoundModeGroup, stands: Stands }

  const fn by_group(name: &'static str, group: SoundModeGroup) -> ListName; // ForGroup
  const fn by_words(name: &'static str, group: SoundModeGroup) -> ListName; // ForItself

  const LIST_NAMES: [ListName; 24] = [
      // ...
      by_words("Dolby Atmos", SoundModeGroup::DolbyDigital),
      // ...
  ];
  ```

  All other rows use `by_group`. Chosen by the owner. Alternatives: a second table
  that only `code` reads, so `group()` stays `None` for `Dolby Atmos`; rejected: `code` would be
  `Some` while `group` is `None`, against the doc of `group`, and two tables hold list names. A
  new `SoundModeGroup::DolbyAtmos`; rejected: it changes `from_raw("DOLBY ATMOS")` and makes
  `from_select_code("DOLBY DIGITAL")` give two groups.
- The public API keeps its signatures. `from_list_name`, `group` and `code` read the first two
  fields:

  ```rust
  let entry = list.entry_named("DOLBY ATMOS").unwrap();
  assert_eq!(entry.group(), Some(SoundModeGroup::DolbyDigital));
  assert_eq!(entry.code(), Some("DOLBY DIGITAL"));
  zone.select_sound_mode_entry(entry).await?; // sends MSDOLBY DIGITAL
  ```

- A private helper gives the group for a match by group: the group when the row is
  `Stands::ForGroup`, else `None`. A name that is not in `LIST_NAMES` also gives `None`.
- `entry_for`: after `entry_named`, no group match when `raw` is a `REPORTED_NAMES` text whose
  list name is `Stands::ForItself` (`DOLBY ATMOS`). Else the first entry whose helper group is
  `from_raw(raw)`. So a reported `DOLBY AUDIO - DOLBY SURROUND` skips a `Dolby Atmos` entry, and
  `DOLBY ATMOS` does not give a `Dolby Surround` entry.
- `name_for` step 3 uses the helper for both the table name and the entries: a table name that
  is `Stands::ForItself` is never blocked, and an entry that is `Stands::ForItself` blocks no
  table name.
- Fuzz target `sound_mode_list`: chosen by the owner, the group part of the `name_for` check is
  dropped, because the fuzz target cannot see the private mark. The check keeps: a line with an
  entry of the same words gives that name; any other name that the list does not have has no
  entry with its words. The unit tests cover the group rule: it is table logic, not a parser.
  Alternatives: a public method for the mark, or a copy of `Dolby Atmos` in the fuzz target;
  rejected by the owner.
- Cost: each group compare reads the third field of the row that it already finds. No new scan,
  no allocation. The `REPORTED_NAMES` lookup in `entry_for` is 11 word compares, only when
  `entry_named` finds nothing.

## Risks / Trade-offs

- [Another receiver writes Dolby Atmos in other words] → The entry has no code and no group, as
  now. No proof of such a list.
- [`MSDOLBY DIGITAL` does not select Dolby Atmos on a real receiver] → The proof is the protocol
  specs and the device test of task 2.2, which passed on an AVC-A10H; an earlier A10H capture
  does not settle it (proposal). The receiver reports the mode that it selected, so the state
  shows the result.
- [`MSDOLBY DIGITAL` picks Dolby Surround when the signal has no Atmos] → An A10H capture shows
  `Dolby Atmos` in the list with a Dolby Atmos signal and `Dolby Surround` with a PCM signal.
- [A program used `from_list_name("Dolby Atmos") == None`] → The crates are not published yet;
  `CHANGELOG.md` says the result.
- No new bound: the table has a fixed size.
- No parser change. The fuzz target `sound_mode_list` changes its `name_for` check; no new
  target. The seed inputs already hold `Dolby Surround` and `DOLBY ATMOS`.

## Migration Plan

Verification target: unit tests and the allocation test of `denon-marantz-proto`, the fuzz
target `sound_mode_list` (built with `cargo fuzz`), and the verification lines of the project
context, over all feature sets. A test with a real receiver: select the entry `Dolby Atmos` with
an Atmos signal, with the owner's OK before the run.
