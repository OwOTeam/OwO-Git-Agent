//! How further folders of a repository go away, and what is kept. All of them are temporary.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::TestRepo;
use common::trees::{new_branch, world};
use owo_git_engine::git::Start;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;

#[tokio::test]
async fn what_is_deleted_comes_back_from_a_backup() {
    let world = world().await;
    world.repo.write(".gitignore", "*.log\n");
    world.repo.commit("rules");
    let entry = world.add("work", new_branch("work")).await;
    let place = Path::new(&entry.path);
    std::fs::write(place.join("file.txt"), "changed\n").unwrap();
    std::fs::write(place.join("neu é.txt"), "new\n").unwrap();
    std::fs::write(place.join("run.log"), "log\n").unwrap();

    let look = world.workspace.before_removing(&world.id, &entry.id).await;
    let look = look.unwrap();
    assert_eq!(look.changes, ["file.txt", "neu é.txt"]);
    assert_eq!(look.ignored, ["run.log"]);
    assert!(look.commits.is_empty() && look.submodules.is_empty());

    // Something was added after the user had looked.
    std::fs::write(place.join("later.txt"), "later\n").unwrap();
    let remove = |seen: String| {
        let (workspace, id, tree) = (&world.workspace, &world.id, &entry.id);
        async move { workspace.remove_tree(id, tree, Some(&seen)).await }
    };
    let old = remove(look.seen).await;
    assert_eq!(old.unwrap_err().code, "git_state_changed");
    assert!(place.is_dir());
    let look = world.workspace.before_removing(&world.id, &entry.id).await;
    remove(look.unwrap().seen).await.unwrap();
    assert!(!place.exists());
    assert!(world.workspace.all_trees().is_empty());
    assert_eq!(
        world.workspace.repo(&entry.id).unwrap_err().code,
        "unknown_project"
    );
    // The branch stays, and so does what was not committed.
    assert_eq!(world.repo.git(&["branch", "--list", "work"]), "work");
    let backups = world.repo.engine().backups().await.unwrap();
    assert_eq!(backups.len(), 1);
    world
        .repo
        .engine()
        .restore_backup(&backups[0].id)
        .await
        .unwrap();
    assert_eq!(world.repo.read("later.txt"), "later\n");
    assert_eq!(world.repo.read("file.txt"), "changed\n");
}

#[tokio::test]
async fn commits_without_a_branch_are_kept() {
    let world = world().await;
    let head = world.repo.git(&["rev-parse", "HEAD"]);
    let look = world.add("look", Start::Commit { commit: head }).await;
    let there = TestRepo::at(&look.path);
    let before = || world.workspace.before_removing(&world.id, &look.id);
    assert!(before().await.unwrap().commits.is_empty());
    there.write("file.txt", "alone\n");
    there.commit("nobody else has this");
    let found = before().await.unwrap();
    assert_eq!(found.commits.len(), 1);
    assert_eq!(found.commits[0].subject, "nobody else has this");
    let done = world
        .workspace
        .remove_tree(&world.id, &look.id, Some(&found.seen));
    done.await.unwrap();
    let backups = world.repo.engine().backups().await.unwrap();
    assert_eq!(backups.len(), 1);
    world
        .repo
        .engine()
        .restore_backup(&backups[0].id)
        .await
        .unwrap();
    let branches = world
        .repo
        .git(&["branch", "--contains", &found.commits[0].id]);
    assert!(!branches.is_empty());
}

