//! Fetches all projects from time to time, so that "3 behind" is true without
//! a click. It never pulls: files and branches only change on request.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use owo_git_domain::model::RepoEntry;
use owo_git_domain::transfer::Kind;
use tokio::sync::Semaphore;

use super::{Workspace, lock};
use crate::error::Result;
use crate::git::own_storage;
use crate::transfer::Transfer;

const CHECK_EVERY: Duration = Duration::from_secs(30);
const PARALLEL_FETCHES: usize = 4;
const DAY: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Default)]
pub struct FetchState {
    pub succeeded_at: Option<u64>,
    pub tried_at: u64,
    pub error: Option<&'static str>,
    failures: u32,
}

impl FetchState {
    /// After failures the pause doubles, up to a day: a server that is gone or
    /// a missing key does not come back within minutes.
    fn is_due(&self, now: u64, minutes: u32) -> bool {
        let pause = u64::from(minutes) * 60_000 * (1 << self.failures.min(10));
        now >= self.tried_at + pause.min(DAY)
    }
}

impl Workspace {
    /// Runs until the program ends.
    pub async fn fetch_regularly(self: Arc<Self>) {
        loop {
            tokio::time::sleep(CHECK_EVERY).await;
            let minutes = self.settings().fetch_minutes;
            if minutes > 0 {
                self.fetch_due(minutes).await;
            }
        }
    }

    async fn fetch_due(self: &Arc<Self>, minutes: u32) {
        let limit = Arc::new(Semaphore::new(PARALLEL_FETCHES));
        let mut tasks = Vec::new();
        for repo in self.repos() {
            let due = self.fetch_state(&repo).is_due(now(), minutes);
            if !due || !Path::new(&repo.path).is_dir() {
                continue;
            }
            let workspace = Arc::clone(self);
            let limit = Arc::clone(&limit);
            tasks.push(tokio::spawn(async move {
                let _permit = limit.acquire_owned().await;
                if let Err(error) = workspace.fetch(&repo.id, true).await {
                    tracing::info!(project = %repo.name, code = error.code, "background fetch failed");
                }
            }));
        }
        for task in tasks {
            let _ = task.await;
        }
    }

    /// Nobody has asked for what happens in the background, so it is not shown
    /// either.
    pub async fn fetch(&self, id: &str, background: bool) -> Result<()> {
        if background {
            return self.fetch_for(id, None).await;
        }
        let underway = self.transfers.begin(id, Kind::Fetch, false);
        let result = self.fetch_for(id, Some(underway.handle())).await;
        underway.finish(result)
    }

    async fn fetch_for(&self, id: &str, transfer: Option<&Arc<Transfer>>) -> Result<()> {
        let turn = self.git_with_remote(id);
        let (git, _remote) = match transfer {
            Some(transfer) => {
                let (git, guard) = transfer.unless_stopped(turn).await?;
                (git.reporting_to(transfer), guard)
            }
            None => turn.await?,
        };
        // What comes in is there for all folders of the project.
        let id = &self.project(id)?.id;
        let result = git.fetch(transfer.is_none()).await;
        if matches!(&result, Err(error) if error.code == "transfer_stopped") {
            // That is no fault of the project.
            return result;
        }
        let mut fetches = lock(&self.fetches);
        let state = fetches.entry(id.clone()).or_default();
        state.tried_at = now();
        match &result {
            Ok(()) => {
                state.succeeded_at = Some(state.tried_at);
                state.error = None;
                state.failures = 0;
                self.look_back(id, false);
            }
            Err(error) => {
                state.error = Some(error.code);
                state.failures += 1;
            }
        }
        result
    }

    /// After a restart the time of the last fetch comes from Git itself.
    pub(super) fn fetch_state(&self, repo: &RepoEntry) -> FetchState {
        let mut fetches = lock(&self.fetches);
        let state = fetches.entry(repo.id.clone()).or_insert_with(|| {
            // A submodule keeps it somewhere else.
            let file = own_storage(Path::new(&repo.path)).map(|own| own.join("FETCH_HEAD"));
            let info = file.and_then(|file| std::fs::metadata(file).ok());
            let time = info.and_then(|info| info.modified().ok());
            let time = time.map(milliseconds);
            FetchState {
                succeeded_at: time,
                tried_at: time.unwrap_or(0),
                ..FetchState::default()
            }
        });
        state.clone()
    }
}

pub(super) fn now() -> u64 {
    milliseconds(SystemTime::now())
}

fn milliseconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_millis() as u64)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failures_make_the_pause_longer_up_to_a_day() {
        let mut state = FetchState {
            tried_at: 1_000,
            ..FetchState::default()
        };
        let minute = 60_000;
        assert!(!state.is_due(1_000 + 14 * minute, 15));
        assert!(state.is_due(1_000 + 15 * minute, 15));
        state.failures = 2;
        assert!(!state.is_due(1_000 + 59 * minute, 15));
        assert!(state.is_due(1_000 + 60 * minute, 15));
        state.failures = 40;
        assert!(state.is_due(1_000 + DAY, 15));
    }
}
