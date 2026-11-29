//! Time sums that do not overflow.

use std::time::Duration;

use tokio::time::Instant;

/// A time far enough away to stand for no limit, in seconds: about 30 years.
const FAR_FUTURE_SECS: u64 = 30 * 365 * 24 * 60 * 60;

/// The time `wait` after `base`. A wait too large for the clock gives the
/// time about 30 years after `base`: no limit.
pub(crate) fn after(base: Instant, wait: Duration) -> Instant {
    base.checked_add(wait)
        .unwrap_or_else(|| base + Duration::from_secs(FAR_FUTURE_SECS))
}

/// The time `wait` from now. See [`after`].
#[cfg(feature = "http")]
pub(crate) fn from_now(wait: Duration) -> Instant {
    after(Instant::now(), wait)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_wait_that_fits_is_added() {
        let base = Instant::now();
        let wait = Duration::from_millis(1500);
        assert_eq!(after(base, wait), base + wait);
    }

    #[test]
    fn a_huge_wait_gives_the_far_future() {
        let base = Instant::now();
        let far = base + Duration::from_secs(FAR_FUTURE_SECS);
        assert_eq!(after(base, Duration::MAX), far);
        assert_eq!(
            after(after(base, Duration::MAX), Duration::MAX),
            far + Duration::from_secs(FAR_FUTURE_SECS)
        );
    }
}
