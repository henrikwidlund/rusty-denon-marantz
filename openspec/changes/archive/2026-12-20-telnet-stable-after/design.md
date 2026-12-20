# Design

## Context

Current State Analysis at `be5236b`, with the change telnet-connect-ends-reconnect-wait applied
first:

- `TelnetConfig` (`crates/denon-marantz/src/telnet.rs:72`) has 15 fields; it is
  `#[non_exhaustive]` and `Copy`. `reconnect_min` (0.5 s) and `reconnect_max` (30 s) set the waits
  (`telnet.rs:91-93`, defaults `telnet.rs:206-207`). `TelnetConfig::check` (`telnet.rs:229`)
  refuses a zero `reconnect_min` and `reconnect_min` above `reconnect_max`.
- `Worker::run` (`telnet.rs:2311`) calls `Worker::reconnect` after each lost connection. `reconnect`
  (`telnet.rs:2375`) starts its local wait at `reconnect_min` on every call (`telnet.rs:2380`), so
  a connection of any length resets the wait.
- The README notes that a network restart of the receiver accepts and resets connections for a few
  seconds, and that the library tries again every `reconnect_min` until it stays connected
  (`crates/denon-marantz/README.md:845-848`).
- `run` already keeps a count across connections (`silent_ends`, `telnet.rs:2321`), so state that
  lives over several connections has a place there.

## Goals / Non-Goals

**Goals:**

- A program can make the wait grow over connections that the receiver ends at once.

**Non-Goals:**

- A change of the default behavior: the default keeps every wait at `reconnect_min` after a lost
  connection.
- HEOS: the HEOS client keeps its own reconnect waits.
- A count of short connections in the log or a new warning: the debug log already logs each lost
  connection.

## Decisions

**A time, not a check for data.** A connection counts as stable when it lasted `stable_after`.
Alternative: count it as stable once the receiver sent a line. Rejected: a receiver that sends a
line and then closes would still reset the wait, and a time is easy to state and to test.

**Default zero.** Zero keeps today's behavior: the maintainers chose opt-in, so a program that does not
set the field sees no change, also not after a network restart of the receiver (see Context).

**`run` keeps the wait across connections.** `reconnect` takes the wait to start with and returns
the stream with the wait it used before the successful try. `run` notes when each connection
opened. After a lost connection it starts the next `reconnect` at `reconnect_min` if the
connection lasted at least `stable_after` or had no wait before it (the first connection), and
otherwise at twice the used wait, up to `reconnect_max`. A stop ends `run` as today and needs no
rule. The `reconnect_min` floor of the telnet-connect-ends-reconnect-wait change is measured at
the start of each turn of the `reconnect` loop (the loss or the end of the last try).

**No check rule for the field.** Every value is valid: zero is the default, and a value above
`reconnect_max` only means that more connections count as short.

Public API, feature `telnet`:

```rust
#[non_exhaustive]
pub struct TelnetConfig {
    // ...
    /// Time that a connection must last so that the wait before the next
    /// try starts again at `reconnect_min`. Zero by default.
    pub stable_after: Duration,
}

let mut telnet = TelnetConfig::default();
telnet.stable_after = Duration::from_secs(10);
```

Not a breaking change: a new field of a `#[non_exhaustive]` struct with a default.

Bounds: no new bound. The waits stay between `reconnect_min` and `reconnect_max`.

## Risks / Trade-offs

The change touches the telnet connection and its reconnect waits (a risky surface).

- [A program sets a long `stable_after` and the task connects late after a network restart] →
  The wait is at most `reconnect_max`, the default is zero, and the rustdoc names the trade-off.
- [A wrong time base counts a long connection as short] → The open time is taken with
  `Instant::now()` when the connection opens, and compared when it ends; both are monotonic.
- [A wait that `telnet_connect` ended counts as the used wait] → The used wait is the value of the
  wait variable, not the time that passed, so the backoff goes on as the other change wants.

No parser changes, so no fuzz target changes.

## Migration Plan

Verification target: tests with the fake telnet port in `crates/denon-marantz/tests/telnet.rs`
(feature `telnet`), with the full CI check set (all feature sets). Manual test with a real
receiver: not needed; the change adds no line or request.
