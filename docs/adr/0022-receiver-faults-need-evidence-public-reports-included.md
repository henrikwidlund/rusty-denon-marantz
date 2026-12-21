# ADR 0022 — A receiver fault gets a work-around only with evidence, public reports included

|                |                                                                          |
| -------------- | ------------------------------------------------------------------------ |
| **Status**     | Accepted, supersedes part of ADR-0013                                    |
| **Supersedes** | [ADR 0013](0013-no-work-around-without-proof-of-a-receiver-fault.md), only the proof rule of its Decision (a log or a capture from a real receiver) and, for a report-only fault, its consequences that need a log or a capture |
| **Date**       | 2026-12-21                                                               |
| **Deciders**   | rusty-denon maintainers                                                  |
| **Related**    | [ADR 0008](0008-telnet-waits-track-the-answer-to-each-query.md), [ADR 0010](0010-deviceinfo-and-the-spec-generation-decide-what-a-receiver-offers.md), [ADR 0012](0012-only-proven-commands-and-read-only-probes.md), [ADR 0013](0013-no-work-around-without-proof-of-a-receiver-fault.md); files `CONTRIBUTING.md` ("Testing with real devices"), `README.md` ("Tested", "Not tested") |

## Context

ADR 0013 adds a work-around for a receiver fault only with a log or a capture from a real receiver.
The library was tested on one Denon receiver, and no Marantz receiver was available (README
"Tested" and "Not tested"). A fault of another model reaches the project from its users: as logs
or captures that a user sends, or as a public report without logs, for example an issue of this
project or of another project.

Under ADR 0013, a fault that only a public report shows stays open, also when a small fallback
would handle it and could not make the result worse on other receivers.

## Decision

The library changes or corrects what it sends to or reads from a receiver, to handle a receiver
fault, only when evidence shows the fault. Evidence is one of:

- data from a real receiver: from a maintainer's test receiver, or logs or captures that a user
  sent, also in a report or an issue;
- a public report without logs or captures (for example an issue of this project or of another
  project) that names the model and what the receiver did.

A fault that comes only from reading the code or from a review, with no evidence, is documented,
not coded (ADR 0013). A work-around that sends a new command or query text still needs proof for
that text (ADR 0012). The rules of ADR 0010 (what the device information and the spec generation
decide) and the rare cases of the telnet answer tracking in ADR 0008 still change only with data
from a real receiver.

A report-only fault is a fault known only from a public report, or from logs or captures of a user
when no receiver that shows the fault can be tested. It is handled only with a small fallback that
cannot make the result worse on a receiver that does not show the fault. The test on a real
receiver is optional, and the pull request names the report or the logs instead.

Except for a report-only fault, a fault known from data from a real receiver is tested on a real
receiver that shows it, a maintainer's receiver or the user's, before it is handled. The pull
request names that model and its firmware version.

For every fault, the commit or the code comment names the report or the logs, or the model and
firmware where the fault was seen, when it is known.

This does not cover safety: nothing that a receiver sends may make the library panic or grow memory
without a limit (`openspec/config.yaml`, project context).

Reason: the maintainer chose on 2026-12-20, for the Apple TV library ratv, that a public report from
real devices counts when the fix is a small fallback that cannot hurt. On 2026-12-21 the maintainer
added user logs and the issues of ratv as evidence, and chose three more points for ratv: the test
runs on any real device that shows the fault, also the user's; a report with logs or captures counts
as data from a real device; and such a report is handled like a public report when no device that
shows the fault can be tested. The same day the maintainer chose these terms for this library ("One
rule across repos"), and chose that the rules of ADR 0010 and ADR 0008 stay as they are. This ADR
says "receiver" where ratv says "device".

Alternatives considered:

- **Keep ADR 0013 as it is: only a log or a capture counts.** Rejected: the maintainer chose one
  rule across repos (see the reason above). Rejected (reconstructed), also: a known fault that the
  maintainers' receiver does not show, and that a user reports without logs, would stay open (ADR
  0013, Consequences).

## Consequences

- Each work-around names the report or the logs, or the model and firmware where the fault was
  seen, when that is known, so that it can be checked again later.
- A report-only fault does not wait for a test on a real receiver, and such a test is not open
  work.
- A fallback for a report-only fault is small and cannot make the result worse. A larger change
  needs data from a real receiver and a test on a receiver that shows the fault.
- The changes that ADR 0013 declined stay declined until evidence shows the fault.
