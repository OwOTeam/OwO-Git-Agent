//! Time in which this program was awake and at work.

use std::time::{Duration, Instant};

/// Whoever counts looks at the clock much more often.
const STEP: Duration = Duration::from_secs(5);

/// Counts in small steps. A night in which the computer sleeps is one step, and
/// so is the time in which this program is halted. The clock of the system does
/// not matter: it can be put forward.
pub(super) struct Awake {
    last: Instant,
    sum: Duration,
}

impl Awake {
    pub(super) fn since(now: Instant) -> Self {
        Awake {
            last: now,
            sum: Duration::ZERO,
        }
    }

    /// What has passed since the last look does not count.
    pub(super) fn skip(&mut self, now: Instant) {
        self.last = now;
    }

    pub(super) fn at(&mut self, now: Instant) -> Duration {
        self.sum += now.saturating_duration_since(self.last).min(STEP);
        self.last = now;
        self.sum
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_night_does_not_count() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut awake = Awake::since(start);
        assert_eq!(awake.at(after(1)), Duration::from_secs(1));
        assert_eq!(awake.at(after(3)), Duration::from_secs(3));
        assert_eq!(awake.at(after(8 * 3600)), Duration::from_secs(8));
        assert_eq!(awake.at(after(8 * 3600 + 1)), Duration::from_secs(9));
        awake.skip(after(8 * 3600 + 3));
        assert_eq!(awake.at(after(8 * 3600 + 4)), Duration::from_secs(10));
    }
}
