# Architecture Decision Records

An **ADR** records _one_ architectural or engineering decision, its context, and its
consequences, so that the reason for the decision stays known after the people who made it have
left. When a reader later asks why the code works this way, the answer is in an ADR.

These are the project's **durable** decisions. They are outside `openspec/` on purpose: a change
is transient (it archives), a decision is not. The OpenSpec `spec-driven-with-adr` schema writes
and reviews them here. The design step of each change and its `adr` step follow the
`Supersedes:` links to find the decisions that are in force. See
[docs/workflow.md](../workflow.md) and [openspec/README.md](../../openspec/README.md).

## Conventions

- **Path & naming:** `docs/adr/NNNN-short-kebab-slug.md`, `NNNN` zero-padded, numbers only grow,
  never reused and never renamed after merge (they get linked).
- **One decision per record.** If it needs two decisions, it needs two ADRs.
- **Format:** title, a small status/date/supersedes header table, then Context / Decision /
  Consequences.
- **Immutable once accepted.** Do not change the decision of an accepted ADR — record a **new** ADR
  whose `Status` is "accepted, supersedes ADR-NNNN" and whose `Supersedes:` field names the prior
  one; leave the old file frozen. ADRs are history.
- **Partial supersede.** A new ADR can replace only some parts of an old one. Its `Supersedes:`
  field then names them, for example "ADR NNNN, only item 2". The rest of the old ADR stays in
  force. The new ADR's `Status` then is, for example, "accepted, supersedes part of ADR-NNNN".
- **Keep it short.** An ADR is short to write. If it needs a long text, it is probably a
  change, not an ADR.

## Index

| ADR                            | Title                                                               | Status   |
| ------------------------------ | ------------------------------------------------------------------- | -------- |
| [0001](0001-adopt-openspec.md) | Adopt OpenSpec (`spec-driven-with-adr`) as the spec-driven workflow | Accepted |
| [0002](0002-protocol-crates-have-no-io.md) | Protocol crates have no IO; the tokio crates do the IO | Accepted |
| [0003](0003-license-mit-only.md) | The crates are licensed MIT only | Accepted |
| [0004](0004-one-state-telnet-live-http-fills.md) | One state: telnet is the live source, HTTP fills what telnet does not report, the caller does not have to pick the way | Accepted |
| [0005](0005-ir-keys-over-telnet-instead-of-http.md) | While telnet is open, a function with no telnet command is sent as a remote key over telnet, not over HTTP | Accepted |
| [0006](0006-start-returns-after-one-http-read.md) | The start returns after one HTTP read and fills the rest in the background in a fixed order | Accepted |
| [0007](0007-telnet-pacing-defaults-are-safe-for-several-clients.md) | Telnet pacing defaults stay 50 ms between lines and 50 ms quiet; callers may lower them | Accepted |
| [0008](0008-telnet-waits-track-the-answer-to-each-query.md) | A telnet wait ends when each written query is answered, not at a marker query | Accepted |
| [0009](0009-signal-changes-are-found-by-hints-and-checks.md) | Signal changes that the receiver does not push are found by hints and a 5 s check, inside the library | Accepted |
| [0010](0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md) | `Deviceinfo.xml` and the spec generation decide what a receiver offers | Accepted |
| [0011](0011-absent-values-need-proof-and-the-caller-stores-them.md) | A value is marked absent only after proven silence, and the caller stores the set | Accepted |
| [0012](0012-only-proven-commands-and-read-only-probes.md) | Only commands and queries with proof are sent; probes send only read queries | Accepted; the place for the untested texts (the README) superseded by [0027](0027-the-readme-is-for-users-device-notes-have-their-own-file.md) |
| [0013](0013-no-work-around-without-proof-of-a-receiver-fault.md) | A receiver fault gets a work-around only with proof from a real receiver | Accepted; the proof rule and, for a report-only fault (ADR 0022), the consequences that need a log or a capture superseded by [0022](0022-receiver-faults-need-evidence-public-reports-included.md); the place for untested parts and suspected faults (the README) superseded by [0027](0027-the-readme-is-for-users-device-notes-have-their-own-file.md) |
| [0014](0014-commands-the-receiver-would-ignore-are-refused.md) | A command that the receiver would ignore is refused when the state shows why | Accepted |
| [0015](0015-setters-return-when-the-line-is-written.md) | Setters return when the command is written; they do not wait for an answer | Accepted |
| [0016](0016-all-tcp-goes-through-one-timed-helper.md) | Telnet and HEOS TCP connects, writes and closes go through one helper with time limits, and a stop closes gracefully | Accepted |
| [0017](0017-connections-come-back-by-themselves.md) | Telnet and HEOS connect again by themselves with growing waits; TCP keepalive finds a lost receiver | Accepted |
| [0018](0018-heos-is-an-optional-part-opened-in-the-background.md) | HEOS is its own crates and an optional feature; an Avr opens the player of its receiver in the background | Accepted |
| [0019](0019-a-typed-public-api.md) | The public API is typed: no raw strings for receiver values, unknown names kept, configs start from `Default` | Accepted |
| [0020](0020-low-allocations-with-maintained-parsers.md) | Low allocations, not zero: maintained parsers, no own parser for XML or HTTP | Accepted |
| [0021](0021-the-caller-stores-values-between-runs.md) | The caller stores what it learned about a receiver between runs; the library writes no files | Accepted |
| [0022](0022-receiver-faults-need-evidence-public-reports-included.md) | A receiver fault gets a work-around only with evidence, public reports included | Accepted, supersedes part of ADR-0013 |
| [0023](0023-releases-come-from-tags.md) | Releases come from tags on `main`; the changelog is part of each release | Accepted |
| [0024](0024-ci-jobs-and-test-waits-have-time-limits.md) | CI jobs and test waits have time limits | Accepted |
| [0025](0025-logs-use-spans-and-hide-personal-data.md) | Logs use a span per receiver and leave out personal data without `sensitive-logs` | Accepted |
| [0026](0026-fuzz-targets-run-a-second-time-with-seed-inputs.md) | Fuzz targets run a second time with seed inputs from a script | Accepted |
| [0027](0027-the-readme-is-for-users-device-notes-have-their-own-file.md) | The README is for users; the device notes have their own file | Accepted, supersedes part of ADR-0012 and ADR-0013; the place for the details of the behavior (the README) superseded by [0028](0028-usage-details-have-their-own-file.md) |
| [0028](0028-usage-details-have-their-own-file.md) | The usage details have their own file | Accepted, supersedes part of ADR-0027 |
