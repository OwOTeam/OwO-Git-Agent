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
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::task::{Check, Permission, State};
use owo_git_engine::git::{Git, Start};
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
    let data = home.path().to_owned();
    fixture_in(home, &data).await
}

/// `data` is what the program knows its folder as.
async fn fixture_in(home: tempfile::TempDir, data: &Path) -> Fixture {
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let workspace = Workspace::open(Home::isolated_in(data)).unwrap();
    let workspace = Arc::new(workspace.with_agents(Path::new("/no/claude"), &codex));
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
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
        card: None,
        seen_board: None,
        agent: Agent::Codex,
        permission: Permission::Auto,
        tree,
        push: false,
        model: None,
        seen_model: None,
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

/// Git names the real folder, the program the one it was told.
#[tokio::test]
async fn a_folder_behind_a_link_goes_as_well() {
    let home = tempfile::tempdir().unwrap();
    let (real, link) = (home.path().join("real"), home.path().join("link"));
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let all = fixture_in(home, &link).await;
    let task = all.workspace.begin_task(&all.id, new(true, None)).await;
    let task = task.unwrap();
    while all.workspace.task(&all.id, &task.id).unwrap().state != State::Ready {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let folder = task.tree.unwrap().folder;
    assert!(folder.starts_with(&link) && folder.is_dir());
    let gone = all
        .workspace
        .discard_task(&all.id, &task.id, &Default::default())
        .await;
    assert_eq!(gone.unwrap().state, State::Discarded);
    assert!(!folder.exists());
    assert_eq!(all.repo.git(&["branch", "--list", "task/*"]), "");
}

/// Git still knows the folder of the task, and another one that is on a stick.
#[tokio::test]
async fn the_end_of_a_task_forgets_no_other_folder() {
    let home = tempfile::tempdir().unwrap();
    let (real, link) = (home.path().join("real"), home.path().join("link"));
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    let all = fixture_in(home, &link).await;
    let stick = all.repo.path.with_file_name("stick");
    let git = Git::new(&all.repo.path);
    let start = Start::New {
        name: "stick".to_owned(),
        start: None,
    };
    git.add_worktree(&stick, &start).await.unwrap();
    std::fs::remove_dir_all(&stick).unwrap();
    let task = all.workspace.begin_task(&all.id, new(true, None)).await;
    let task = task.unwrap();
    while all.workspace.task(&all.id, &task.id).unwrap().state != State::Ready {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    // Somebody deleted it by hand.
    std::fs::remove_dir_all(task.tree.unwrap().folder).unwrap();
    let nothing = Default::default();
    let gone = all.workspace.discard_task(&all.id, &task.id, &nothing);
    assert_eq!(gone.await.unwrap().state, State::Discarded);
    assert_eq!(all.repo.git(&["branch", "--list", "task/*"]), "");

    git.remove_worktree(&stick.with_file_name("unknown"))
        .await
        .unwrap();
    let known = all.repo.git(&["worktree", "list", "--porcelain"]);
    assert_eq!(known.matches("worktree ").count(), 2, "{known}");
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

#[tokio::test]
async fn discard_cannot_restore_over_another_turn() {
    let all = common::task_folder::fixture().await;
    let a = all.ready(false).await;
    let b = all.ready(false).await;
    all.workspace
        .say_to_task(&all.id, &b.id, "wait")
        .await
        .unwrap();
    all.repo.write("current.txt", "in progress");
    assert_eq!(all.discard(&a, &[]).await.unwrap_err().code, "task_running");
    assert!(all.repo.path.join("current.txt").exists());
    all.workspace.stop_all_tasks();
    all.workspace.tasks_have_ended().await;
}

#[tokio::test]
async fn a_linked_id_uses_the_same_folder_for_start_diff_and_undo() {
    let all = fixture().await;
    let other = all.repo.path.with_file_name("linked");
    let linked = all
        .workspace
        .add_tree(
            &all.id,
            &owo_git_engine::workspace::NewTree {
                folder: other.display().to_string(),
                start: common::trees::new_branch("linked"),
            },
        )
        .await
        .unwrap();
    let task = all
        .workspace
        .begin_task(&linked.id, new(false, None))
        .await
        .unwrap();
    for _ in 0..1500 {
        if all.workspace.task(&all.id, &task.id).unwrap().state != State::Working {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    assert_eq!(
        all.workspace.task(&all.id, &task.id).unwrap().state,
        State::Ready
    );
    std::fs::write(other.join("other.txt"), "keep").unwrap();
    let changes = all
        .workspace
        .task_changes(&linked.id, &task.id)
        .await
        .unwrap();
    assert!(changes.files.iter().any(|file| file.path == "made.txt"));
    all.workspace
        .discard_task(&linked.id, &task.id, &Default::default())
        .await
        .unwrap();
    assert!(other.join("other.txt").exists());
    assert!(!all.repo.path.join("made.txt").exists());
}
