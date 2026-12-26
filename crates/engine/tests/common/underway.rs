//! A project whose server is slow on purpose, and what the window sees of it.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use owo_git_engine::git::PushMode;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{TransferView, Workspace};
use tempfile::TempDir;
use tokio::task::JoinHandle;

use super::TestRepo;
use super::slow::{behind, commit_large};

pub struct Fixture {
    pub repo: TestRepo,
    pub remote: PathBuf,
    pub workspace: Arc<Workspace>,
    pub id: String,
    _home: TempDir,
}

pub type Running = JoinHandle<owo_git_engine::error::Result<()>>;

impl Fixture {
    pub async fn new(options: &str) -> Self {
        let repo = TestRepo::new();
        let remote = behind(&repo, options);
        let home = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let id = workspace.add(&repo.path).await.unwrap().id;
        Fixture {
            repo,
            remote,
            workspace: Arc::new(workspace),
            id,
            _home: home,
        }
    }

    /// As the window does it: the operation runs, and somebody else asks.
    pub fn push(&self) -> Running {
        let (workspace, id) = (Arc::clone(&self.workspace), self.id.clone());
        tokio::spawn(async move { workspace.push(&id, PushMode::Normal, &[], None).await })
    }

    pub fn fetch(&self, background: bool) -> Running {
        let (workspace, id) = (Arc::clone(&self.workspace), self.id.clone());
        tokio::spawn(async move { workspace.fetch(&id, background).await })
    }

    pub fn last(&self) -> Option<TransferView> {
        self.workspace.transfers().pop()
    }

    pub async fn until(&self, wanted: impl Fn(&TransferView) -> bool) -> TransferView {
        let start = Instant::now();
        loop {
            if let Some(view) = self.last().filter(&wanted) {
                return view;
            }
            let late = start.elapsed() > Duration::from_secs(30);
            assert!(!late, "it did not come so far: {:?}", self.last());
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    }

    pub async fn stop_when(&self, wanted: impl Fn(&TransferView) -> bool) {
        let view = self.until(wanted).await;
        assert!(view.can_stop);
        self.workspace.stop_transfer(view.id).unwrap();
    }

    pub fn colleague_adds(&self, bytes: usize) {
        self.somebody_adds(&self.remote, "large", bytes);
    }

    /// Through a folder with this name.
    pub fn somebody_adds(&self, remote: &Path, folder: &str, bytes: usize) {
        let other = self.repo.path.with_file_name(folder);
        let args = ["clone", "-q", remote.to_str().unwrap()];
        self.repo
            .git(&[&args[..], &[other.to_str().unwrap()]].concat());
        let other = TestRepo::at(other);
        for (name, value) in [("user.name", "Test"), ("user.email", "test@example.com")] {
            other.git(&["config", name, value]);
        }
        other.git(&["config", "commit.gpgsign", "false"]);
        commit_large(&other, "video.bin", bytes);
        other.git(&["push", "-q"]);
    }
}
