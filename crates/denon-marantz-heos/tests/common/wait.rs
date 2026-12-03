//! Waits in tests. The test helpers of `denon-marantz` include this file too.

use std::time::Duration;

/// The limit of waits for something that must come. It is long because a
/// loaded CI machine with coverage can be many times slower. A passing test
/// does not wait for it.
pub(crate) const WAIT_LIMIT: Duration = Duration::from_secs(15);

/// Waits until `condition` is true. Fails the test after [`WAIT_LIMIT`].
pub(crate) async fn wait_until(what: &str, mut condition: impl FnMut() -> bool) {
    let end = tokio::time::Instant::now() + WAIT_LIMIT;
    loop {
        if condition() {
            return;
        }
        assert!(
            tokio::time::Instant::now() < end,
            "timed out waiting for {what}"
        );
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
}
