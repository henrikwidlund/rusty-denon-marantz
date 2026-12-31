# Development workflow: plan first, then implement

This project plans work with [OpenSpec](https://openspec.dev). A change that is not trivial is
written down as a _change_ before it is implemented. Agents and humans then build what the
change says. Decisions that must last are recorded as
[Architecture Decision Records (ADRs)](adr/README.md).

This page is the overview. The details are in [openspec/README.md](../openspec/README.md) and in
the workflow schema at `openspec/schemas/spec-driven-with-adr/`, which is a copy that this
project keeps. [ADR 0001](adr/0001-adopt-openspec.md) records the decision to use OpenSpec.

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
folder. Do not edit it by hand, except the `## Purpose` of a spec (see the `specs` instruction
in [the schema](../openspec/schemas/spec-driven-with-adr/schema.yaml)). The rest changes when a
change is archived. A change that alters released behavior has a `MODIFIED` delta for the
capability, so a reviewer sees the new behavior next to the code.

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
- A change is **archived after its pull request has merged**, not in that pull request.
  Archiving merges its spec deltas into `openspec/specs/` and moves the folder to
  `openspec/changes/archive/`. If the change is archived in the pull request, the living specs
  describe behavior that is not merged yet.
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

Decisions that must last are recorded as **Architecture Decision Records** in
[docs/adr/](adr/README.md): one short file per decision (Context / Decision / Consequences).
Write an ADR when someone will need to find the choice later: a technology or pattern that the
library keeps, a boundary of the public API, or a thing that the project chose not to do.

| What it is                                              | Where it goes                         |
| ------------------------------------------------------- | ------------------------------------- |
| Behavior a library user can observe                     | a spec delta, then `openspec/specs/`  |
| How one change is built, with the alternatives compared | the change's `design.md`              |
| A decision that binds future changes                    | a new ADR in `docs/adr/`              |
| A convention every artifact has to follow               | `openspec/config.yaml`                |
| What a user of the library notices in a release         | `CHANGELOG.md`                        |

A **change** describes _work to build_. An **ADR** records _a decision and its reason_. An
accepted ADR is not changed. To change a decision, write a _new_ ADR whose `Supersedes:` field
names the old one. The design and `adr` steps of the schema follow those links to find the
decisions that are in force (still valid). When the field names only some parts of the old ADR,
the rest of it stays in force ([docs/adr/README.md](adr/README.md)).

## Reviews of ADRs, docs and specs

A review of prose can go on for many rounds and find only wording points. This rule stops that.
When two review rounds in a row find only wording points, a later round blocks only on:

- real errors,
- text that is easy to misread,
- gaps that could cause problems later.

List pure wording points. Do not start a new round for them.

## Tooling

- **Reading** needs no tool: all files are Markdown.
- **Authoring** needs Node 22.20+ and the OpenSpec CLI (`npx @fission-ai/openspec@2.4.1`).
- **Skills for a coding tool** are optional. OpenSpec also works without one.
  `npx @fission-ai/openspec@2.4.1 init --tools <tool> --scope project` installs the skills for
  the tool you use (`npx @fission-ai/openspec@2.4.1 init --help` lists the tools):
  `/openspec-propose`, `/openspec-apply-change`, `/openspec-archive-change` and `/openspec`,
  which picks the skill for a request in plain words. The generated files are not tracked.
- Every coding agent reads [AGENTS.md](../AGENTS.md) in the repository root (`CLAUDE.md` links
  to it).

[openspec/README.md](../openspec/README.md) has the details. It also describes the
[validation](../openspec/README.md#validation) that a change must pass, and how the workflow
schema is [matched to OpenSpec](../openspec/README.md#matching-the-workflow-schema-to-openspec):
the schema is a copy, and an update of the CLI does not update it.
