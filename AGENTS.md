# Repository Guidelines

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
- Match the existing code style. The lints in `Cargo.toml` and `clippy.toml` must pass.
- Use modern language features that `rust-version` in `Cargo.toml` allows.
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
- Run the checks in [CONTRIBUTING.md](CONTRIBUTING.md#checks-before-a-pull-request) before opening
  a pull request. CI runs them and more.
- Add a CHANGELOG.md entry for each change that users notice, in the same commit.
- Update the docs in the same commit when a change makes them wrong or adds something that
  belongs in them: rustdoc, `crates/denon-marantz/README.md`, the READMEs of the other crates,
  `docs/ARCHITECTURE.md`, `docs/usage-details.md`, `docs/device-notes.md` and each other doc
  that the change makes wrong (for example `CONTRIBUTING.md` when a check changes). ADRs and
  `openspec/specs/` have their own rules ([docs/workflow.md](docs/workflow.md)).
  [ADR 0027](docs/adr/0027-the-readme-is-for-users-device-notes-have-their-own-file.md) and
  [ADR 0028](docs/adr/0028-usage-details-have-their-own-file.md) say what the README,
  `docs/usage-details.md` and `docs/device-notes.md` hold.
- If a change affects how the library talks to the device, test it with a real receiver. A coding
  agent asks first (see [Ask First](#ask-first)). The pull request names the receiver model and
  firmware version (CONTRIBUTING.md). A fix for a report-only receiver fault follows
  [ADR 0022](docs/adr/0022-receiver-faults-need-evidence-public-reports-included.md) instead.
- Send only commands with proof (a protocol spec, a capture, or a confirmed command list), and
  probe only with read-only queries
  ([ADR 0012](docs/adr/0012-only-proven-commands-and-read-only-probes.md)).
- Write code, comments, docs, issues, pull request texts and reviews in short, simple American
  English. Comments describe the code as it is; they never refer to chats or to earlier versions
  of the code.
- In issues, pull request texts and reviews, start each point with what goes wrong and why, then
  the ask. On GitHub, write each paragraph as one line; do not wrap at a fixed width.
- Make one commit per logical change. [Commit Messages](CONTRIBUTING.md#commit-messages) has the
  form of the message.
- A pull request says so when AI was used to write the change. Whether a commit message says so
  is the choice of the developer.
- When the work is done, delete what you made for it: scratch clones, temporary probe files,
  helper scripts, temporary target folders, finished worktrees. Delete only what you made.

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

### Reviews

- Review Rust code for: bugs, inconsistencies (docs and comments against code, parallel code
  paths), edge cases, whether fuzzing is needed or a fuzz target needs an update, APIs that are
  hard to use, performance and allocations. Read the full diff, tests included. Report each point,
  also a point with no findings. This covers library code, tests, fake receivers, fake HEOS
  devices and fuzz targets; examples and scripts get no review rounds (see Always).
- Get a review before you offer a commit. After each fix round, get a full review again, until a
  full review finds nothing new. Each review is done by a reviewer who did not write the change.
- A reviewer changes no file and runs no build or test. It checks each finding against the spec
  and the code before reporting it. When the same kind of finding comes again, find and fix its
  cause.
- Reviews of ADRs, docs and specs have a
  [stop rule](docs/workflow.md#reviews-of-adrs-docs-and-specs).

### Checks

- Do not run cargo build, test or clippy while code is still being edited. During review rounds,
  run only the checks for what changed. Run the full check set
  ([CONTRIBUTING.md](CONTRIBUTING.md#checks-before-a-pull-request)) once, after a full review
  finds nothing new. A failure there starts one more fix round.
- Build with the dev profile. Use a release build only when the result depends on it. Run the
  touched tests in one call per crate.
- A change that only touches comments or docs needs no build or test run, except for the checks
  in this table. Run the checks of each row that applies. The commands are in
  [CONTRIBUTING.md](CONTRIBUTING.md#checks-before-a-pull-request).

  | The change touches | Run |
  | --- | --- |
  | A code block in a doc comment or in `crates/denon-marantz/README.md` | The doctests (`cargo test --doc`) |
  | A link in a doc comment | `cargo doc` |
  | A comment in Rust code | `tools/fmt-comments.sh --check` |
  | A file with an OpenSpec CLI command | `python3 tools/openspec-version.py` |
  | A file under `openspec/` | The OpenSpec validate commands |
- A git worktree uses the target folder of the main checkout (`CARGO_TARGET_DIR`).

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
- Check a claim before you state it or act on it, also a claim from another agent, a README or a
  doc. Until then, mark it as "not checked" and name its source.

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
- Report a problem that you find outside the request; do not fix it unless asked.
