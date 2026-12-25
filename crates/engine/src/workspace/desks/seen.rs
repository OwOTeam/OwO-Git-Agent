//! What the page has just asked for. The small card belongs to the same moment,
//! and nothing has to be read and put together a second time for it.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use owo_git_domain::board::Agent;
use owo_git_domain::work::scene::Played;

/// The page asks for the desks every 5 seconds. Somebody who does not show them
/// gets what is there now.
const FRESH: Duration = Duration::from_secs(8);

struct Seen {
    at: Instant,
    /// Whose conversations could be read then.
    allowed: Vec<Agent>,
    played: Arc<Vec<Played>>,
}

/// By the project.
#[derive(Default)]
pub(in crate::workspace) struct LastSeen(Mutex<HashMap<String, Seen>>);

impl LastSeen {
    pub fn keep(&self, project: &str, allowed: Vec<Agent>, played: &Arc<Vec<Played>>) {
        let seen = Seen {
            at: Instant::now(),
            allowed,
            played: played.clone(),
        };
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        // Nobody looks at the others any more.
        all.retain(|_, seen| seen.at.elapsed() < FRESH);
        all.insert(project.to_owned(), seen);
    }

    /// Nothing if the user has taken back a permission since.
    pub fn get(&self, project: &str, allowed: &[Agent]) -> Option<Arc<Vec<Played>>> {
        let all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        let seen = all.get(project)?;
        let fits = seen.at.elapsed() < FRESH && seen.allowed == allowed;
        fits.then(|| seen.played.clone())
    }
}
