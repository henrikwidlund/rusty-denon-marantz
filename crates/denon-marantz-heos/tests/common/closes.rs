//! How the client of a fake closed its connections. The test helpers of
//! `denon-marantz` include this file too.

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::time::Duration;

use tokio::io::{AsyncWrite, AsyncWriteExt};

use super::tasks::TaskPanics;
use super::wait_until;

/// How the client closed the connections. A fake panics when it is dropped
/// after a close that was not graceful, unless the test allows it. Closes
/// that end after the fake is dropped are not checked; a test waits for them
/// with [`ClientCloses::assert_closes`] to check them.
#[derive(Default)]
pub(crate) struct ClientCloses {
    graceful: AtomicUsize,
    plain: AtomicUsize,
    plain_allowed: AtomicBool,
}

impl ClientCloses {
    /// Counts a close by the client, see [`client_waits_for_close`].
    pub(crate) fn add(&self, graceful: bool) {
        let count = if graceful {
            &self.graceful
        } else {
            &self.plain
        };
        count.fetch_add(1, Ordering::SeqCst);
    }

    /// Connections that the client closed gracefully.
    pub(crate) fn graceful(&self) -> usize {
        self.graceful.load(Ordering::SeqCst)
    }

    /// Lets the client close connections without a graceful close.
    pub(crate) fn allow_plain(&self) {
        self.plain_allowed.store(true, Ordering::SeqCst);
    }

    /// Panics if a close was not graceful and the test does not allow it.
    pub(crate) fn check(&self) {
        let plain = self.plain.load(Ordering::SeqCst);
        let allowed = self.plain_allowed.load(Ordering::SeqCst) || std::thread::panicking();
        assert!(
            plain == 0 || allowed,
            "the client closed {plain} connection(s) without a graceful close"
        );
    }

    /// Waits until the client has closed `count` connections. Fails if one
    /// of the closes counted by then was not graceful, or if more than
    /// `count` are counted by then. Fails the test after
    /// [`WAIT_LIMIT`](super::WAIT_LIMIT), or at once when a task in `panics`
    /// panicked: the close of that task is never counted.
    pub(crate) async fn assert_closes(&self, count: usize, panics: &TaskPanics) {
        let plain = || self.plain.load(Ordering::SeqCst);
        wait_until("the client to close", || {
            panics.check();
            self.graceful() + plain() >= count
        })
        .await;
        assert_eq!(
            (self.graceful(), plain()),
            (count, 0),
            "graceful and plain closes"
        );
    }
}

/// True if `panic` is the panic of [`ClientCloses::check`].
pub(crate) fn is_plain_close_panic(panic: &(dyn std::any::Any + Send)) -> bool {
    panic
        .downcast_ref::<String>()
        .is_some_and(|message| message.ends_with("connection(s) without a graceful close"))
}

/// True if the client keeps reading after the end of its stream, as a
/// graceful close does. The fake writes `filler` three times, 50 ms apart. A
/// socket that the client closes answers the next write with a reset, so a
/// later write fails. A close in the last 50 ms is not seen.
pub(crate) async fn client_waits_for_close(
    write: &mut (impl AsyncWrite + Unpin),
    filler: &[u8],
) -> bool {
    for _ in 0..2 {
        if write.write_all(filler).await.is_err() {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    write.write_all(filler).await.is_ok()
}

/// How long a fake that closes a connection waits for the client to close.
pub(crate) const DRAIN_WAIT: Duration = Duration::from_secs(1);
