//! Panics in the tasks of a fake. The test helpers of `denon-marantz` include
//! this file too.

use std::panic::{AssertUnwindSafe, catch_unwind, resume_unwind};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

/// Counts the tasks of a fake that panicked. A panic in a task ends only that
/// task, so the fake panics when it is dropped after one. A panic after the
/// fake is dropped is not checked.
#[derive(Default)]
pub(crate) struct TaskPanics(AtomicUsize);

impl TaskPanics {
    /// Runs `task` as a tokio task and counts it if it panics.
    pub(crate) fn spawn(self: &Arc<Self>, task: impl Future<Output = ()> + Send + 'static) {
        let panics = self.clone();
        tokio::spawn(async move {
            let mut task = std::pin::pin!(task);
            std::future::poll_fn(|context| {
                catch_unwind(AssertUnwindSafe(|| task.as_mut().poll(context))).unwrap_or_else(
                    |panic| {
                        // Counted in the poll that panicked: on a
                        // current-thread runtime, no other task runs before
                        // the count.
                        panics.0.fetch_add(1, Ordering::SeqCst);
                        resume_unwind(panic)
                    },
                )
            })
            .await;
        });
    }

    /// Panics if a task panicked.
    pub(crate) fn check(&self) {
        let count = self.0.load(Ordering::SeqCst);
        assert!(
            count == 0 || std::thread::panicking(),
            "{count} task(s) of the fake panicked"
        );
    }
}

/// True if `panic` is the panic of [`TaskPanics::check`].
pub(crate) fn is_task_panic(panic: &(dyn std::any::Any + Send)) -> bool {
    panic
        .downcast_ref::<String>()
        .is_some_and(|message| message.ends_with("task(s) of the fake panicked"))
}
