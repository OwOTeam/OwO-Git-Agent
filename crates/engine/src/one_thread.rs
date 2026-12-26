//! A thread of its own for work that needs much memory for a moment, again and
//! again (ADR-0070).
//!
//! The service has a thread for each core, and a request runs on any of them.
//! On Linux, each thread keeps the memory it once needed for the next time, so
//! after a while the same work has its place many times over. On one thread, it
//! has it once.
//!
//! For Go readers: like `runtime.LockOSThread` with a channel of functions in
//! front of it. Whoever waits for Git or for a file lets the others go on
//! meanwhile, so several of them can be under way at the same time.

use std::io;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, mpsc};
use std::time::Duration;

use tokio::runtime::{Builder, Handle};
use tokio::sync::oneshot;
use tokio_util::task::AbortOnDropHandle;
use tracing::Instrument;

use crate::error::{EngineError, Result};

/// Even the largest project has the thread for less than a second at a time. If
/// it does not answer for so long, it is stuck, for example at a disk that is
/// gone, and the others do not wait for it any longer.
const PATIENCE: Duration = Duration::from_secs(10);

pub(crate) struct OneThread {
    patience: Duration,
    /// `None` until somebody needs it.
    now: Mutex<Option<Arc<Thread>>>,
}

/// Runs as long as somebody holds this. That is also everybody who waits for
/// work on it.
struct Thread {
    handle: Handle,
    /// Never sent: the thread ends when this is dropped.
    _end: oneshot::Sender<()>,
}

impl Default for OneThread {
    fn default() -> Self {
        OneThread::with_patience(PATIENCE)
    }
}

impl OneThread {
    fn with_patience(patience: Duration) -> Self {
        OneThread {
            patience,
            now: Mutex::default(),
        }
    }

    /// Does the work there. It ends early if nobody waits for it any more. If it
    /// panics, only this work is lost, and the thread goes on with the next.
    pub async fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = Result<T>> + Send + 'static,
    ) -> Result<T> {
        let thread = self.free().await?;
        let work = thread.handle.spawn(work.in_current_span());
        match AbortOnDropHandle::new(work).await {
            Ok(result) => result,
            Err(error) => {
                // The words of a panic can have a part of a conversation in them,
                // so they do not go to the page.
                let panicked = error.is_panic();
                tracing::error!(panicked, "work on the thread for records was lost");
                Err(EngineError::code("unexpected"))
            }
        }
    }

    /// The thread, as soon as it has time. If it is stuck, another one takes its
    /// place. What waits there already goes on when it comes back.
    async fn free(&self) -> Result<Arc<Thread>> {
        let thread = self.current()?;
        let answer = thread.handle.spawn(async {});
        if let Ok(Ok(())) = tokio::time::timeout(self.patience, answer).await {
            return Ok(thread);
        }
        // Somebody else can have noticed it first.
        let is_it = |now: &mut Arc<Thread>| Arc::ptr_eq(now, &thread);
        if self.lock().take_if(is_it).is_some() {
            tracing::warn!("the thread for records is stuck, and another one takes over");
        }
        self.current()
    }

    fn current(&self) -> Result<Arc<Thread>> {
        let mut now = self.lock();
        if let Some(thread) = &*now {
            return Ok(thread.clone());
        }
        let thread = Arc::new(Thread::start()?);
        *now = Some(thread.clone());
        Ok(thread)
    }

    fn lock(&self) -> MutexGuard<'_, Option<Arc<Thread>>> {
        self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Thread {
    fn start() -> io::Result<Thread> {
        let (tell, told) = mpsc::channel();
        let (end, ended) = oneshot::channel::<()>();
        let run = move || {
            // Made here, because it must not be dropped where others wait.
            let runtime = match Builder::new_current_thread().enable_all().build() {
                Ok(runtime) => runtime,
                Err(error) => {
                    let _ = tell.send(Err(error));
                    return;
                }
            };
            let _ = tell.send(Ok(runtime.handle().clone()));
            // Everything that is given to the handle runs in here.
            let _ = runtime.block_on(ended);
            runtime.shutdown_background();
        };
        std::thread::Builder::new()
            .name("records".to_owned())
            .spawn(run)?;
        let handle = told.recv().map_err(io::Error::other)??;
        Ok(Thread { handle, _end: end })
    }
}

#[cfg(test)]
mod tests;
