//! What happens between two steps, where a test from outside cannot reach.
#![allow(clippy::unwrap_used)]

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use owo_git_domain::batch::{Phase, Standing};
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::task::State;
use serde_json::json;

use super::*;
use std::sync::Arc;

struct World {
    ws: Arc<Workspace>,
    id: String,
    folder: tempfile::TempDir,
}

fn git(repo: &Path, args: &[&str]) -> String {
    let output = Command::new("git").args(args).current_dir(repo).output();
    let output = output.unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8_lossy(&output.stdout).trim().to_owned()
}

impl World {
    async fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        let repo = folder.path().join("repo");
        std::fs::create_dir(&repo).unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        for (name, value) in [("user.name", "Test"), ("user.email", "test@example.com")] {
            git(&repo, &["config", name, value]);
        }
        git(&repo, &["commit", "-q", "--allow-empty", "-m", "base"]);
        let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
        let ws = Workspace::open(Home::isolated_in(folder.path().join("home"))).unwrap();
        let ws = Arc::new(ws.with_agents(Path::new("/no/claude"), &codex));
        let mut entry = ws.add(&repo).await.unwrap();
        entry.agent_policy = AgentPolicy::Allow;
        let id = ws.update(entry).unwrap().id;
        World { ws, id, folder }
    }

    fn repo(&self) -> PathBuf {
        self.folder.path().join("repo")
    }

    /// Two items without an order, neither of which ends by itself.
    async fn list(&self) -> BatchView {
        let item = |id: u32| json!({ "id": id, "title": format!("wait {id}"), "who": { "agent": "codex" } });
        let draft = json!({ "permission": "auto", "items": [item(1), item(2)] });
        let draft = serde_json::from_value(draft).unwrap();
        self.ws.new_batch(&self.id, draft).await.unwrap()
    }

    /// Item 1 is beginning, and the test decides how it goes on.
    async fn beginning(&self) -> BatchView {
        let view = self.list().await;
        let start = one(&view);
        let settled = self.ws.settle_items(&self.id, &view.id, &start).await;
        let released = self
            .ws
            .release_items(&self.id, &view.id, &start, settled.unwrap());
        released.unwrap();
        let mut memory = self.ws.batches.hold();
        let mut shelf = self.ws.batches.read(&mut memory, &self.id).unwrap();
        shelf.find(&view.id).unwrap().course(1).starting = true;
        self.ws
            .batches
            .write(&mut memory, &self.id, &shelf)
            .unwrap();
        view
    }

    async fn hand_over(&self, view: &BatchView) -> Result<Task> {
        self.ws.hand_over(&self.id, &view.id, 1, None).await
    }

    async fn conclude(&self, view: &BatchView, made: &Result<Task>) {
        self.ws.conclude(&self.id, &view.id, 1, made).await;
    }

    async fn until(&self, task: &str, state: State) {
        for _ in 0..500 {
            if self.ws.task(&self.id, task).unwrap().state == state {
                return;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.ws.task(&self.id, task));
    }

    fn lock_files(&self, rights: u32) {
        let folder = self.ws.batches.folder.clone();
        std::fs::set_permissions(folder, PermissionsExt::from_mode(rights)).unwrap();
    }

    fn saved(&self) -> String {
        std::fs::read_to_string(self.ws.batches.file(&self.id)).unwrap()
    }
}

fn one(view: &BatchView) -> BatchStart {
    BatchStart {
        version: view.version,
        item: Some(1),
        seen: Vec::new(),
    }
}

#[tokio::test]
async fn a_stop_reaches_what_is_beginning() {
    let world = World::new().await;
    // Before the task is made.
    let view = world.beginning().await;
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
    let made = world.hand_over(&view).await;
    assert_eq!(made.as_ref().unwrap_err().code, "cancelled");
    world.conclude(&view, &made).await;
    assert!(world.ws.tasks(&world.id).unwrap().is_empty());

    // After it was made, and before anybody knows its number.
    let view = world.beginning().await;
    let made = world.hand_over(&view).await;
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
    world.conclude(&view, &made).await;
    let task = made.unwrap().id;
    world.until(&task, State::Stopped).await;
    let now = world.ws.batch(&world.id, &view.id).await.unwrap();
    assert_eq!(now.phase, Phase::Stopped);
    assert_eq!(now.items[0].task.as_ref().unwrap().id, task);
}

#[tokio::test]
async fn nothing_works_for_a_list_that_is_gone() {
    let world = World::new().await;
    let view = world.beginning().await;
    let made = world.hand_over(&view).await;
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
    let removed = world.ws.remove_batch(&world.id, &view.id, view.version);
    removed.unwrap();
    world.conclude(&view, &made).await;
    world.until(&made.unwrap().id, State::Stopped).await;

    let view = world.beginning().await;
    let removed = world.ws.remove_batch(&world.id, &view.id, view.version);
    removed.unwrap();
    let made = world.hand_over(&view).await;
    assert_eq!(made.unwrap_err().code, "unknown_batch");
    assert_eq!(world.ws.tasks(&world.id).unwrap().len(), 1);
}

