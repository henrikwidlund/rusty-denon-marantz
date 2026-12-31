# ADR 0027 — The README is for users; the device notes have their own file

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted, supersedes part of ADR-0012 and ADR-0013                       |
| **Supersedes** | [ADR 0012](0012-only-proven-commands-and-read-only-probes.md), only the place that items 3 and 6 of its Decision and its consequence about untested texts name (the README); [ADR 0013](0013-no-work-around-without-proof-of-a-receiver-fault.md), only the place that its consequence about untested parts and suspected faults names (the README) |
| **Date**       | 2026-12-31                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | ADRs 0010, 0012, 0013, 0018, 0022; files `crates/denon-marantz/README.md`, `docs/device-notes.md`, `docs/ARCHITECTURE.md` |

## Context

`crates/denon-marantz/README.md` is the first page of the repository and will be the page of
the crate on crates.io. It had about 1300 lines. About 200 of them were lists for a reader with
a problem on one receiver: what was tested on a real receiver, what was not, and what receivers
and HEOS devices do. A user who wants to learn the API had to scroll past them, and each new
test result made the README longer.

The ADRs 0010, 0012, 0013, 0018 and 0022 name these README sections ("Tested", "Not tested").

## Decision

**The README explains how to use the library. `docs/device-notes.md` holds the lists about
devices.**

- The README has: what the library does, the supported receivers, the setup, the API with
  examples, the features, the crates, logging, and the details of the behavior that a program
  can set or must handle.
- `docs/device-notes.md` has: "Tested", "Not tested", "Notes about receivers" and "Notes about
  HEOS".
- The README keeps a short part, "Tested devices", that names the tested receiver and links to
  `docs/device-notes.md`.
- `docs/ARCHITECTURE.md` stays the document for developers who change the library.

**Where an accepted ADR names the README sections "Tested" or "Not tested", or says that the
README says what is not tested or which faults are only suspected, read
`docs/device-notes.md`.** This replaces the place that ADR 0012 (items 3 and 6 of its Decision
and its consequence about untested texts) and ADR 0013 (its consequence about untested parts
and suspected faults) name. The rules of these ADRs do not change: the project still says in
writing which parts are not tested and which faults are only suspected.

Rejected:

- Keep the lists in the README: the README keeps growing with each test result.
- Move the lists to `docs/ARCHITECTURE.md`: that file is for developers of the library, and the
  lists are for users with one receiver.

## Consequences

- A new test result, an untested part or a note about a receiver goes into
  `docs/device-notes.md`, in the same commit as the change (AGENTS.md, "Always").
- The README links to `docs/device-notes.md` with full URLs, because crates.io shows the README
  without the other files.
- A link to the old README anchors `#tested`, `#not-tested` or `#notes-about-receivers` from
  outside the repository does not find its section.
