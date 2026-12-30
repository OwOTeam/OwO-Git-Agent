//! What is only kept so that it need not be read again, and when it goes.
//! Everything in here can be read or worked out again from files that are still
//! there. Whatever cannot, such as the steps of a hook or the cards for "Undo",
//! has rules of its own and stays.

use std::sync::Arc;
use std::time::Duration;

use super::Workspace;

const LOOK: Duration = Duration::from_secs(60);
/// Somebody who comes back after a weekend waits a little longer once. The files
/// of a large project have more than a gigabyte.
const UNUSED: Duration = Duration::from_secs(3 * 86_400);

impl Workspace {
    /// Runs until the program ends.
    pub async fn forget_regularly(self: Arc<Self>) {
        loop {
            tokio::time::sleep(LOOK).await;
            self.forget_unused(UNUSED);
        }
    }

    /// Forgets the desks that nobody looks at any more, and what was read of
    /// conversations that nobody asked for in so long a time. Returns how many
    /// files these were.
    pub fn forget_unused(&self, after: Duration) -> usize {
        self.seen.forget(after);
        self.tries.expire();
        self.context_limits.expire();
        self.requests.forget_refusals();
        let files = self.boards.library.forget_unused(after);
        if files > 0 {
            tracing::info!(files, "forgot records that nobody asked for");
        }
        files
    }
}
