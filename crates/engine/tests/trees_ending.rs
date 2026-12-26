//! How further folders of a repository go away, and what is kept. All of them are temporary.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::TestRepo;
use common::trees::{new_branch, world};
use owo_git_engine::git::Start;
use owo_git_engine::store::Home;
use owo_git_engine::true_path::true_path;
use owo_git_engine::workspace::Workspace;

#[tokio::test]
async fn what_is_deleted_comes_back_from_a_backup() {
    let world = world().await;
    world.repo.write(".gitignore", "*.log\nnode_modules/\n");
    world.repo.commit("rules");
    let entry = world.add("work", new_branch("work")).await;
    let place = Path::new(&entry.path);
    // Nobody misses these.
    std::fs::create_dir(place.join("node_modules")).unwrap();
    std::fs::write(place.join("node_modules/x.js"), "x\n").unwrap();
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
    let done = world.workspace.forget_trees(&world.id, &all, None);
    done.await.unwrap();
    assert!(world.tree(&gone.id).await.is_none());
    assert!(world.tree(&stick.id).await.unwrap().missing);
    assert!(!world.tree(&there.id).await.unwrap().missing);
    assert!(Path::new(&there.path).is_dir());
}

/// Git writes down the way to a folder as it was given. Windows also has short
/// names for folders, which only shows after the folder is gone.
#[cfg(unix)]
#[tokio::test]
async fn a_folder_behind_a_link_is_the_same_after_it_is_gone() {
    let world = world().await;
    let (link, there) = (
        world.home.path().join("link"),
        world.home.path().join("there"),
    );
    let folder = link.join("work").display().to_string();
    world
        .repo
        .git(&["worktree", "add", "-q", "-b", "work", &folder]);
    std::fs::rename(&link, &there).unwrap();
    std::os::unix::fs::symlink(&there, &link).unwrap();
    let before = world.workspace.trees(&world.id).await.unwrap();
    std::fs::remove_dir_all(there.join("work")).unwrap();
    let after = world.workspace.trees(&world.id).await.unwrap();
    assert!(after[1].missing);
    assert_eq!(
        (&after[1].id, &after[1].path),
        (&before[1].id, &before[1].path)
    );
}

/// Its files are there, but Git does not know any more whose they are.
#[tokio::test]
async fn forgets_a_folder_that_lost_its_link() {
    let world = world().await;
    let loose = world.add("loose", new_branch("loose")).await;
    let stick = world.add("stick", new_branch("stick")).await;
    std::fs::remove_file(Path::new(&loose.path).join(".git")).unwrap();
    std::fs::remove_dir_all(&stick.path).unwrap();
    let tree = world.tree(&loose.id).await.unwrap();
    assert!(tree.missing && tree.loose);
    assert!(!world.tree(&stick.id).await.unwrap().loose);
    assert_eq!(world.refusal(&loose.id).await, "folder_missing");

    let gone = [loose.id.clone()];
    let done = world.workspace.forget_trees(&world.id, &gone, None);
    done.await.unwrap();
    assert!(world.tree(&loose.id).await.is_none());
    assert!(Path::new(&loose.path).join("file.txt").is_file());
    // Only the one that was meant.
    assert!(world.tree(&stick.id).await.unwrap().missing);
    let branch = world.repo.git(&["branch", "--list", "loose"]);
    assert_eq!(branch, "loose");
}

/// The end of a task whose folder Git does not know must not touch the others.
#[tokio::test]
async fn deleting_an_unknown_folder_forgets_no_other_one() {
    let world = world().await;
    let stick = world.add("stick", new_branch("stick")).await;
    std::fs::remove_dir_all(&stick.path).unwrap();
    let unknown = world.repo.path.with_file_name("unknown");
    let engine = world.repo.engine();
    engine.remove_worktree(&unknown).await.unwrap();
    assert!(world.tree(&stick.id).await.unwrap().missing);
}

#[tokio::test]
async fn says_that_there_are_more_commits_than_shown() {
    let world = world().await;
    let head = world.repo.head();
    let look = world.add("look", Start::Commit { commit: head }).await;
    let there = TestRepo::at(&look.path);
    for number in [50, 51] {
        let missing = number
            - there
                .git(&["rev-list", "--count", "main..HEAD"])
                .parse::<i32>()
                .unwrap();
        for _ in 0..missing {
            there.git(&["commit", "-q", "--allow-empty", "-m", "alone"]);
        }
        let found = world.workspace.before_removing(&world.id, &look.id).await;
        let found = found.unwrap();
        assert_eq!((found.commits.len(), found.more_commits), (50, number > 50));
    }
}

/// The notes of a task are written by hand here. The tests of tasks run them.
#[tokio::test]
async fn what_belongs_to_a_task_is_left_to_it() {
    let world = world().await;
    let base = true_path(world.home.path()).unwrap();
    let data = &world.workspace.home().data;
    let folder = data.join("worktrees").join(&world.id).join("0123abcd");
    let engine = world.repo.engine();
    engine
        .add_worktree(&folder, &new_branch("task/a"))
        .await
        .unwrap();
    let all = world.workspace.trees(&world.id).await.unwrap();
    let tree = all.last().unwrap().clone();
    assert!(Path::new(&tree.path).starts_with(&base));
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
    // The others in the list are forgotten all the same, whatever the order.
    std::fs::remove_dir_all(&folder).unwrap();
    let other = world.add("other", new_branch("other")).await;
    std::fs::remove_dir_all(&other.path).unwrap();
    let gone = [tree.id.clone(), other.id.clone()];
    let look = world.workspace.before_forgetting(&world.id, &gone).await;
    assert_eq!(look.unwrap().trees, gone[1..]);
    let done = world.workspace.forget_trees(&world.id, &gone, None);
    done.await.unwrap();
    assert!(world.tree(&tree.id).await.unwrap().missing);
    assert!(world.tree(&other.id).await.is_none());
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
