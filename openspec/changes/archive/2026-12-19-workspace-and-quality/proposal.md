# Proposal

## Why

A program picks the crates and features it needs, reacts to errors, and reads the logs when
something goes wrong. The rules for these were in the manifests, the CI workflows, the README,
the crate docs and the commit messages. This backfill records them as capabilities, measured at
`aad53f3`, so that a change to the crate layout, the error helpers or the logs is checked
against one place.

## What Changes

- Records the existing behavior; no code changes.
- `crate-layout-and-features`: the six crates and their roles, the protocol crates without IO,
  the shared crate without a stable API, the features and what they turn on, the feature sets
  that CI checks, the Rust version and platforms, the published packages without test data, the
  fuzz workspace with its own lock file, the lints and the dependency checks.
- `errors-and-config-checks`: the error types, the request of an error, `is_not_sent` and the
  other helpers, the HEOS error helpers, the named out-of-range values, the config checks before
  any request, the config rules, the configs that start from a default, and huge times that do
  not overflow.
- `logging`: `tracing` only, the `avr` and `heos` spans, message texts only with
  `sensitive-logs`, the warning for a silent receiver, the warning levels, and the connection
  texts that other tools read.

## Capabilities

### New Capabilities

- `crate-layout-and-features`: the crates, their features, the supported Rust versions and
  platforms, and the checks that keep them building.
- `errors-and-config-checks`: what the errors say and how settings are checked.
- `logging`: what the library logs, in which span, and what it hides.

### Modified Capabilities

None.

## Impact

- Protocols: none. The capabilities cover all crates of the workspace.
- Tools: cargo clippy with `clippy.toml`, cargo deny with `deny.toml`, cargo audit, cargo-fuzz
  (fuzz workspace only), the scripts in `scripts/`.
- Feature flags: all features of all crates.
- No new dependencies. No breaking change.
