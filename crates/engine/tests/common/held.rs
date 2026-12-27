//! A project in which the user wants to be asked before an agent outside changes
//! something with Git, and lines that the hook of the agent sends.

use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use owo_git_domain::board::Agent;
use owo_git_domain::follow::Who;
use owo_git_domain::git_command::Shell;
use owo_git_domain::hold::{Held, Verdict};
use owo_git_domain::requests::Ending;
use owo_git_engine::EngineError;
use owo_git_engine::hold::{Answer, Gate};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Decided, RequestAnswer, RequestView, Workspace};
use tokio::task::JoinHandle;

use super::TestRepo;

pub type Told = JoinHandle<Result<Answer, EngineError>>;

/// For previews on a busy computer. Without it, a line waits for ten minutes.
pub const PATIENCE: Duration = Duration::from_secs(20);

pub struct World {
    pub repo: TestRepo,
    pub workspace: Arc<Workspace>,
    pub id: String,
    pub home: tempfile::TempDir,
}

/// A project that is held, with one change that is not staged.
pub async fn world_with(change: impl FnOnce(Workspace) -> Workspace) -> World {
    let repo = TestRepo::new();
    repo.write("file.txt", "a\nb\nchanged\n");
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = Arc::new(change(workspace));
    let id = workspace.add(&repo.path).await.unwrap().id;
    workspace.open_gate(7).unwrap();
    workspace.hold(&id, true).unwrap();
    World {
        repo,
        workspace,
        id,
        home,
    }
}

pub async fn world() -> World {
    world_with(|workspace| workspace).await
}

impl World {
    pub fn gate(&self) -> Option<Gate> {
        Gate::find(&Home::isolated_in(self.home.path()))
    }

    pub fn runs_in(&self, folder: &Path, line: &str) -> Told {
        let held = Held {
            who: Who {
                agent: Agent::Claude,
                talk: "a".to_owned(),
                helper: None,
            },
            folder: folder.to_string_lossy().into_owned(),
            line: line.to_owned(),
            shell: Shell::Posix,
        };
        let (workspace, key) = (Arc::clone(&self.workspace), self.gate().unwrap().key);
        tokio::spawn(async move { workspace.hold_line(&key, held).await })
    }

    pub fn runs(&self, line: &str) -> Told {
        self.runs_in(&self.repo.path, line)
    }

    /// The questions, as soon as they are like this. `missing` is said if that never happens.
    pub async fn until(
        &self,
        missing: &str,
        wanted: impl Fn(&[RequestView]) -> bool,
    ) -> Vec<RequestView> {
        let start = Instant::now();
        loop {
            let now = self.workspace.requests(None).await.requests;
            if wanted(&now) {
                return now;
            }
            assert!(start.elapsed() < PATIENCE, "{missing}");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    }

    /// The only question, as soon as it is shown for this time.
    pub async fn shown(&self, round: u32) -> RequestView {
        let is_it = |request: &RequestView| request.round >= round && !request.working;
        let only = |now: &[RequestView]| matches!(now, [request] if is_it(request));
        self.until("no question", only).await.remove(0)
    }

    pub fn decide(&self, about: &RequestView, decision: Decided, reason: &str) -> &'static str {
        let answer = RequestAnswer {
            decision,
            round: about.round,
            reason: reason.to_owned(),
        };
        let result = self.workspace.answer_request(&about.id, &answer);
        result.map_or_else(|error| error.code, |()| "ok")
    }

    /// Shows the question about a line, and says no.
    pub async fn question(&self, line: &str) -> RequestView {
        let told = self.runs(line);
        let request = self.shown(1).await;
        assert_eq!(self.decide(&request, Decided::No, ""), "ok");
        assert!(matches!(verdict(told).await, Verdict::No { .. }), "{line}");
        request
    }

    pub fn ended(&self) -> Option<Ending> {
        self.workspace.visits().visits[0].ended
    }

    pub fn commits(&self) -> String {
        self.repo.git(&["log", "--format=%s"])
    }
}

pub async fn ended(told: Told) -> Result<Answer, EngineError> {
    match tokio::time::timeout(PATIENCE, told).await {
        Ok(told) => told.unwrap(),
        Err(_) => panic!("the line still waits"),
    }
}

pub async fn verdict(told: Told) -> Verdict {
    ended(told).await.unwrap().verdict
}

pub const COMMIT: &str = "git add -A && git commit -m 'fix: x'";
