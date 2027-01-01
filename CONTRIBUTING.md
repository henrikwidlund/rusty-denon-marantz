# Contributing to `denon-marantz`

You can contribute with issues and PRs. File an issue for a problem you find.
Code contributions are welcome.

Please follow the [Code of Conduct](CODE_OF_CONDUCT.md).

Contents:

- [What is merged](#what-is-merged)
- [Rules](#rules)
- [Breaking Changes](#breaking-changes)
- [Suggested Workflow](#suggested-workflow)
- [Setup](#setup)
- [Checks before a pull request](#checks-before-a-pull-request)
- [Lock files](#lock-files)
- [Fuzzing](#fuzzing)
- [Testing with real devices](#testing-with-real-devices)
- [Commit Messages](#commit-messages)
- [PR Feedback](#pr-feedback)
- [Release](#release)
- [Copyright notice](#copyright-notice)

## What is merged

Maintainers merge changes that improve the project.

Maintainers do not merge changes that only change style or make the code
harder to read. A change can be reverted if it breaks something.

Contributions must also follow the other rules in this document.

## Rules

Please do:

- **DO** follow the style of the file you change, even if it differs from the
  general guidelines.
- **DO** run `tools/fmt-comments.sh` (needs nightly rustfmt of a fixed date,
  see [Setup](#setup), also for the pre-commit hook) and `cargo clippy`
  before you push.
- **DO** use `denon_marantz_shared::tcp` (`connect`, `write_all`, `close`) for
  TCP connections. `clippy.toml` blocks the direct connect, write, flush and
  shutdown calls.
- **DO** edit `crates/denon-marantz/README.md`. The `README.md` in the
  repository root is a symbolic link to it.
- **DO** keep discussions focused. For a new topic, open a new issue.
- **DO** add a `CHANGELOG.md` entry for each change that users notice, in the
  same commit.
- **DO** update the docs in the same commit when a change makes them wrong or
  adds something that belongs in them: rustdoc,
  `crates/denon-marantz/README.md`, the READMEs of the other crates,
  `docs/ARCHITECTURE.md`, `docs/usage-details.md`, `docs/device-notes.md` and
  each other doc that the change makes wrong (for example this file when a
  check changes). ADRs and `openspec/specs/` have their own rules
  ([docs/workflow.md](docs/workflow.md)).
- **DO** treat examples and scripts for device tests, and other scripts, as
  test tools, not production code: they get no edge-case hardening and no
  review rounds of their own. Tests, fake receivers, fake HEOS devices and
  fuzz targets are reviewed like library code.

Please do not:

- **DON'T** make PRs for style changes only.
- **DON'T** send big PRs before an issue. Open an issue first, so we can agree
  on the plan before you spend much time.
- **DON'T** commit code that you did not write. If you find code that fits
  this project, open an issue and discuss it first.
- **DON'T** change license files or headers. If you see a problem with them,
  open an issue.
- **DON'T** add new features without an issue and a discussion first.

## Breaking Changes

Breaking changes are allowed until the first stable release, but they need the
approval of the maintainers. Describe breaking changes in the PR and explain
why they are needed.

## Suggested Workflow

1. Create an issue for your work.
    - You can skip this for small changes.
    - Use an existing issue on the topic if there is one.
    - Get agreement that the change is a good one.
    - Say if you plan to implement it. You can ask to be assigned to the issue.
2. Create a fork of the repository on GitHub, if you do not have one.
3. In your fork, create a branch from `main` (`git checkout -b mybranch`).
    - Use a name that shows the purpose, for example
      `githubhandle/bug-description` or `githubhandle/feat-issue_id`.
4. Make your changes on the branch.
    - For a change that is not trivial, plan it as an OpenSpec change first,
      see [docs/workflow.md](docs/workflow.md).
    - Read the "Always" and "Never" lists in [AGENTS.md](AGENTS.md). They
      hold for every contributor, for example the volume limit on a real
      receiver, and no IP addresses or device names in a committed file.
      The "Ask First" rule on device tests is for coding agents: you may test
      with your own receiver without asking.
      A coding agent follows the whole file.
5. Add tests for your change, if applicable.
    - In a test that waits for something that must come, use `wait_until`
      and `WAIT_LIMIT` from
      `crates/denon-marantz-heos/tests/common/wait.rs`.
    - A fake or an integration test (under `tests/`) that needs a free TCP
      port gets it from `listener` or `free_socket` in
      `crates/denon-marantz-heos/tests/common/local.rs`, so that it does not
      get a port that another test needs closed.
    - A shared fake (under `tests/common/`) starts its tasks with
      `TaskPanics::spawn` from
      `crates/denon-marantz-heos/tests/common/tasks.rs` and calls
      `TaskPanics::check` when it is dropped, so that a panic in a task of
      the fake fails the test.
    - If you change a parser, see [Fuzzing](#fuzzing).
6. Run the [checks](#checks-before-a-pull-request). All must pass.
7. Commit your changes.
    - Follow [Commit Messages](#commit-messages).
8. Create a PR against the **main** branch.
    - Describe the issue or improvement, the type of change and linked issues.
    - If AI was used to write the change, say so in the PR. Whether a commit
      message says so is your choice.
    - Check that all CI checks pass. If CI fails, fix your changes or ask for
      help.
9. Wait for feedback from the maintainers.
10. When the maintainers approve and all checks pass, the PR is merged.
    - You can delete your branch after the merge.

## Setup

Comments wrap at 100 columns. Stable rustfmt cannot do this, so
`tools/fmt-comments.sh` formats the code and wraps the comments with nightly
rustfmt of a fixed date. CI checks it. The pre-commit hook in `.githooks`
checks it before each commit, once it is turned on with
`git config core.hooksPath .githooks`.

```sh
rustup toolchain install "$(tools/fmt-comments.sh --toolchain)" --profile minimal --component rustfmt
git config core.hooksPath .githooks # optional: turns the pre-commit hook on
```

[Checks before a pull request](#checks-before-a-pull-request) has the full
list of checks to run before a PR, with the checks for each feature set and
for the fuzz crate.

Fuzz targets for the parsers are in `fuzz/`. Benchmarks use `criterion`.

## Checks before a pull request

Run these checks. All must pass. A change that only touches comments or docs
needs fewer checks, see "Checks" in [AGENTS.md](AGENTS.md#checks).

```
export RUSTFLAGS="-D warnings"
cargo fmt --all --check
tools/fmt-comments.sh --check
cargo clippy --locked --workspace --all-targets --all-features
cargo clippy --locked -p denon-marantz-heos --all-targets
cargo test --locked --workspace --all-features --no-fail-fast
cargo test --locked -p denon-marantz --lib https
cargo test --locked -p denon-marantz --test avr https
cargo test --locked -p denon-marantz --test telnet logs_hide
cargo test --locked -p denon-marantz-heos --test client logs_hide
RUSTDOCFLAGS="-D warnings" cargo doc --locked --workspace --no-deps --all-features
msrv="$(sed -n 's/^rust-version = "\(.*\)"/\1/p' Cargo.toml)"
cargo +"$msrv" check --locked --workspace --all-targets --all-features
cargo deny --locked check
cargo deny --locked --manifest-path fuzz/Cargo.toml check
cargo audit
cargo audit --file fuzz/Cargo.lock
for f in "" telnet http https discovery mdns telnet,http serde http,serde heos telnet,heos; do
  cargo clippy --locked -p denon-marantz --no-default-features --features "$f" --all-targets
  cargo check --locked -p denon-marantz --no-default-features --features "$f"
  cargo test --locked -p denon-marantz --no-default-features --features "$f" --doc
  RUSTDOCFLAGS="-D warnings" cargo doc --locked -p denon-marantz --no-deps --no-default-features --features "$f"
done
cargo fmt --manifest-path fuzz/Cargo.toml --check
cargo clippy --locked --manifest-path fuzz/Cargo.toml --all-targets
OPENSPEC_TELEMETRY=0 npx --yes --ignore-scripts @fission-ai/openspec@2.4.1 validate --changes --strict --no-interactive
OPENSPEC_TELEMETRY=0 npx --yes --ignore-scripts @fission-ai/openspec@2.4.1 validate --specs --strict --no-interactive
OPENSPEC_TELEMETRY=0 npx --yes --ignore-scripts @fission-ai/openspec@2.4.1 schema validate spec-driven-with-adr
python3 tools/openspec-version.py
```

- The four `cargo test` lines with `https` and `logs_hide` run the tests
  and checks that apply only without the `https` or `sensitive-logs`
  feature. Each line must run at least one test.
- The `cargo +"$msrv"` line checks the minimum Rust version. The line
  before it reads the version from `rust-version` in the root
  `Cargo.toml`. Install the toolchain with
  `rustup toolchain install "$msrv"`.
- `cargo deny` and `cargo audit` need
  `cargo install cargo-deny cargo-audit`.
- `tools/fmt-comments.sh` needs nightly rustfmt, see [Setup](#setup).
- The three `openspec` lines need Node.js 22.20 or newer, see
  [openspec/README.md](openspec/README.md#working-on-it). The
  `openspec-version.py` line needs Python 3.
- CI runs these checks too, and more: other systems, an embedded build,
  the docs as docs.rs builds them with the nightly toolchain, a publish
  dry run, coverage with at least 90 % of the lines, and a SonarQube scan
  for PRs that do not come from a fork.
- Each job of `ci.yml` stops after 30 minutes (45 for coverage, 10 for
  OpenSpec), so a test or a step that hangs fails. The fuzz run
  (`fuzz.yml`) stops after 60 minutes.
- CI runs `cargo deny` and `cargo audit` when the dependencies change and
  once a day.

## Lock files

`fuzz/` is its own workspace with its own `Cargo.lock`. `cargo update` in the
repository root does not update `fuzz/Cargo.lock`. Use
`scripts/update-locks.sh` to update both files. Each lock file gets only the
crates it has, for example `scripts/update-locks.sh -p serde_json` or
`scripts/update-locks.sh serde_json`. A lock file that has none of them is not
updated. Each crate must be in at least one lock file, or the script fails.
Without crates, the script updates all crates in both files. The script
accepts only a few `cargo update` options; the comment at the top of the
script lists them.

## Fuzzing

The fuzz targets for the parsers are in `fuzz/fuzz_targets`. `checks.rs` and
`chunks.rs` in that folder are not targets: they hold code that several
targets share. `fuzz/` has its own lock file, see [Lock files](#lock-files).

If you change a parser, check that a fuzz target covers the change. If not,
add or update a target. A new target needs a `[[bin]]` entry in
`fuzz/Cargo.toml`.

Run a target with `cargo +nightly fuzz run <target>`. This needs `cargo-fuzz`.
A weekly workflow (`.github/workflows/fuzz.yml`) runs each target for 60
seconds. It runs `telnet_stream` a second time with an input that has lines
above the telnet line limit. It also runs most other targets a second time
with seed inputs, because a run with no inputs does not reach the checks for
parsed values. `scripts/fuzz-seeds.sh` writes the seed inputs into
`fuzz/corpus`, also for a local run. Its comment at the top gives the input
layout of the targets that need a special one.

If you add a check to a target, prove that the seed inputs reach it:

1. Put a temporary `panic!` at the place where the check has a value to
   test, for example inside the `if let` that gives the value.
2. Run the target with the seed inputs alone, in an empty folder:
    ```
    scripts/fuzz-seeds.sh <folder>
    cargo +nightly fuzz run <target> <folder>/<target> -- -runs=0
    ```
3. The run must fail at the `panic!`. If it passes, the check never gets a
   value: add a seed input to `scripts/fuzz-seeds.sh`, or fix the target, and
   run again.
4. Remove the `panic!`.

If you change the input layout of a target, change its seed inputs in
`scripts/fuzz-seeds.sh` and repeat the proof for one check of the target.

A target that is not in the list of `scripts/fuzz-seeds.sh` has no seed
inputs. For a new check in such a target, put the temporary `panic!` as in
step 1 and run the target for 60 seconds from an empty folder:
`cargo +nightly fuzz run <target> <empty folder> -- -max_total_time=60`.
The run must fail at the `panic!`. If it passes, add the target and a seed
input to the script. Remove the `panic!` after.

A new target is added to the list in `scripts/fuzz-seeds.sh` when it needs
seed inputs. See
[ADR 0026](docs/adr/0026-fuzz-targets-run-a-second-time-with-seed-inputs.md).

## Testing with real devices

If your change affects how the library talks to the device, test it with a
real receiver. In your PR, say which receiver model and firmware version you
tested with. A fix for a report-only receiver fault follows
[ADR 0022](docs/adr/0022-receiver-faults-need-evidence-public-reports-included.md)
instead.

A test result that users need goes into `docs/device-notes.md`
([ADR 0027](docs/adr/0027-the-readme-is-for-users-device-notes-have-their-own-file.md)).

A device test script sends each action itself when a command can do it, and
logs each command with its time. A person acts only where no command can do
it, and only on a cue from the script, because a person cannot time an
action to the second.

Before a manual test run or a device test run, tell the person who runs it
what to watch for and when. A longer manual run uses a guided script: the
script shows one step at a time and waits for the person before it goes on.

## Commit Messages

Format commit messages like this (based on
[A Note About Git Commit Messages](https://tbaggery.com/2008/04/19/a-note-about-git-commit-messages.html)):

```
Summarize change in 50 characters or less

Add more detail after the first line. Leave one blank line below the
summary and wrap all lines at 72 characters or less.

If the change fixes an issue, leave another blank line after the last
paragraph and write the issue in the format below.

Fix #42
```

Keep commits focused. Do not mix unrelated changes in one commit. Do not split
one change into many small commits.

## PR Feedback

Maintainers and community members review PRs. Community feedback is valued. At
least one maintainer reviews every PR before merge. The "Reviews" list in
[AGENTS.md](AGENTS.md#reviews) says what a review of Rust code checks.

Be clear and explicit in your feedback. Be patient with people who do not
understand your approach at first.

## Release

Maintainers release all crates together, with one version.

1. Set the new version in the root `Cargo.toml`: `[workspace.package] version`
   and the `version` of each `denon-marantz-*` entry in
   `[workspace.dependencies]`. Then update both lock files:
   `cargo update --workspace` and
   `cargo update --manifest-path fuzz/Cargo.toml -p denon-marantz-proto -p denon-marantz-discovery -p denon-marantz-heos-proto`.
   If `rust-version` changed since the last release, check that the line
   "Minimum supported Rust version" in the README of each crate has the new
   value.
2. In `CHANGELOG.md`, rename `## [Unreleased]` to `## [X.Y.Z] - YYYY-MM-DD`
   and add a new, empty `## [Unreleased]` section above it. At the end of the
   file, add the line `[X.Y.Z]: <repository>/releases/tag/vX.Y.Z` and point
   `[Unreleased]` to `<repository>/compare/vX.Y.Z...HEAD`.
3. Build the docs as docs.rs does. CI runs this check too (job `docsrs`). The
   local build needs the nightly toolchain:
    ```
    RUSTFLAGS= RUSTDOCFLAGS="--cfg docsrs" cargo +nightly doc --locked --workspace --no-deps --all-features
    ```
4. Merge these changes to `main` and wait until CI passes.
5. Create and push the tag `vX.Y.Z` on the commit on `main` that has these
   changes. CI must have passed for this commit, so tag the last commit of
   the push or merge. Push one tag at a time. GitHub cancels a waiting
   release run when a newer one starts to wait. If a tag run shows as
   canceled, run it again.

A pre-release uses a tag like `vX.Y.Z-beta.N`. The crate version must be
`X.Y.Z-beta.N` and `CHANGELOG.md` needs a `## [X.Y.Z-beta.N]` heading. The
GitHub release is then marked as a pre-release.

The release workflow checks that the tag is on `main`, that CI passed for
the tag commit, the versions and the changelog section, and builds the
crates with `cargo publish --dry-run`. Then it publishes the crates to
crates.io without a build (`--no-verify`), so that no build code runs while
the token is set. Then it attests the `.crate` files and creates the GitHub
release with the changelog section as text. A failed run can be run again.
It skips crates that are already on crates.io and a release that already
exists.

The workflow publishes with crates.io trusted publishing. crates.io allows it
only for a crate that exists, so the first release needs these steps:

1. Do steps 1 to 4 above.
2. Publish once by hand with a crates.io API token, from a clean checkout of
   that commit on `main`. Do not store the token with `cargo login`, so that
   no build code runs while the token is set. Run:
    ```
    cargo publish --dry-run --locked --workspace
    read -rs TOKEN
    CARGO_REGISTRY_TOKEN="$TOKEN" cargo publish --locked --workspace --no-verify
    unset TOKEN
    ```
   crates.io limits how many new crates one account can publish in a short
   time. If the publish stops there, wait, then publish each crate that is not
   published yet the same way, with `-p <crate>` in place of `--workspace`, in
   the order of the dependencies.
3. On crates.io, add a trusted publisher to each of the six crates: owner
   `henrikwidlund`, repository `rusty-denon-marantz`, workflow `release.yml`,
   environment `release`.
4. In the GitHub repository settings, create the environment `release` and
   allow only tags that match `v*` in its deployment branches and tags.
   crates.io checks only the repository, the workflow file and the
   environment, so without this rule a workflow on another branch can get a
   token.
5. Push the tag. The workflow skips the published crates, attests the
   `.crate` files and creates the GitHub release.

## Copyright notice

This template is based on https://github.com/dotnet/runtime/blob/main/CONTRIBUTING.md
