# Repository Guidelines for Agents

This document gives project rules for AI agents and human developers who work on
`denon-marantz`, the Rust library to monitor and control Denon and Marantz AV receivers over the
network.
CLAUDE.md is a symlink to AGENTS.md; edit AGENTS.md only.
Also read [README.md](README.md), [CONTRIBUTING.md](CONTRIBUTING.md) and
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Rules & Boundaries

### Working with the user

- Do only what was asked; questions get answers, not edits. Be brief. Say so when you think the
  user is wrong.
- Commit, push or open a pull request only when asked.
- Run the checks of a piece of work in the checkout that holds it.
- Flag real risks. When the user has decided, follow the decision.
- Report results as they are, including failed or skipped checks.

### Always

- Keep changes small, focused, and traceable to a single feature, bug, or explicit request.
- Match the existing code style and follow Rust best practices.
- Keep performance high and allocations low. A change on a hot path keeps its allocation test
  passing (`allocations.rs`).
- Bound every queue, buffer and wait. Use `denon_marantz_shared::tcp` (`connect`, `write_all`,
  `close`) for TCP (`clippy.toml` blocks the direct calls).
- Add or update a fuzz target in `fuzz/fuzz_targets` when a change touches a parser.
- In a test that waits for something that must come, use `wait_until` and `WAIT_LIMIT`
  (CONTRIBUTING.md).
- A device test script sends each action itself when a command can do it, and logs each command
  with its time. A person acts only where no command can do it, and only on a cue from the
  script (CONTRIBUTING.md).
- Treat examples and scripts as test tools, not production code: they get no edge-case
  hardening and no review rounds of their own. Tests, fake receivers, fake HEOS devices and fuzz
  targets are reviewed like library code.
- Run the checks CI runs (CONTRIBUTING.md) before opening a pull request.
- Add a CHANGELOG.md entry for each change that users notice, in the same commit.
- If a change affects how the library talks to the device, test it with a real receiver. The pull
  request names the receiver model and firmware version (CONTRIBUTING.md). A fix for a
  report-only receiver fault follows
  [ADR 0022](docs/adr/0022-receiver-faults-need-evidence-public-reports-included.md) instead.
- Send only commands with proof (a protocol spec, a capture, or a confirmed command list), and
  probe only with read-only queries
  ([ADR 0012](docs/adr/0012-only-proven-commands-and-read-only-probes.md)).
- Write code, comments and docs in short, simple American English. Comments describe the code as
  it is; they never refer to chats or to earlier versions of the code.

### Ask First

- Introduce new crates and dependencies. Name the license.
- Large refactors, cross-cutting changes, or breaking changes to the public API. Breaking changes
  are allowed until the first stable release, but they need approval.
- Any contact with a real receiver: a run of an example or a device test script, or a single
  command or query. Use read-only queries where you can.

### Never

- Introduce dependencies using non-compatible licenses. The project license is MIT only.
- Raise the volume of a real receiver above its value before your first command, or above
  -40 dB.
- Change a speaker setting on a real receiver while a Dirac Live filter is active or not known,
  or turn the subwoofers off while a filter slot holds a filter or the slots are not known.
  `telnet::changes_speaker_setting` lists the commands that count.
- Log titles, HEOS account names or the full text of telnet lines and HEOS messages without the
  `sensitive-logs` feature: they can have personal data
  ([ADR 0025](docs/adr/0025-logs-use-spans-and-hide-personal-data.md)).
- Put IP addresses, device names, email addresses or other details of a test setup into a file
  that is committed. The model name of a receiver is allowed, for example in test data.
- Edit an accepted ADR; supersede it with a new one instead.
- Put a link to a session of a coding agent, or the id of one, into a commit message, a pull
  request or a comment.

---

## Specification workflow

Non-trivial work is planned as an **OpenSpec change** under
[`openspec/changes/<slug>/`](openspec/README.md) before it is implemented. Read
[docs/workflow.md](docs/workflow.md) before creating one.

- **Implementing a change:** read its `proposal.md`, `design.md`, `specs/**/spec.md`, `adr.md` and
  `tasks.md` in full first, and the ADRs in [docs/adr/](docs/adr/README.md). Work through `tasks.md`
  in order and do not exceed its scope. Re-verify every `file:line` reference in `design.md`
  against the current source.
- **Blocked?** If an Open Question in `design.md` blocks you, or an approval a task needs is
  missing, stop and report it. When the code must differ from the artifacts, change the artifacts
  in the same pull request; do not only change the code.
- **Do not archive a change in its implementation pull request.** Archiving happens after the
  merge to `main`: it merges the requirements into the living specs under `openspec/specs/`.
- **Durable decisions** become new, immutable ADRs in [docs/adr/](docs/adr/README.md). Anything
  narrower belongs in the change's `design.md`.
- **Authoring needs Node 22.20+** and the pinned CLI (`npx @fission-ai/openspec@2.4.1`). The skills
  for a coding agent are installed per developer
  (`npx @fission-ai/openspec@2.4.1 init --tools <tool> --scope project`). Do not commit them
  (`.gitignore` covers `.claude` and `.agents`).

`openspec/config.yaml` carries the project's conventions and the CLI injects them into every
artifact.

---

## General Engineering Rules

### Think Before Coding

- State your assumptions. If uncertain, ask.
- If there are several readings of a request, present them; do not pick one silently.
- If a simpler approach exists, say so and propose it.

### Simplicity First

- No features beyond what was requested.
- No abstractions for single-use code.
- No options or configuration that were not requested.

### Surgical Changes

- Touch only what the request needs. Do not change nearby code, comments, or formatting.
- Do not refactor code that works.
- Never remove a comment unless what it says is resolved.
- Remove imports, variables, or functions that **your** changes made unused. Mention other unused
  code in the pull request; do not delete it unless asked.
