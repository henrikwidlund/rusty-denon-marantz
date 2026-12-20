# Design

## Context

Current State Analysis at `be5236b`:

- `Telnet::connect` (`crates/denon-marantz/src/telnet.rs:865`) returns `Ok(false)` at once when the
  task runs (`telnet.rs:871-874`). `Avr::telnet_connect` (`crates/denon-marantz/src/avr.rs:2257`)
  maps that to `Ok(())`. Its rustdoc says that it does nothing while the task runs, also while it
  connects again.
- `Worker::run` (`telnet.rs:2311`) calls `Worker::reconnect` (`telnet.rs:2375`) after each lost
  connection. `reconnect` keeps its wait in a local variable (`telnet.rs:2380`): it sleeps
  `reconnect_min`, tries `open`, and doubles the wait after each failed try up to `reconnect_max`
  (`telnet.rs:2396`). Only a stop (`until_stopped`) ends the sleep.
- The rustdoc of `reconnect` (`telnet.rs:2367-2370`) gives the reason for the first wait: an older
  receiver allows one telnet connection and needs a moment to free it.
- The fake receiver tests of reconnects are in `crates/denon-marantz/tests/telnet.rs`, for example
  `the_connection_is_opened_again_after_it_is_lost` (`tests/telnet.rs:572`). The test config has
  `reconnect_min` 50 ms and `reconnect_max` 100 ms (`tests/common/mod.rs:111-112`).

## Goals / Non-Goals

**Goals:**

- A program can make the task try again at once, for example when a remote wakes from standby.

**Non-Goals:**

- The connect of the start: when the start cannot open telnet, no task runs, and
  `telnet_connect` opens the connection itself, as today.
- HEOS: `Avr::heos_connect` and the HEOS client keep their own reconnect waits.
- A shorter wait than `reconnect_min` after a lost connection.

## Decisions

**`telnet_connect` ends the wait; no new method.** One call covers both cases of a program that
wants telnet now: no task (it opens the connection) and a task that waits (it ends the wait).
Alternative: a new sync `Avr::telnet_retry()`. Rejected: a second method for the same intent, and
a caller would have to know which one applies.

**`Telnet` and the worker share an `Arc<Retry>`: an `AtomicBool` and a `tokio::sync::Notify`.**
`Telnet::connect` sets the flag and calls `notify_waiters` when the task runs. Only two points
clear the flag: `run`, just before it sets the status to `Disconnected`, so a call while connected
does not count and a call that sees the new status does; and `reconnect`, just before each try,
because the try serves every call before it. Everywhere else the flag is only read. Each turn
creates the `Notified` future first, then reads the flag: a call during the last try ends this
wait at the floor. Otherwise the sleep runs against the future; tokio guarantees that it gets the
wake from `notify_waiters` from its creation on, so no call between the read and the sleep is
missed. Alternative: clear the flag where it is read. Rejected: it loses a call between the loss
and the start of `reconnect`, and counts a call during the floor sleep twice; two fixed clear
points at the state changes avoid both.
Alternative: lose a call during a try. Rejected (maintainers): on a wake a try often runs while the
network comes up; if it fails, the wait doubles up to 30 s and the program cannot tell, because
`telnet_connect` returns `Ok(())` in both cases. The floor already stops a tight loop.

**The wait ends at the later of the call and `reconnect_min` after the loss or the last try.** Each
turn of the `reconnect` loop notes the time it starts, which is the loss or the end of the last try.
The wait is a `select!` of the sleep and of the notification followed by a sleep until that time
plus `reconnect_min`. So no wait ends before `reconnect_min` after the loss or the last try, a later
wait ends at once, and calls in a loop make at most one try per `reconnect_min`. Alternative: note
the time once per `reconnect` call. Rejected: after that time each call ends the wait at once, so
calls in a loop make a try each, and a closed port answers at once. Alternative: never end the first
wait of a `reconnect` call. Rejected: the telnet-stable-after change makes the first wait longer
after a short connection, and the call must still end it.

**The backoff goes on.** The wait variable doubles after a failed try as today, also when the call
ended the wait.

**`Avr::start` ends the wait too.** It calls `Telnet::connect` like `telnet_connect`
(`crates/denon-marantz/src/avr/start.rs:643`) and gets `TelnetStart::AlreadyRunning`. A start
wants telnet now, so the same rule fits; the rustdoc of `TelnetStart::AlreadyRunning` says so.

Public API: no signature changes. Feature `telnet`. Not a breaking change; the rustdoc of
`Avr::telnet_connect` says that a call ends the wait.

```rust
// The remote wakes and telnet is not connected.
if !avr.is_telnet_connected() {
    avr.telnet_connect().await?; // Ends the wait; the task tries at once.
}
```

Bounds: none new. One try per call at most, and only during a wait or a try.

## Risks / Trade-offs

The change touches the telnet connection and its task lifecycle (a risky surface).

- [A program calls in a loop and loads the receiver] → No wait ends before `reconnect_min` after
  the loss or the last try, and a call during a try ends only the wait after it, at the same
  floor.
- [An older receiver gets a try before it freed its one connection] → No wait ends before
  `reconnect_min` after the loss.
- [A stop and a call come at the same time] → `until_stopped` still wraps the wait and the open,
  so a stop ends the task as today.
- [A call while a stopped task is replaced] → `Telnet::connect` notifies only when the task runs;
  otherwise it starts a new task as today.

No parser changes, so no fuzz target changes.

## Migration Plan

Verification target: tests with the fake telnet port in `crates/denon-marantz/tests/telnet.rs`
(feature `telnet`), with the full CI check set (all feature sets). Manual test with a real
receiver: not needed; the change adds no line or request.
