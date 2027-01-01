# ADR 0028 — The usage details have their own file

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted, supersedes part of ADR-0027                                    |
| **Supersedes** | [ADR 0027](0027-the-readme-is-for-users-device-notes-have-their-own-file.md), only the place that the first item of its Decision names for "the details of the behavior that a program can set or must handle" (the README) |
| **Date**       | 2027-01-01                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | ADRs 0010, 0011, 0015, 0021, 0025, 0027; files `crates/denon-marantz/README.md`, `docs/usage-details.md`, `docs/ARCHITECTURE.md` |

## Context

After ADR 0027, `crates/denon-marantz/README.md` still had about 1150 lines. About 350 of them
were the part "Details", which says "Most programs do not need it". Two more blocks in
the other parts had rules that most programs do not need: the timing of the reads after a
command over HTTP, and how the count of the quick selects is found. A new user had to read
past them to learn the API.

The ADRs 0010, 0011, 0015, 0021 and 0025 name README sections that are in these parts ("Telnet
probe", "Connect from stored values", "Short network loss", "Log spans").

## Decision

**The README explains what most programs need. `docs/usage-details.md` holds the options and
the behavior that most programs do not need.**

- `docs/usage-details.md` has: "Settings without telnet", "Reads after a command over HTTP",
  "Connect from stored values", "Quick select slots", "Telnet probe", "Short network loss",
  "Telnet queries", "Signal changes", "BT.2020" and "Log spans".
- The README keeps the part "Details" with "Connection settings" and one line with a link for
  each part of `docs/usage-details.md`.
- The README keeps every code example, so that each one stays a doc test of the packaged
  crate. `docs/usage-details.md` has no code example.
- The other rules of ADR 0027 do not change.

**Where an accepted ADR names one of the README sections above, read
`docs/usage-details.md`.**

Rejected:

- Keep the parts in the README: a new user reads past rules that most programs do not need.
- Move the parts to `docs/ARCHITECTURE.md`: that file is for developers who change the
  library, and these parts are for users of the library.
- Move "Connection settings" too: its code example would not be a doc test of the packaged
  crate, because the package does not have the `docs` folder.

## Consequences

- A new option or rule that most programs do not need goes into `docs/usage-details.md`, in
  the same commit as the change (AGENTS.md, "Always").
- The README links to `docs/usage-details.md` with full URLs, because crates.io shows the
  README without the other files.
- A link to the old README anchors of the moved parts, for example `#telnet-probe`, from
  outside the repository does not find its section.
