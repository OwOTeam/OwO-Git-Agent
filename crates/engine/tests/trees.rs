//! Several folders of one repository. All of them are temporary.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};
use std::time::Duration;

use common::TestRepo;
use common::trees::{new_branch, world};
use owo_git_domain::model::{AiPolicy, RepoEntry};
use owo_git_domain::visits::Visitor;
use owo_git_engine::git::{Git, Start};
use owo_git_engine::workspace::Caller;
use serde_json::json;

#[tokio::test]
async fn a_branch_can_be_open_in_a_folder_of_its_own() {
    let world = world().await;
    world.repo.git(&["branch", "other"]);
    let start = Start::Branch {
        name: "other".to_owned(),
        remote: false,
    };
    let entry = world.add("other", start.clone()).await;
    assert!(entry.path.ends_with("other 副本 é"));

    // It belongs to the project and is none itself.
    assert_eq!(world.workspace.repos().len(), 1);
    let open = world.workspace.all_trees();
    assert_eq!(open.len(), 1);
    assert_eq!(open[0].parent, world.id);
    assert_eq!(open[0].project, entry);
    assert_eq!(open[0].branch.as_deref(), Some("other"));
    assert!(!open[0].task);
    let again = world.workspace.add(Path::new(&entry.path)).await.unwrap();
    assert_eq!(again, entry);
    assert_eq!(world.workspace.repos().len(), 1);

    // It can be used like a project.
    std::fs::write(Path::new(&entry.path).join("new.txt"), "1\n").unwrap();
    let there = world.workspace.git(&entry.id).unwrap();
    assert_eq!(there.status().await.unwrap().changed_files(), 1);
    let trees = world.workspace.trees(&world.id).await.unwrap();
    assert!(trees[0].main && trees[0].listed && trees[0].id == world.id);
    assert_eq!(trees[1].changed, Some(1));
    // The same from there.
    let from_there = world.workspace.trees(&entry.id).await.unwrap();
    assert_eq!(from_there, trees);

    // Git opens a branch only once, and the list says where.
    let twice = world.try_add(&world.beside("twice"), start).await;
    assert_eq!(twice.unwrap_err(), "git_used_by_worktree");
    let branches = world.workspace.branches(&world.id).await.unwrap();
    let place = |name: &str| {
        let found = branches.iter().find(|one| one.branch.name == name);
        found.unwrap().elsewhere.clone().map(|place| place.id)
    };
    assert_eq!(place("other"), Some(entry.id.clone()));
    assert_eq!(place("main"), None);
    let branches = world.workspace.branches(&entry.id).await.unwrap();
    let main = branches.iter().find(|one| one.branch.name == "main");
    let main = main.unwrap().elsewhere.clone().unwrap();
    assert_eq!(main.id, world.id);
    let deleted = world.repo.engine().delete_branch("other", true).await;
    assert_eq!(deleted.unwrap_err().code, "git_used_by_worktree");

    // Nobody can go there any more, but Git still keeps the branch for it.
    std::fs::remove_dir_all(&entry.path).unwrap();
    let branches = world.workspace.branches(&world.id).await.unwrap();
    let other = branches.iter().find(|one| one.branch.name == "other");
    assert!(other.unwrap().elsewhere.as_ref().unwrap().missing && !main.missing);
}

#[tokio::test]
async fn starts_from_a_commit_a_new_branch_or_a_remote_one() {
    let world = world().await;
    let remote = world.repo.with_remote();
    world.repo.git(&["branch", "theirs"]);
    world.repo.git(&["push", "-q", "origin", "theirs"]);
    world.repo.git(&["branch", "-D", "theirs"]);
    assert!(remote.is_dir());
    let first = world.repo.git(&["rev-parse", "HEAD"]);
    world.repo.write("file.txt", "later\n");
    world.repo.commit("later");

    let start = Start::New {
        name: "from/first".to_owned(),
        start: Some(first.clone()),
    };
    let new = world.add("new", start).await;
    let status = Git::new(&new.path).status().await.unwrap();
    assert_eq!(status.branch.as_deref(), Some("from/first"));
    assert_eq!(status.head, Some(first.clone()));

    let start = Start::Commit {
        commit: first.clone(),
    };
    let look = world.add("look", start).await;
    let status = Git::new(&look.path).status().await.unwrap();
    assert_eq!((status.branch, status.head), (None, Some(first)));

    let start = Start::Branch {
        name: "origin/theirs".to_owned(),
        remote: true,
    };
    let theirs = world.add("theirs", start).await;
    let status = Git::new(&theirs.path).status().await.unwrap();
    assert_eq!(status.branch.as_deref(), Some("theirs"));
    assert_eq!(status.upstream.as_deref(), Some("origin/theirs"));
}