#[tokio::test]
async fn some_folders_are_left_alone() {
    let world = world().await;
    assert_eq!(world.refusal(&world.id).await, "tree_main");
    assert_eq!(world.refusal("0123").await, "tree_unknown");

    let entry = world.add("kept", new_branch("kept")).await;
    let lock = |reason: Option<&'static str>| {
        let (workspace, id, tree) = (&world.workspace, &world.id, &entry.id);
        async move { workspace.lock_tree(id, tree, reason).await.unwrap() }
    };
    lock(Some("on a stick\nof mine")).await;
    let locked = world.tree(&entry.id).await.unwrap().locked;
    assert_eq!(locked.as_deref(), Some("on a stick\nof mine"));
    assert_eq!(world.refusal(&entry.id).await, "tree_locked");
    lock(None).await;
    // Without a reason, it is locked as well.
    lock(Some("")).await;
    assert_eq!(world.refusal(&entry.id).await, "tree_locked");
    lock(None).await;
    lock(None).await;
    let main = world.workspace.lock_tree(&world.id, &world.id, Some("no"));
    assert_eq!(main.await.unwrap_err().code, "tree_main");

    // A shell is still open there.
    let shell = world.workspace.open_terminal(&entry.id, 80, 24).unwrap();
    assert_eq!(world.refusal(&entry.id).await, "tree_busy");
    let closed = world.workspace.close_terminal(&entry.id, &shell.id);
    closed.unwrap();
    let look = world.workspace.before_removing(&world.id, &entry.id).await;
    look.unwrap();
}

#[tokio::test]
async fn a_folder_that_is_a_project_already_stays_one() {
    let home = tempfile::tempdir().unwrap();
    let repo = TestRepo::new();
    let beside = repo.path.with_file_name("beside");
    let beside_text = beside.to_str().unwrap();
    repo.git(&["worktree", "add", "-q", "-b", "beside", beside_text]);
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    // It was added first, before the folder in which the repository was made.
    let tree = workspace.add(&beside).await.unwrap();
    let main = workspace.add(&repo.path).await.unwrap();
    assert_eq!(workspace.repos().len(), 2);
    assert!(workspace.all_trees().is_empty());
    let look = workspace.before_removing(&main.id, &tree.id).await;
    assert_eq!(look.unwrap_err().code, "tree_listed");
    // Off the list, it belongs to the other one.
    workspace.remove(&tree.id).unwrap();
    assert_eq!(workspace.all_trees()[0].parent, main.id);
    let look = workspace.before_removing(&main.id, &tree.id).await;
    look.unwrap();
}

#[tokio::test]
async fn forgets_only_what_is_gone() {
    let world = world().await;
    let gone = world.add("gone", new_branch("gone")).await;
    let stick = world.add("stick", new_branch("stick")).await;
    let there = world.add("there", new_branch("there")).await;
    let locked = world
        .workspace
        .lock_tree(&world.id, &stick.id, Some("stick"));
    locked.await.unwrap();
    for entry in [&gone, &stick] {
        std::fs::remove_dir_all(&entry.path).unwrap();
    }
    assert!(world.tree(&gone.id).await.unwrap().missing);
    assert!(world.tree(&stick.id).await.unwrap().missing);
    // Folders that are gone cannot be opened.
    assert_eq!(world.workspace.all_trees().len(), 1);

    let all = [gone.id.clone(), stick.id.clone(), there.id.clone()];
    world.workspace.forget_trees(&world.id, &all).await.unwrap();
    assert!(world.tree(&gone.id).await.is_none());
    assert!(world.tree(&stick.id).await.unwrap().missing);
    assert!(!world.tree(&there.id).await.unwrap().missing);
    assert!(Path::new(&there.path).is_dir());
}

/// The notes of a task are written by hand here. The tests of tasks run them.
#[tokio::test]
async fn what_belongs_to_a_task_is_left_to_it() {
    let world = world().await;
    let base = world.home.path().canonicalize().unwrap();
    let data = &world.workspace.home().data;
    let folder = data.join("worktrees").join(&world.id).join("0123abcd");
    let engine = world.repo.engine();
    engine
        .add_worktree(&folder, &new_branch("task/a"))
        .await
        .unwrap();
    let all = world.workspace.trees(&world.id).await.unwrap();
    let tree = all.last().unwrap().clone();
    assert!(Path::new(&tree.path).starts_with(&base) || cfg!(windows));
    // Nothing is known about a task: left over from one.
    assert_eq!(tree.task, None);
    let look = world.workspace.before_removing(&world.id, &tree.id).await;
    look.unwrap();

    let notes = data.join("tasks").join(&world.id);
    std::fs::create_dir_all(&notes).unwrap();
    std::fs::write(notes.join("0123abcd99.json"), "{ not readable").unwrap();
    let task = world.tree(&tree.id).await.unwrap().task.unwrap();
    assert_eq!(task.title, None);
    assert!(world.workspace.all_trees()[0].task);
    assert_eq!(world.refusal(&tree.id).await, "tree_of_task");
    let locked = world.workspace.lock_tree(&world.id, &tree.id, Some("x"));
    assert_eq!(locked.await.unwrap_err().code, "tree_of_task");
    std::fs::remove_dir_all(&folder).unwrap();
    let gone = [tree.id];
    let forgotten = world.workspace.forget_trees(&world.id, &gone);
    assert_eq!(forgotten.await.unwrap_err().code, "tree_of_task");
}

