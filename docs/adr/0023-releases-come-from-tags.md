# ADR 0023 — Releases come from tags on `main`; the changelog is part of each release

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-21                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | commits `1c1f6f2`, `f3497b3`, `9812867`, `a2bb7a6`; files `.github/workflows/release.yml`, `CHANGELOG.md`, `CONTRIBUTING.md` ("Release") |

## Context

The crates are not on crates.io yet (README "Install"). A version that is published on crates.io
cannot be changed or deleted. A build runs code of the dependencies: build scripts and proc
macros (`f3497b3`).

## Decision

**A release comes from a tag `vX.Y.Z` on a commit on `main`.** The release workflow
(`release.yml`, `1c1f6f2`, `a2bb7a6`) checks, before it publishes:

- that the tag is on `main`,
- that CI passed for the tag commit,
- that every crate has the tag version and `CHANGELOG.md` has the section of that version.

A job without the registry token builds the crates with `cargo publish --dry-run`. The publish job
runs `cargo publish --no-verify`, so no build code runs while the token is set (`f3497b3`). The
workflow uses crates.io trusted publishing, attests the `.crate` files and creates the GitHub
release with the changelog section as its text. All crates are released together with one version
(CONTRIBUTING.md "Release").

**The changelog is kept with the code.** `CHANGELOG.md` follows Keep a Changelog, and every change
that users notice gets an entry in the same commit (`openspec/config.yaml`). Each published crate
has a README of its own: the README of `denon-marantz` is the user guide, and the others are short.

Reason for the check in the workflow that the tag is on `main`: a choice of 2026-12-02 ("Git check
in workflow"): the "Rule lives in code and gets reviewed". A rule in the settings of the release
environment only was rejected.

Reason for `--no-verify`: a choice of 2026-12-02: "Token not exposed to build code". Keeping the
build in the publish was rejected. The first publish, by hand, also runs a dry run first and then
publishes with `--no-verify` (a choice of 2026-12-03, CONTRIBUTING.md "Release").

Reason for the CI check: without it, a tag on a commit whose CI failed or did not finish would
still publish (a choice of 2026-12-08: "Tag on commit with red or unfinished CI still publish to
crates.io"). Watching CI by hand before the tag was rejected.

Reason for the changelog and the crate READMEs: a choice of 2026-11-25 ("CHANGELOG.md + 4 short
READMEs. Pro: right crates.io pages."). Adding them later, at the first publish, was rejected as
easy to forget.

## Consequences

- A tag on a commit that is not on `main`, or whose CI did not pass, publishes nothing.
- A release needs the version bump and the changelog section merged to `main` first, and CI must
  pass for that commit.
- No build code of a dependency sees the registry token.
- The first release is published by hand, because crates.io allows trusted publishing only for a
  crate that exists (CONTRIBUTING.md "Release").
