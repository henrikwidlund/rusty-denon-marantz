# ADR 0003 — The crates are licensed MIT only

|                |                                                                  |
| -------------- | ---------------------------------------------------------------- |
| **Status**     | Accepted                                                         |
| **Supersedes** | — (none)                                                         |
| **Date**       | 2026-12-19                                                       |
| **Deciders**   | rusty-denon maintainers                                          |
| **Related**    | change `workspace-and-quality`; commits `eca314d`, `b00a6cb`; files `Cargo.toml`, `LICENSE`, `deny.toml`, `README.md` ("Credits") |

## Context

Many Rust crates use the dual license MIT OR Apache-2.0. This workspace has used MIT alone since
its first commit (`eca314d`): `license = "MIT"` in the root `Cargo.toml`, which every crate
takes from the workspace.

Parts of the library are based on an MIT-licensed project that the README credits ("Credits";
`b00a6cb`), for example how `AppCommand` requests are built. Its MIT notice must stay with the code.
The `LICENSE` file has that notice and the notice of this project, under one MIT text.

The decision is recorded in the manifests and in `LICENSE`.

## Decision

**All crates of the workspace are licensed MIT only.** `LICENSE` keeps the copyright notice of
the credited MIT project next to the notice of this project. Each published crate carries the
same `LICENSE` file.

The maintainers chose MIT only and not the dual license (stated by the maintainers at the time; not
in a commit message). The reason (reconstructed; not written down at the time): one license that
matches the credited MIT code. A second license would cover only the new code, while the credited
parts stay MIT, so a user would have to track which license applies to which part.

Alternatives considered:

- **MIT OR Apache-2.0, as many Rust crates do.** Not chosen, for the reason above.

## Consequences

**Positive**

- One license text for the whole workspace and for every published crate.
- The notice of the credited project stays with the code that is based on it.

**Negative / costs**

- Users who need the patent grant of Apache-2.0 do not get it.
- A change to dual licensing later needs the consent of all contributors.
- Dependencies are still checked against a wider list of licenses (`deny.toml`); this ADR is about
  the license of the crates of this workspace only.
