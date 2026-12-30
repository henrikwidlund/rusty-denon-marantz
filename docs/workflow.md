# Development workflow — plan first, then implement

This project runs a **spec-driven** workflow on [OpenSpec](https://openspec.dev): no non-trivial
change is implemented before it is written down as a _change_ that agents (and humans) build
_against_, and the durable decisions made along the way are captured as
[Architecture Decision Records (ADRs)](adr/README.md).
This page is the overview; the details are in [openspec/README.md](../openspec/README.md)
and the forked workflow schema at `openspec/schemas/spec-driven-with-adr/`. The decision to adopt
it is [ADR 0001](adr/0001-adopt-openspec.md).

## The flow

```mermaid
flowchart TD
    T(["Trigger: GitHub issue, feature request, review finding"]) --> SMALL{"Trivial?"}
    SMALL -->|"Yes: typo, simple fix"| PR["Fix, CHANGELOG entry if users notice it, PR"]
    SMALL -->|"No"| PROP["Propose a change (/openspec-propose)"]
    PROP --> ART["Fill artifacts<br/>proposal → specs → design → adr → tasks"]
    ART --> IMPL["Apply in phases<br/>all CI checks pass"]
    IMPL --> ARCH["Archive after the merge (/openspec-archive-change)<br/>deltas merge into openspec/specs/"]
    ART -. "durable decisions" .-> ADR["Record as ADRs<br/>docs/adr/NNNN"]
    IMPL -. "durable decisions" .-> ADR
```

## What is a change

A **change** under [`openspec/changes/`](../openspec/changes) is the plan for one piece of work:

- `proposal.md` — why, what changes, which capabilities are new or modified, impact, the receiver
  protocols it depends on (telnet, AppCommand, web interface, status pages, HEOS CLI, SSDP, mDNS)
  with the proof for each line (a protocol spec, a capture, or a confirmed command list, see
  [ADR 0012](adr/0012-only-proven-commands-and-read-only-probes.md)), new dependencies with their
  licenses.
- `specs/<capability>/spec.md` — the behavior delta (`ADDED` / `MODIFIED` / `REMOVED`
  requirements with WHEN/THEN scenarios) against the living specs in `openspec/specs/`.
- `design.md` — how: Current State Analysis against a named commit, the public API as Rust
  signatures, decisions with alternatives, the bounds it introduces, a Failure Mode Analysis where
  the change touches a risky surface (the list is in `openspec/config.yaml`, rules for `design`),
  the fuzz targets a parser change needs, and the verification target.
- `adr.md` — the ADR review manifest: which in-force ADRs were read, which new ADRs were written.
- `tasks.md` — the phased checklist that `/openspec-apply-change` works through, including the
  unit tests, the fuzz targets, the rustdoc and the `CHANGELOG.md` entry.

`openspec/config.yaml` injects the project conventions into every artifact, so an author does not
have to remember them.

A **trivial** fix (a typo, a one-line check, a doc correction) does not need a change: fix it,
add the `CHANGELOG.md` entry if users notice it, open the PR. If it is not clear whether a fix is
trivial, ask "would a reviewer want to see the intended behavior written down before reading the
diff?". If yes, write a change.

## The living specs

[`openspec/specs/`](../openspec/specs) describes what the library _does_, one capability per
folder. You do not hand-edit it; it grows and changes when a change is archived. A change that
alters released behavior carries a `MODIFIED` delta for the affected capability, which makes the
behavior change reviewable next to the code.

## Applying a change

- Complete the artifacts, then **apply** — work the `tasks.md` checklist. Every pull request
  passes the checks CI runs: `cargo fmt --all --check`, the comment wrap check, clippy and the
  doc tests over the feature sets, the tests with all features, the build with the minimum
  supported Rust version, the embedded build, the documentation build, the docs as docs.rs
  builds them, the checks of the fuzz targets, the publish dry run, the coverage limit
  ([CONTRIBUTING.md](../CONTRIBUTING.md)), the OpenSpec validation of the open changes, the
  living specs and the workflow schema
  ([openspec/README.md](../openspec/README.md#validation)) and
  `python3 tools/openspec-version.py`. CI cannot run a test with a real receiver. Run it by hand
  when the change affects how the library talks to the device
  ([CONTRIBUTING.md](../CONTRIBUTING.md#testing-with-real-devices)).
- When the code must differ from the change, the change's artifacts are updated **in the same
  PR**, so that the artifacts and the code say the same thing.
- A change is **archived after its pull request has merged**, not in that pull request: archiving
  merges its spec deltas into `openspec/specs/` and moves the folder to `openspec/changes/archive/`,
  which would claim behavior that has not been merged.
- `CHANGELOG.md` stays the user-facing record of every release; the archived change is the
  engineering record.

## Handing a change to an agent

Give the agent the change and let it read all of it first:

```text
Implement the OpenSpec change `<slug>`: read proposal.md, design.md, every spec delta, adr.md and
tasks.md under openspec/changes/<slug>/ and the ADRs in docs/adr/ first, then work through tasks.md
in order. Stop and ask if an Open Question or a missing approval blocks a task.
```

## Recording decisions (ADRs)

Durable decisions are captured as **Architecture Decision Records** in
[docs/adr/](adr/README.md) — one short file per decision (Context / Decision / Consequences).
Write an ADR when a choice is worth being able to find later on its own: a technology or pattern
the library commits to, a boundary of the public API, a "we are deliberately _not_ doing X".

| What it is                                              | Where it goes                         |
| ------------------------------------------------------- | ------------------------------------- |
| Behavior a library user can observe                     | a spec delta, then `openspec/specs/`  |
| How one change is built, with the alternatives weighed  | the change's `design.md`              |
| A decision that binds future changes                    | a new ADR in `docs/adr/`              |
| A convention every artifact has to follow               | `openspec/config.yaml`                |
| What a user of the library notices in a release         | `CHANGELOG.md`                        |

In short: a **change** describes _work to build_; an **ADR** records _a decision and its
rationale_. ADRs are **immutable** once accepted. To change a decision, write a _new_ ADR whose
`Supersedes:` field names the old one; the design and `adr` steps of the schema follow those links
to find the decisions that are in force. When the field names only some parts of the old ADR, the
rest of it stays in force ([docs/adr/README.md](adr/README.md)).

## Tooling

**Reading needs nothing** — it is all Markdown. **Authoring** needs Node 22.20+ and the OpenSpec
CLI (`npx @fission-ai/openspec@2.4.1`). OpenSpec works with many AI coding tools, and without
any: `npx @fission-ai/openspec@2.4.1 init --tools <tool> --scope project` installs the skills for
the tool you use (`npx @fission-ai/openspec@2.4.1 init --help` lists them): `/openspec-propose`,
`/openspec-apply-change`, `/openspec-archive-change` and the `/openspec` router, which picks the
skill for a request in plain words. The generated files are not tracked. See
[openspec/README.md](../openspec/README.md),
which also describes the [validation](../openspec/README.md#validation) a change has to pass and
how the workflow schema is
[matched to OpenSpec](../openspec/README.md#matching-the-workflow-schema-to-openspec): the schema
is a copy, and updating the CLI does not update it. Every coding agent reads
[AGENTS.md](../AGENTS.md) in the repository root (`CLAUDE.md` links to it).