#[tokio::test]
async fn only_free_places_are_used() {
    let world = world().await;
    let full = world.beside("full");
    std::fs::create_dir(&full).unwrap();
    std::fs::write(full.join("mine.txt"), "x").unwrap();
    let taken = world.try_add(&full, new_branch("a")).await;
    assert_eq!(taken.unwrap_err(), "tree_folder_taken");
    assert_eq!(std::fs::read(full.join("mine.txt")).unwrap(), b"x");
    let relative = world.try_add(Path::new("somewhere"), new_branch("a")).await;
    assert_eq!(relative.unwrap_err(), "folder_missing");

    // Inside of the project it would show up as something to commit.
    let within = world.repo.path.join("trees").join("a");
    let inside = world.try_add(&within, new_branch("a")).await;
    assert_eq!(inside.unwrap_err(), "tree_inside");
    assert!(!within.exists() && !world.repo.path.join("trees").exists());
    // No branch is left behind either.
    assert_eq!(world.repo.git(&["branch", "--list", "a"]), "");
    let storage = world.repo.path.join(".git").join("a");
    let storage = world.try_add(&storage, new_branch("a")).await;
    assert_eq!(storage.unwrap_err(), "tree_inside");

    // Unless the project ignores the place.
    world.repo.write(".gitignore", "/trees/\n");
    let entry = world.try_add(&within, new_branch("a")).await.unwrap();
    assert!(world.tree(&entry.id).await.is_some());

    // An empty folder is as good as none.
    let empty = world.beside("empty");
    std::fs::create_dir(&empty).unwrap();
    world.try_add(&empty, new_branch("b")).await.unwrap();

    let suggested = world.workspace.suggest_tree(&world.id, "fix/a b").await;
    let suggested = PathBuf::from(suggested.unwrap());
    assert_eq!(suggested.parent(), world.repo.path.parent());
    std::fs::create_dir(&suggested).unwrap();
    let next = world.workspace.suggest_tree(&world.id, "fix/a b").await;
    assert_ne!(PathBuf::from(next.unwrap()), suggested);
}

#[cfg(unix)]
#[tokio::test]
async fn a_folder_that_cannot_be_written_to_leaves_no_branch() {
    use std::os::unix::fs::PermissionsExt;
    let world = world().await;
    let closed = world.beside("closed");
    std::fs::create_dir(&closed).unwrap();
    let rights = |mode| std::fs::Permissions::from_mode(mode);
    std::fs::set_permissions(&closed, rights(0o555)).unwrap();
    // The administrator may write everywhere.
    let may_write = std::fs::write(closed.join("probe"), "").is_ok();
    let made = world.try_add(&closed.join("a"), new_branch("a")).await;
    std::fs::set_permissions(&closed, rights(0o755)).unwrap();
    if !may_write {
        assert!(made.is_err());
        assert_eq!(world.repo.git(&["branch", "--list", "a"]), "");
    }
}

#[tokio::test]
async fn settings_and_notes_belong_to_the_project() {
    let world = world().await;
    let entry = world.add("tree", new_branch("tree")).await;
    assert_eq!(entry.ai_policy, AiPolicy::Ask);
    let changed = RepoEntry {
        ai_policy: AiPolicy::Allow,
        name: "something else".to_owned(),
        ..entry.clone()
    };
    let changed = world.workspace.update(changed).unwrap();
    assert_eq!((changed.id, changed.path), (entry.id.clone(), entry.path));
    let project = world.workspace.repo(&world.id).unwrap();
    assert_eq!(project.ai_policy, AiPolicy::Allow);
    assert_eq!(project.name, "repo");
    // It is not on the list, so it cannot be taken off.
    let removed = world.workspace.remove(&entry.id);
    assert_eq!(removed.unwrap_err().code, "unknown_project");

    let mark = |id: &str| owo_git_engine::workspace::Mark {
        id: id.to_owned(),
        path: "file.txt".to_owned(),
        kind: owo_git_domain::secrets::Kind::PrivateKey,
        at: String::new(),
    };
    let marked = world
        .workspace
        .mark_not_secret(&entry.id, vec![mark("one")]);
    marked.await.unwrap();
    let known = world.workspace.not_secret(&world.id).unwrap();
    assert_eq!(known.len(), 1);
    assert_eq!(world.workspace.not_secret(&entry.id).unwrap(), known);
}

#[tokio::test]
async fn folders_of_a_repository_wait_for_each_other() {
    let world = world().await;
    let entry = world.add("tree", new_branch("tree")).await;
    let other = TestRepo::new();
    let other_id = world.workspace.add(&other.path).await.unwrap().id;
    let (_git, guard) = world.workspace.git_exclusive(&world.id).await.unwrap();
    let soon = |id: String| {
        let workspace = &world.workspace;
        async move {
            let wait = Duration::from_millis(200);
            let got = tokio::time::timeout(wait, workspace.git_exclusive(&id)).await;
            got.is_ok()
        }
    };
    assert!(!soon(entry.id.clone()).await);
    assert!(soon(other_id).await);
    // Contact with a server does not hold it up.
    world.workspace.git_with_remote(&entry.id).await.unwrap();
    drop(guard);
    assert!(soon(entry.id).await);
}

/// An agent works in any folder of the project, with the permission of the project.
#[tokio::test]
async fn tools_know_the_project_of_a_folder() {
    let world = world().await;
    let entry = world.add("tree", new_branch("tree")).await;
    let project = world.workspace.repo(&world.id).unwrap();
    let allowed = RepoEntry {
        ai_policy: AiPolicy::Allow,
        ..project
    };
    world.workspace.update(allowed).unwrap();
    let there = json!({ "folder": Path::new(&entry.path).join("deeper") });
    let agent = Caller::Outside(Visitor::default());
    let workspace = std::sync::Arc::new(world.workspace);
    let status = workspace.use_tool(&agent, "project_status", &there);
    let status = status.await.unwrap();
    assert!(status.contains("\"branch\": \"tree\""), "{status}");
}
