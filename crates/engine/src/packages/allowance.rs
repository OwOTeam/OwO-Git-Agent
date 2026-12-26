//! How much work one reading of a project may be, and how long it may take.
//!
//! A thread that takes a file apart cannot be stopped from outside. So it looks
//! at the clock itself, wherever it is. That way, a reading never goes on for
//! long after the page was closed, and nothing has to wait for it when the
//! program ends.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use owo_git_domain::packages::Budget;
use owo_git_domain::packages::budget::{MOST_KEPT, MOST_STEPS};

/// Usually, all files together take less than a second.
const FOR_FILES: Duration = Duration::from_millis(3500);
const FOR_LISTS: Duration = Duration::from_millis(1500);

const TOO_LITTLE: Duration = Duration::from_millis(5);

/// What is left for the rest of the files.
pub(super) struct Allowance {
    steps: usize,
    kept: usize,
    /// `None` in tests. They count steps, which are the same on every computer.
    time: Option<Duration>,
    /// Nobody waits for the result any more.
    stop: Arc<AtomicBool>,
}

impl Allowance {
    pub fn for_files(stop: &Arc<AtomicBool>) -> Self {
        Allowance::new(Some(FOR_FILES), stop)
    }

    pub fn for_lists(stop: &Arc<AtomicBool>) -> Self {
        Allowance::new(Some(FOR_LISTS), stop)
    }

    /// Enough for three files that need as much as a single one may. A normal
    /// one after them still gets its turn.
    pub fn new(time: Option<Duration>, stop: &Arc<AtomicBool>) -> Self {
        Allowance {
            steps: 3 * MOST_STEPS,
            kept: 3 * MOST_KEPT,
            time,
            stop: Arc::clone(stop),
        }
    }

    /// Whether there is no time left, or nobody waits any more.
    pub fn is_late(&self) -> bool {
        self.stop.load(Ordering::Relaxed) || self.time.is_some_and(|left| left < TOO_LITTLE)
    }

    /// Does one part of the work. A bad file must leave something for the
    /// others, so it gets two thirds of the time at most.
    pub fn spend<T>(&mut self, work: impl FnOnce(&Budget) -> T) -> T {
        let start = Instant::now();
        let until = self.time.map(|left| start + left * 2 / 3);
        let stop = Arc::clone(&self.stop);
        let is_late = move || {
            stop.load(Ordering::Relaxed) || until.is_some_and(|until| Instant::now() >= until)
        };
        let budget = Budget::new(self.steps.min(MOST_STEPS), is_late);
        let budget = budget.with_room_for(self.kept.min(MOST_KEPT));
        let result = work(&budget);
        self.steps -= budget.spent();
        self.kept -= budget.kept();
        if let Some(left) = &mut self.time {
            *left = left.saturating_sub(start.elapsed());
        }
        result
    }

    /// Steps, and bytes of all texts.
    #[cfg(test)]
    pub fn spent(&self) -> (usize, usize) {
        (3 * MOST_STEPS - self.steps, 3 * MOST_KEPT - self.kept)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_ends_when_nobody_waits_for_it() {
        let stop = Arc::new(AtomicBool::new(false));
        let mut left = Allowance::for_files(&stop);
        let steps = left.spend(|budget| {
            let work = budget.each(0..).inspect(|step| {
                // The page is closed in the middle of it.
                stop.store(*step == 50_000, Ordering::Relaxed);
                if *step >= 50_000 {
                    stop.store(true, Ordering::Relaxed);
                }
            });
            work.count()
        });
        assert!((50_000..70_000).contains(&steps), "{steps}");
        assert_eq!(left.spend(|budget| budget.each(0..5).count()), 0);
    }

    #[test]
    fn one_file_leaves_something_for_the_others() {
        let mut left = Allowance::new(None, &Arc::default());
        for _ in 0..2 {
            assert!(left.spend(|budget| !budget.spend(usize::MAX)));
        }
        assert_eq!(left.spend(|budget| budget.each(0..5).count()), 5);
        // No time is left, although nobody counted that many steps.
        let mut late = Allowance::new(Some(Duration::ZERO), &Arc::default());
        assert_eq!(late.spend(|budget| budget.each(0..5).count()), 0);
    }
}