/// Git would only note that it is there, and the backup would be empty.
#[tokio::test]
async fn does_not_promise_a_backup_of_another_repository() {
    let world = world().await;
    world.repo.write(".gitignore", "build\n");
    world.repo.commit("rules");
    let entry = world.add("tree", new_branch("tree")).await;
    let place = Path::new(&entry.path);
    for inner in ["my tool", "build/deps/库"] {
        std::fs::create_dir_all(place.join(inner)).unwrap();
        TestRepo::at(place.join(inner)).git(&["init", "-q"]);
        std::fs::write(place.join(inner).join("work.txt"), "work\n").unwrap();
    }
    std::fs::write(place.join("new.txt"), "new\n").unwrap();
    let look = world.workspace.before_removing(&world.id, &entry.id).await;
    let look = look.unwrap();
    assert_eq!(look.repositories, ["build/deps/库", "my tool"]);
    assert_eq!(look.changes, ["new.txt"]);

    // One of them has no commit. Git could not add anything next to it.
    let seen = Some(look.seen.as_str());
    let gone = world.workspace.remove_tree(&world.id, &entry.id, seen);
    gone.await.unwrap();
    assert!(!place.exists());
    let backups = world.repo.engine().backups().await.unwrap();
    let new = format!("{}:new.txt", backups[0].commit);
    assert_eq!(world.repo.git(&["show", &new]), "new");
}

#[tokio::test]
async fn keeps_a_folder_that_holds_another_one() {
    let world = world().await;
    world.repo.write(".gitignore", "trees\n");
    world.repo.commit("rules");
    let outer = world.add("outer", new_branch("outer")).await;
    let folder = Path::new(&outer.path).join("trees/inner");
    let inner = world.try_add(&folder, new_branch("inner")).await.unwrap();
    assert_eq!(world.refusal(&outer.id).await, "tree_holds_tree");
    let gone = world.workspace.remove_tree(&world.id, &inner.id, None);
    gone.await.unwrap();
    let gone = world.workspace.remove_tree(&world.id, &outer.id, None);
    gone.await.unwrap();
    assert!(!Path::new(&outer.path).exists());
}

/// The history of a submodule is kept with the folder it was downloaded to.
#[tokio::test]
async fn says_that_submodules_go_away() {
    let world = world().await;
    let part = TestRepo::new();
    let address = part.path.to_str().unwrap();
    let allowed = "protocol.file.allow=always";
    let entry = world.add("tree", new_branch("tree")).await;
    let there = TestRepo::at(&entry.path);
    there.git(&[
        "-c",
        allowed,
        "submodule",
        "add",
        "-q",
        address,
        "parts/one",
    ]);
    there.commit("add a part");
    let look = async || {
        let look = world.workspace.before_removing(&world.id, &entry.id);
        look.await.unwrap()
    };
    // All of it can be downloaded again.
    assert_eq!(look().await.submodules, []);
    let inside = TestRepo::at(there.path.join("parts/one"));
    inside.write("file.txt", "changed\n");
    let look = look().await;
    let lost: Vec<_> = look
        .submodules
        .iter()
        .map(|one| (one.commits, one.files))
        .collect();
    assert_eq!(lost, [(0, 1)]);
    assert_eq!(look.submodules[0].path, "parts/one");
    assert!(look.repositories.is_empty());
    let done = world
        .workspace
        .remove_tree(&world.id, &entry.id, Some(&look.seen));
    done.await.unwrap();
    assert!(!Path::new(&entry.path).exists());
}
