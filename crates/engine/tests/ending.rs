//! What is left when a task cannot begin, and when the service ends.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::model::AiPolicy;
use owo_git_domain::task::{Check, Permission, State};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, Workspace};

struct Fixture {
    repo: TestRepo,
    workspace: Arc<Workspace>,
    id: String,
    home: tempfile::TempDir,
}

async fn fixture() -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = Arc::new(workspace.with_agents(Path::new("/no/claude"), &codex));
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.ai_policy = AiPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    Fixture {
        repo,
        workspace,
        id,
        home,
    }
}

fn new(tree: bool, check: Option<&str>) -> NewTask {
    NewTask {
        agent: Agent::Codex,
        permission: Permission::Auto,
        tree,
        push: false,
        model: None,
        text: "go".to_owned(),
        check: check.map(|command| Check {
            command: command.to_owned(),
            rounds: 3,
        }),
    }
}

impl Fixture {
    /// No branch, no folder and no task that never began.
    fn is_clean(&self) {
        assert_eq!(self.repo.git(&["branch", "--list", "task/*"]), "");
        assert_eq!(self.repo.git(&["worktree", "list"]).lines().count(), 1);
        assert!(self.workspace.tasks(&self.id).unwrap().is_empty());
    }
}

#[tokio::test]
async fn a_task_that_cannot_begin_leaves_nothing() {
    // Git makes the branch, and then it cannot make the folder.
    let all = fixture().await;
    let trees = Home::isolated_in(all.home.path()).data.join("worktrees");
    let own = trees.join(&all.id);
    std::fs::create_dir_all(&own).unwrap();
    std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o555)).unwrap();
    let failed = all.workspace.begin_task(&all.id, new(true, None)).await;
    assert!(failed.is_err());
    std::fs::set_permissions(&own, std::fs::Permissions::from_mode(0o755)).unwrap();
    all.is_clean();

    // The folder is there, but what was before cannot be written down.
    all.repo.git(&["update-ref", "refs/owo-task", "HEAD"]);
    let failed = all.workspace.begin_task(&all.id, new(true, None)).await;
    assert!(failed.is_err());
    all.is_clean();
    all.repo.git(&["update-ref", "-d", "refs/owo-task"]);

    // Nothing is in the way of the next one.
    all.workspace
        .begin_task(&all.id, new(true, None))
        .await
        .unwrap();
}

#[tokio::test]
async fn the_end_of_the_service_ends_a_check_with_all_it_has_started() {
    let all = fixture().await;
    let line = "sleep 300 & echo $! > started; wait";
    let task = all.workspace.begin_task(&all.id, new(false, Some(line)));
    let task = task.await.unwrap().id;
    let started = all.repo.path.join("started");
    let mut child = String::new();
    for _ in 0..1500 {
        child = std::fs::read_to_string(&started).unwrap_or_default();
        if child.ends_with('\n') {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let is_there = || {
        let mut kill = std::process::Command::new("kill");
        let kill = kill
            .args(["-0", child.trim()])
            .stderr(std::process::Stdio::null());
        kill.status().unwrap().success()
    };
    assert!(is_there() && all.workspace.has_running_tasks());

    all.workspace.stop_all_tasks();
    let limit = Duration::from_secs(20);
    let ended = tokio::time::timeout(limit, all.workspace.tasks_have_ended()).await;
    assert!(ended.is_ok() && !all.workspace.has_running_tasks());
    assert!(!is_there(), "it goes on without the service");
    // It was not sent back to the agent.
    let task = all.workspace.task(&all.id, &task).unwrap();
    assert_eq!(task.state, State::Stopped);
}
