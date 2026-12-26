//! How much work it may be to read a file.
//!
//! These files come from other people, and nobody can foresee every way to make
//! one that takes hours or fills the memory. So there is one rule for all of
//! them: every loop over something from a file goes through `each`, every text
//! that is kept goes through `text` or `whole`, and both count. When the steps
//! are used up, all loops end, and whoever began the work says so.

use std::cell::Cell;

use super::Text;

/// Steps for one file, and once more for its list. A step is one entry that is
/// looked at, one comparison, or one byte that is read or kept. A lock file
/// with 10,000 packages needs about twenty million.
pub const MOST_STEPS: usize = 150_000_000;
/// Bytes that are kept of one file. The same lock file needs about 25 million
/// while it is taken apart.
pub const MOST_KEPT: usize = 120_000_000;
/// What a text takes in addition to its letters: how many share it, how long it
/// is, and where it is.
const FOR_EACH_TEXT: usize = 40;
/// Steps until somebody looks at the clock. That is well below a millisecond.
const UNTIL_LOOK: usize = 10_000;

pub struct Budget {
    steps: usize,
    // A `Cell` can be changed through a shared reference, so that loops inside
    // of each other can count in the same place. In Go, a plain pointer would do.
    left: Cell<usize>,
    kept: Cell<usize>,
    most_kept: usize,
    until_look: Cell<usize>,
    is_late: Box<dyn Fn() -> bool + Send>,
}

impl Default for Budget {
    fn default() -> Self {
        Budget::new(MOST_STEPS, || false)
    }
}

impl Budget {
    /// `is_late` says whether the time is over, or whether nobody waits for the
    /// result any more.
    pub fn new(steps: usize, is_late: impl Fn() -> bool + Send + 'static) -> Self {
        Budget {
            steps,
            left: Cell::new(steps),
            kept: Cell::new(0),
            most_kept: MOST_KEPT,
            until_look: Cell::new(0),
            is_late: Box::new(is_late),
        }
    }

    /// If less than usual may be kept.
    pub fn with_room_for(mut self, bytes: usize) -> Self {
        self.most_kept = bytes;
        self
    }

    /// `false` if the steps are used up. From then on, it is always `false`.
    pub fn spend(&self, steps: usize) -> bool {
        let left = self.left.get();
        if left <= steps {
            self.left.set(0);
            return false;
        }
        self.left.set(left - steps);
        match self.until_look.get().checked_sub(steps) {
            Some(rest) => self.until_look.set(rest),
            None if (self.is_late)() => {
                self.left.set(0);
                return false;
            }
            None => self.until_look.set(UNTIL_LOOK),
        }
        true
    }

    /// For every loop over something from a file. Ends when the steps are used
    /// up, so after that no loop does anything any more.
    pub fn each<T>(&self, items: impl IntoIterator<Item = T>) -> impl Iterator<Item = T> {
        items.into_iter().take_while(|_| self.spend(1))
    }

    /// A text to be shown.
    pub fn text(&self, from: &str) -> Text {
        self.keep(Text::cut(from))
    }

    /// A text to be compared.
    pub fn whole(&self, from: &str) -> Text {
        if self.has_room_for(from.len()) {
            self.keep(Text::whole(from))
        } else {
            Text::default()
        }
    }

    /// For texts that are made elsewhere, and for entries that can be there by
    /// the hundred thousand.
    pub fn keeps(&self, bytes: usize) {
        if self.has_room_for(bytes) {
            self.kept.set(self.kept.get() + bytes);
        }
    }

    fn keep(&self, text: Text) -> Text {
        self.spend(text.len());
        self.keeps(text.len() + FOR_EACH_TEXT);
        if self.is_over() {
            Text::default()
        } else {
            text
        }
    }

    fn has_room_for(&self, length: usize) -> bool {
        let fits = self.kept.get() + length <= self.most_kept && !self.is_over();
        if !fits {
            self.left.set(0);
        }
        fits
    }

    /// Whether something is missing in what came out.
    pub fn is_over(&self) -> bool {
        self.left.get() == 0
    }

    pub fn spent(&self) -> usize {
        self.steps - self.left.get()
    }

    pub fn kept(&self) -> usize {
        self.kept.get()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use super::*;

    #[test]
    fn every_loop_ends_when_the_steps_are_used_up() {
        let budget = Budget::new(1000, || false);
        let mut seen = 0;
        for _ in budget.each(0..100) {
            seen += budget.each(0..100).count();
        }
        assert!(seen < 1000 && budget.is_over());
        assert_eq!((budget.each(0..5).count(), budget.spent()), (0, 1000));
        assert_eq!(budget.text("a"), "");
        assert!(!budget.spend(0));
    }

    #[test]
    fn what_is_kept_has_a_limit_of_its_own() {
        let budget = Budget::default();
        let long = "x".repeat(MOST_KEPT / 4);
        let texts = (0..10).filter(|_| budget.whole(&long).len() == long.len());
        assert_eq!(texts.count(), 3);
        assert!(budget.is_over() && budget.kept() <= MOST_KEPT);
    }

    #[test]
    fn looks_at_the_clock_now_and_then() {
        let looks = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&looks);
        // The time is over when somebody looks for the third time.
        let budget = Budget::new(1_000_000, move || {
            counter.fetch_add(1, Ordering::Relaxed) == 2
        });
        let steps = budget.each(0..1_000_000).count();
        assert!((UNTIL_LOOK..3 * UNTIL_LOOK).contains(&steps), "{steps}");
        assert_eq!(looks.load(Ordering::Relaxed), 3);
        assert!(budget.is_over());
    }
}
