# ADR 0020 — Low allocations, not zero: maintained parsers, no own parser for XML or HTTP

|                |                                                                         |
| -------------- | ----------------------------------------------------------------------- |
| **Status**     | Accepted                                                                |
| **Supersedes** | — (none)                                                                |
| **Date**       | 2026-12-19                                                              |
| **Deciders**   | rusty-denon maintainers                                                 |
| **Related**    | change `workspace-and-quality`; ADR 0002; commits `27f7bd6`, `af6b6e6`, `76f03b7`, `a136913`, `ac12805`; file `Cargo.toml` |

## Context

The workspace has a size-optimized `embedded` profile for small devices (`Cargo.toml`), and some
paths run for every line a receiver sends. A receiver can send many telnet lines per second (a
maintainer note of 2026-12-01: 20 to 40 lines per second while another client asked queries), and a
HEOS device sends progress events every few seconds while music plays (module doc of
`crates/denon-marantz-heos-proto/tests/allocations.rs`). The maintainers asked for low allocations
and good performance, but not at the cost of code that is hard to maintain. The maintainer
(2026-11-04): "i didn't say allocation free, i said low allocations. don't make the code difficult
to maintain to save bytes, not a good tradeoff".

The library also reads XML (`AppCommand` answers, `Deviceinfo.xml`, the web interface pages), HTTP
answers and HEOS JSON. These come from a device on the network and must be parsed safely.

The XML code uses quick-xml from the first XML commit (`27f7bd6`). Before that commit, an own
zero-allocation XML scanner was tried and replaced with quick-xml. The reason: the scanner was hard
to maintain, and an own XML parser is a security risk. The maintainer (2026-11-04): "xml can be a
security problem, so best not roll our own".

## Decision

**Low allocations, not zero.** The code avoids allocations where it costs no clarity, and keeps
maintained parsers where an own parser would be needed for zero.

**Maintained parsers.** XML goes through quick-xml, HTTP through hyper, and HEOS JSON through
serde_json. The library has no own parser for XML, HTTP or JSON. The line framing of telnet
and the HEOS CLI and the header lines of SSDP answers are simple and stay in the protocol
crates.

**Zero-allocation tests on the hot paths, loose bounds for XML.** Tests count allocations for the
telnet decoder and event parser, the command encoding, the tables, and the HEOS line and event path.
XML and pages get a loose upper bound per document, so that a large regression shows, but not each
single new allocation (doc of the test `xml_parsing_allocates_little`). Benchmarks cover the
decoders, the XML answers, the pages and the command lines (`a136913`, `ac12805`).

Alternatives considered:

- **Zero allocations everywhere, with own parsers.** Not chosen, for the reasons in Context: the
  own XML scanner was hard to maintain, and an own parser of device input is a security risk.
- **No allocation goals.** Not chosen, for the reasons in Context: the telnet and HEOS event
  paths run for every line.

## Consequences

**Positive**

- Parsers of device input have outside maintainers and security fixes.
- The hot paths have tests that fail on a new allocation (`af6b6e6`, `76f03b7`).

**Negative / costs**

- XML parsing allocates a little for each document.
- Dependency updates of quick-xml, hyper and serde_json must be followed.
- A loose bound can hide a small regression on the XML path.
