//! Connections that are being made. The first start of a server can download for
//! minutes, and has to end as soon as the user stops or removes it.

use std::sync::{Arc, Mutex};

use tokio::sync::watch;

use crate::workspace::lock;

#[derive(Default)]
pub(super) struct Starting(Mutex<Vec<Arc<Attempt>>>);

struct Attempt {
    /// Of the server.
    id: String,
    stopped: watch::Sender<bool>,
}

/// One attempt, for as long as this is kept.
pub(super) struct Running {
    attempt: Arc<Attempt>,
    all: Arc<Starting>,
}

impl Starting {
    pub fn begin(self: &Arc<Self>, id: &str) -> Running {
        let attempt = Arc::new(Attempt {
            id: id.to_owned(),
            stopped: watch::Sender::new(false),
        });
        lock(&self.0).push(Arc::clone(&attempt));
        Running {
            attempt,
            all: Arc::clone(self),
        }
    }

    pub fn stop(&self, id: &str) {
        for attempt in lock(&self.0).iter().filter(|attempt| attempt.id == id) {
            attempt.stopped.send_replace(true);
        }
    }

    pub fn has(&self, id: &str) -> bool {
        let is_running = |it: &Arc<Attempt>| it.id == id && !*it.stopped.borrow();
        lock(&self.0).iter().any(is_running)
    }
}

impl Running {
    pub fn is_stopped(&self) -> bool {
        *self.attempt.stopped.borrow()
    }

    pub async fn stopped(&self) {
        let mut ear = self.attempt.stopped.subscribe();
        // It cannot be gone: this holds it.
        let _ = ear.wait_for(|stopped| *stopped).await;
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        lock(&self.all.0).retain(|other| !Arc::ptr_eq(other, &self.attempt));
    }
}
