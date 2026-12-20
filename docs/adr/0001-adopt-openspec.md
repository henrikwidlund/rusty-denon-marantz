# ADR 0001 — Adopt OpenSpec (`spec-driven-with-adr`) as the spec-driven workflow

|                |                                                        |
| -------------- | ------------------------------------------------------ |
| **Status**     | Accepted                                               |
| **Supersedes** | — (none)                                               |
| **Date**       | 2026-12-19                                             |
| **Deciders**   | rusty-denon maintainers                                |
| **Related**    | files `openspec/README.md`, `openspec/config.yaml`, `docs/workflow.md` |

## Context

This library is written largely with coding agents, and its public API is what programs that
control a receiver build on. Two things must be written down in a fixed place: what the library
is specified to do, and why it is built the way it is. Without a fixed place for either, behavior
is only described by the code, and the reason for a decision is lost once its change has merged.
Many past reasons were only in commit messages and pull requests, or not written down at all.
Many of them come from how real receivers behave, which the code alone does not show.

The Unfolded Circle integration SDK
([integration-rust-sdk](https://github.com/unfoldedcircle/integration-rust-sdk)) and
[remote-ui](https://github.com/unfoldedcircle/remote-ui) already plan their work with OpenSpec and
the `spec-driven-with-adr` schema.

## Decision

Adopt **OpenSpec** with the community **`spec-driven-with-adr`** schema, as the integration SDK
does.

1. **Behavior is in `openspec/`.** A unit of work is a _change_,
   `openspec/changes/<kebab-slug>/`, with `proposal.md`, `specs/<capability>/spec.md`, `design.md`,
   `adr.md` and `tasks.md`. Once its pull request has merged, the change is archived, which merges
   its requirements into the living specs under `openspec/specs/`.
2. **The schema is a copy in the repository**, `openspec/schemas/spec-driven-with-adr/`, so the
   workflow is pinned and reviewable. One local edit: ADRs are written to `docs/adr/`, where the
   community schema writes `<repo>/adr/`.
3. **The CLI version is pinned**, to 2.4.1 at adoption, the version the integration SDK uses.
   Every command names it, a workflow checks that, and a new release is adopted on purpose as
   [openspec/README.md](../../openspec/README.md) describes.
4. **Project conventions are in `openspec/config.yaml`**, which the CLI injects into every
   artifact: the public API as the product, bounds and failure modes, the verification lines CI
   runs, fuzz targets for parsers, rules for tests with a real receiver, ask-first dependencies.
5. **Durable decisions are ADRs** at `docs/adr/NNNN-short-kebab-slug.md`, immutable once accepted. A
   decision is revisited by a new ADR whose `Supersedes` field names the old one.
6. **The history is backfilled.** The behavior that existed at adoption is recorded as archived
   changes dated the adoption day, one per group of capabilities, and the decisions made before
   adoption are recorded as ADRs 0002 and up. Each reason without a commit or a document to cite
   carries one of two marks: "(reconstructed; not written down at the time)", or "(stated by the
   maintainers at the time; not in a commit message)".

Alternatives considered:

- **No written workflow, design notes in pull requests.** Rejected: neither the specified
  behavior nor the reasons for a decision can be found later, and an agent that starts new work
  has nothing to build against.
- **The built-in `spec-driven` schema.** Rejected: it has no ADR step, so durable decisions would
  stay inside individual changes.
- **Adopt without a backfill.** Rejected: the living specs would only cover new work, and the
  reasons for the existing design would stay in many places.

## Consequences

**Positive**

- One place for behavior (`openspec/specs/`), one for open work (`openspec/changes/`), one
  for decisions (`docs/adr/`).
- The same workflow as the integration SDK and remote-ui.
- Conventions reach every author, human or agent, through `config.yaml`, and
  `openspec validate --strict` checks the structure in CI.
- [docs/workflow.md](../workflow.md) describes the steps of a change for authors and reviewers.

**Negative / costs**

- Authoring needs Node 22.20 or newer and the OpenSpec CLI. Reading needs nothing.
- Each developer installs the skills for their own coding agent
  (`openspec init --tools <tool>`); they are not tracked.
- The schema copy is re-synced by hand when a new OpenSpec release is adopted.
- Five artifacts are more than a trivial fix needs. A trivial fix needs no change, and a small
  change keeps `design.md` and `adr.md` short.
- Reasons that were not written down at the time can be wrong in the backfilled ADRs; a maintainer
  who knows better supersedes the ADR.
