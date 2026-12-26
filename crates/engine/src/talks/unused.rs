//! What was read of conversations stays in memory, so that only what is new has
//! to be read. Whoever looks at many projects would have all of them in there in
//! the end. So whatever nobody wanted for days is forgotten.
//!
//! Nothing is lost: the files stay where they are, and the next one who asks
//! reads them again from the beginning.

use std::time::Duration;

use super::{Library, Read};

impl Library {
    /// Returns how many files these were.
    pub fn forget_unused(&self, after: Duration) -> usize {
        let mut known = self.lock();
        let before = known.len();
        known.retain(|_, known| known.used.elapsed() < after);
        let conversations = before - known.len();
        drop(known);
        // One that is open all day but does not grow needs no reader. Its board
        // stays as it is, see `Known`.
        self.read.forget_unused(after);
        conversations.max(self.logs.forget_unused(after))
    }
}

impl Read {
    fn forget_unused(&self, after: Duration) {
        self.claude.forget_unused(after);
        self.codex.forget_unused(after);
    }
}