#[tokio::test]
async fn a_full_disk_neither_loses_a_task_nor_keeps_it_from_stopping() {
    let world = World::new().await;
    let view = world.beginning().await;
    let made = world.hand_over(&view).await;
    world.lock_files(0o500);
    world.conclude(&view, &made).await;
    let task = made.unwrap().id;
    assert!(!world.saved().contains(&task));
    // It is known all the same, and gets no second one.
    let now = world.ws.batch(&world.id, &view.id).await.unwrap();
    assert_eq!(now.items[0].standing, Standing::Working);
    assert_eq!(now.items[0].task.as_ref().unwrap().id, task);
    let again = world.ws.start_batch(&world.id, &view.id, one(&view)).await;
    assert_eq!(again.unwrap_err().code, "batch_item_begun");

    let stopped = world.ws.stop_batch(&world.id, &view.id).await;
    assert_eq!(stopped.unwrap_err().code, "io_failed");
    world.until(&task, State::Stopped).await;
    assert!(world.ws.go_on(&world.id).await.is_err());

    // As soon as there is room, it is in the file.
    world.lock_files(0o700);
    world.ws.go_on(&world.id).await.unwrap();
    let saved = world.saved();
    assert!(saved.contains(&task) && saved.contains("\"stopped\""));
    assert!(world.ws.batches.hold().notes.is_empty());
}

#[tokio::test]
async fn a_second_window_comes_too_late() {
    let world = World::new().await;
    let view = world.list().await;
    let (ws, id) = (&world.ws, &world.id);
    // Both have looked at the list before one of them starts it.
    let all = BatchStart {
        item: None,
        ..one(&view)
    };
    let slow = ws.settle_items(id, &view.id, &all).await.unwrap();
    let slow_one = ws.settle_items(id, &view.id, &one(&view)).await.unwrap();
    ws.start_batch(id, &view.id, all.clone()).await.unwrap();
    let begun = ws.batch(id, &view.id).await.unwrap();
    assert_eq!(begun.items[0].standing, Standing::Working);

    ws.release_items(id, &view.id, &all, slow).unwrap();
    ws.go_on(id).await.unwrap();
    let late = ws.release_items(id, &view.id, &one(&view), slow_one);
    assert_eq!(late.unwrap_err().code, "batch_item_begun");
    ws.changes.close();
    ws.changes.wait().await;
    assert_eq!(ws.tasks(id).unwrap().len(), 2);
    let now = ws.batch(id, &view.id).await.unwrap();
    assert!(now.items.iter().all(|item| item.task.is_some()));
    ws.stop_batch(id, &view.id).await.unwrap();
}

#[tokio::test]
async fn a_task_is_not_made_from_the_wrong_branch() {
    let world = World::new().await;
    let repo = world.repo();
    git(&repo, &["switch", "-q", "-c", "side"]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "side"]);
    let side = vec![git(&repo, &["rev-parse", "HEAD"])];
    git(&repo, &["switch", "-q", "main"]);
    let view = world.beginning().await;
    let begin = |needs: Vec<String>| world.ws.hand_over(&world.id, &view.id, 1, Some(needs));
    assert_eq!(
        begin(side.clone()).await.unwrap_err().code,
        "git_outdated_view"
    );
    // The project has it, but this is the branch of a task.
    git(&repo, &["switch", "-q", "-c", "task/x", "side"]);
    assert_eq!(begin(side).await.unwrap_err().code, "git_outdated_view");
    assert!(world.ws.tasks(&world.id).unwrap().is_empty());
    assert_eq!(git(&repo, &["branch", "--list", "task/wait*"]), "");
}

#[tokio::test]
async fn a_switch_while_the_folder_is_made_is_noticed() {
    let world = World::new().await;
    let repo = world.repo();
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "needed"]);
    let needs = vec![git(&repo, &["rev-parse", "HEAD"])];
    let view = world.beginning().await;
    // Git runs this in the new folder. Afterwards it looks as if the folder
    // had been made from the commit before.
    let hooks = world.folder.path().join("hooks");
    std::fs::create_dir(&hooks).unwrap();
    let hook = hooks.join("post-checkout");
    std::fs::write(&hook, "#!/bin/sh\ngit reset -q --hard HEAD~1\n").unwrap();
    std::fs::set_permissions(&hook, PermissionsExt::from_mode(0o755)).unwrap();
    git(
        &repo,
        &["config", "core.hooksPath", hooks.to_str().unwrap()],
    );
    let made = world.ws.hand_over(&world.id, &view.id, 1, Some(needs));
    let made = made.await;
    assert_eq!(made.as_ref().unwrap_err().code, "git_outdated_view");
    assert!(world.ws.tasks(&world.id).unwrap().is_empty());
    assert_eq!(git(&repo, &["branch", "--list", "task/*"]), "");
    assert_eq!(git(&repo, &["worktree", "list"]).lines().count(), 1);
    // It waits again, and nothing is wrong with it.
    world.conclude(&view, &made).await;
    let now = world.ws.batch(&world.id, &view.id).await.unwrap();
    assert_eq!(now.items[0].standing, Standing::Queued);
}
