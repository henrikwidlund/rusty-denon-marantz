# ADR 0024 — CI jobs and test waits have time limits

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted                                                                 |
| **Supersedes** | — (none)                                                                 |
| **Date**       | 2026-12-21                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | commits `6e988b6`, `5bc51fc`, `f744d54`, `66842fb`; files `.github/workflows/ci.yml`, `.github/workflows/fuzz.yml`, `.github/workflows/openspec-version.yml`, `crates/denon-marantz-heos/tests/common/wait.rs`, `CONTRIBUTING.md` ("Suggested Workflow", steps 5 and 6) |

## Context

The library has background tasks, connections with time limits, and tests against fake receivers
and fake HEOS devices. A fault in a time limit of the client can make a test wait forever. A
GitHub Actions job without a limit then runs until the default of 6 hours (`6e988b6`).

## Decision

**Each job of `ci.yml` has a time limit:** 30 minutes, 45 for coverage (`6e988b6`, `f744d54`), 10
for OpenSpec (`66842fb`). The job of `openspec-version.yml` has 10 minutes (`66842fb`), and the
weekly fuzz run (`fuzz.yml`) 60 minutes. `CONTRIBUTING.md` names the limits of `ci.yml` and
`fuzz.yml`. `audit.yml`, `sonarqube.yml` and `release.yml` have no limit.

**A test that waits for something that must come uses `wait_until` and `WAIT_LIMIT`** (15 s)
from one file, `crates/denon-marantz-heos/tests/common/wait.rs`, which the test helpers of both
client crates load (`5bc51fc`). Each wait names what it waits for, and the test fails at the
limit. A passing test does not wait for the limit (doc of `WAIT_LIMIT`).

Reason for the job limits: a test or a step that hangs fails the job at the limit, not at the
default of 6 hours (`6e988b6`, `f744d54`, comments in `ci.yml`). The values 30 and 45 were a choice
of 2026-12-03: "Same value as ratv. Slowest past job 7 min, whole run max 12 min. Simple, one rule."
Separate limits of 30 minutes for small jobs and 60 for builds were rejected. Reason
(reconstructed) for 10 minutes for the OpenSpec jobs: they only run the OpenSpec CLI and need much
less time.

Reason for the workflows without a limit: the maintainer said on 2026-12-09 that `audit.yml` and
`sonarqube.yml` are "fine as is". On 2026-12-21 the maintainer chose to leave `release.yml` as it
is: it runs only on a tag, which a maintainer pushes by hand.

Reason for one `WAIT_LIMIT` in one file: a choice of 2026-12-03 ("Small, easy to keep"). A guard
test that finds waits without the limit was rejected as "Stops regressions, but big", and two
copies of the helpers were rejected. The limit is long because a loaded CI machine with coverage
can be many times slower (doc of `WAIT_LIMIT`).

## Consequences

- A test that hangs in `wait_until` fails at `WAIT_LIMIT` and names what it waited for. Any other
  hang fails at the job limit.
- A new job in `ci.yml` needs a time limit, and a new test wait uses `WAIT_LIMIT`, through
  `wait_until` or `timeout(WAIT_LIMIT, ..)`. No check enforces either; reviews do.
- A test that is slower than `WAIT_LIMIT` on a loaded machine fails; the limit is raised in one
  place.
