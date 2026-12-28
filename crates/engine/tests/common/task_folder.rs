//! A task with a folder of its own, made by a stand-in for Codex.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::board::Agent;
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::task::{Permission, State};
use owo_git_engine::EngineError;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Agreed, NewTask, Task, Workspace};

use super::TestRepo;

pub struct Fixture {
    pub repo: TestRepo,
    pub workspace: Arc<Workspace>,
    pub id: String,
    _home: tempfile::TempDir,
}

pub async fn fixture() -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = Arc::new(workspace.with_agents(Path::new("/no/claude"), &codex));
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    Fixture {
        repo,
        workspace,
        id,
        _home: home,
    }
}

impl Fixture {
    /// A task that made `made.txt` and has ended its turn.
    pub async fn ready(&self, tree: bool) -> Task {
        let new = NewTask {
            agent: Agent::Codex,
            permission: Permission::Auto,
            tree,
            push: false,
            model: None,
            seen_model: None,
            text: "make it".to_owned(),
            check: None,
            card: None,
            route: None,
            seen_route: None,
            seen_board: None,
        };
        let task = self.workspace.begin_task(&self.id, new).await.unwrap();
        for _ in 0..1500 {
            let now = self.workspace.task(&self.id, &task.id).unwrap();
            if now.state == State::Ready {
                return now;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.workspace.task(&self.id, &task.id));
    }

    pub async fn accept(&self, task: &Task) -> Result<Task, EngineError> {
        let agreed = Agreed::default();
        self.workspace
            .accept_task(&self.id, &task.id, "feat: make it", &[], &agreed)
            .await
    }

    pub async fn discard(&self, task: &Task, agreed: &[&str]) -> Result<Task, EngineError> {
        let agreed = Agreed {
            repositories: agreed.iter().map(|name| (*name).to_owned()).collect(),
            ..Agreed::default()
        };
        let done = self.workspace.discard_task(&self.id, &task.id, &agreed);
        done.await
    }
}

pub fn git(folder: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(["-c", "user.name=Agent", "-c", "user.email=a@example.com"])
        .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
        .args(["-c", "protocol.file.allow=always"])
        .args(args)
        .output()
        .unwrap();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

pub fn folder_of(task: &Task) -> PathBuf {
    task.tree.as_ref().unwrap().folder.clone()
}
