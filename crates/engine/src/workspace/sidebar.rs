//! The rows of the sidebar.

use std::path::Path;
use std::sync::Arc;

use owo_git_domain::model::RepoEntry;
use owo_git_domain::status::{ChangeKind, FileChange};
use owo_git_domain::time::rfc3339;
use serde::Serialize;
use tokio::sync::Semaphore;

use super::{Leaked, PARALLEL_CHECKS, Workspace};
use crate::git::{Git, OperationKind};

/// One row of the sidebar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct RepoSummary {
    pub id: String,
    /// Set when the project cannot be read, for example a removed folder.
    pub error: Option<&'static str>,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub upstream: Option<String>,
    pub upstream_gone: bool,
    pub has_remotes: bool,
    pub ahead: u32,
    pub behind: u32,
    /// Distinct files. A file can be staged and changed again, so the three
    /// numbers below can add up to more.
    pub changed: usize,
    pub staged: usize,
    pub modified: usize,
    pub untracked: usize,
    pub conflicts: usize,
    /// The branch exists only here, although there is a remote.
    pub unpublished: bool,
    pub operation: Option<OperationKind>,
    /// The project names other repositories that belong into it.
    pub submodules: bool,
    /// Time of the last successful fetch.
    pub fetched_at: Option<String>,
    pub fetch_error: Option<&'static str>,
    /// Secrets in the history that were pushed.
    pub leaks: Leaked,
    /// Something is being fetched, pulled or pushed for the user.
    pub transferring: bool,
}

impl Workspace {
    pub async fn summaries(self: &Arc<Self>) -> Vec<RepoSummary> {
        let limit = Arc::new(Semaphore::new(PARALLEL_CHECKS));
        let mut tasks = Vec::new();
        for repo in self.repos() {
            let workspace = Arc::clone(self);
            let limit = Arc::clone(&limit);
            tasks.push(tokio::spawn(async move {
                let _permit = limit.acquire_owned().await;
                workspace.summary(&repo).await
            }));
        }
        let mut summaries = Vec::new();
        for task in tasks {
            summaries.extend(task.await.ok());
        }
        summaries
    }

    async fn summary(&self, repo: &RepoEntry) -> RepoSummary {
        let fetch = self.fetch_state(repo);
        let mut summary = RepoSummary {
            id: repo.id.clone(),
            fetched_at: fetch.succeeded_at.map(|time| rfc3339((time / 1000) as i64)),
            fetch_error: fetch.error,
            leaks: self.leaked(&repo.id).unwrap_or_default(),
            transferring: self.is_transferring(&repo.id),
            ..RepoSummary::default()
        };
        if !Path::new(&repo.path).is_dir() {
            summary.error = Some("folder_missing");
            return summary;
        }
        let git = Git::new(&repo.path);
        summary.submodules = git.declares_submodules();
        match tokio::try_join!(git.status(), git.operation(), git.remotes()) {
            Ok((status, operation, remotes)) => {
                let new = |change: &&FileChange| change.kind == ChangeKind::Untracked;
                summary.changed = status.changed_files();
                summary.staged = status.staged.len();
                summary.untracked = status.unstaged.iter().filter(new).count();
                summary.modified = status.unstaged.len() - summary.untracked;
                let follows = status.upstream.is_some() && !status.upstream_gone;
                summary.has_remotes = !remotes.is_empty();
                summary.unpublished = !follows
                    && summary.has_remotes
                    && status.branch.is_some()
                    && status.head.is_some();
                summary.conflicts = status.conflicts.len();
                summary.head = status.head;
                summary.branch = status.branch;
                summary.upstream = status.upstream;
                summary.upstream_gone = status.upstream_gone;
                summary.ahead = status.ahead;
                summary.behind = status.behind;
                summary.operation = operation.map(|operation| operation.kind);
            }
            Err(error) => summary.error = Some(error.code),
        }
        summary
    }
}
