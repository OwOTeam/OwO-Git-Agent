//! The one place where files are taken apart. Whatever is in them, and whatever
//! the work with them forgets to limit: nobody waits for longer than they want
//! to, and it is never done twice at the same time.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use tokio::sync::{Mutex, oneshot};
use tokio::time::{Instant, timeout_at};

use crate::error::{EngineError, Result};

/// There is one for the whole program. The lock belongs to the thread at work.
#[derive(Default)]
pub struct Lane(Arc<Mutex<()>>);

impl Lane {
    /// Does the work in a thread of its own, after the one before has ended. In
    /// Go, this would be a goroutine that sends into a channel, and a `select`
    /// with a timer. It is not one of the threads of Tokio, as the program
    /// waits for those when it ends.
    pub async fn run<T: Send + 'static>(
        &self,
        until: Instant,
        work: impl FnOnce(&Arc<AtomicBool>) -> T + Send + 'static,
    ) -> Result<T> {
        let ends = EndsWithRequest::default();
        let stop = Arc::clone(&ends.stop);
        let turn = timeout_at(until, Arc::clone(&self.0).lock_owned()).await;
        let turn = turn.map_err(|_| too_long())?;
        let (tell, answer) = oneshot::channel();
        let thread = std::thread::Builder::new().name("packages".to_owned());
        thread.spawn(move || {
            // An answer that comes too late is thrown away in this line, before
            // the next one gets its turn.
            let _ = tell.send(work(&stop));
            drop(turn);
        })?;
        let answer = timeout_at(until, answer).await;
        let answer = answer.map_err(|_| too_long())?;
        // Nothing comes if the thread ended with an error of the program.
        Ok(answer.map_err(std::io::Error::other)?)
    }
}

pub(super) fn too_long() -> EngineError {
    EngineError::code("packages_tangled")
}

/// Nobody can stop a thread from outside. This is dropped together with the
/// request, and then the work ends at the next look at the flag.
#[derive(Default)]
struct EndsWithRequest {
    stop: Arc<AtomicBool>,
}

impl Drop for EndsWithRequest {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}
