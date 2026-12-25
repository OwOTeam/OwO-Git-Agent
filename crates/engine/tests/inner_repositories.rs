//! An agent can make or clone another repository in the folder it works in.
//! What is in there must not get lost without a word.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::TestRepo;
use common::task_folder::{fixture, folder_of, git};
use owo_git_domain::task::State;
use owo_git_engine::EngineError;
use owo_git_engine::git::Git;
use owo_git_engine::workspace::{Agreed, Task};

const HOLDS: &str = "task_holds_repositories";

/// Another repository with one file in it.
fn other(folder: &Path, name: &str, committed: bool) -> PathBuf {
    let place = folder.join(name);
    std::fs::create_dir_all(&place).unwrap();
    git(&place, &["init", "-q"]);
    std::fs::write(place.join("work.txt"), "hours of work\n").unwrap();
    if committed {
        git(&place, &["add", "work.txt"]);
        git(&place, &["commit", "-q", "-m", "work"]);
    }
    place
}

/// Its first commit can come while the folder is being read.
#[tokio::test]
async fn one_that_is_just_being_made_does_not_hide_the_changes() {
    let all = fixture().await;
    let task = all.ready(true).await;
    let folder = folder_of(&task);
    let mut failed = Vec::new();
    for wait in 0..50 {
        let place = other(&folder, "inner", false);
        let inner = place.clone();
        let agent = std::thread::spawn(move || {
            std::thread::sleep(std::time::Duration::from_millis(wait));
            git(&inner, &["add", "work.txt"]);
            git(&inner, &["commit", "-q", "-m", "work"]);
        });
        let changes = all.workspace.task_changes(&all.id, &task.id).await;
        agent.join().unwrap();
        if let Err(error) = changes {
            failed.push((wait, error.code));
        }
        std::fs::remove_dir_all(place).unwrap();
    }
    assert!(failed.is_empty(), "{failed:?}");
}

fn refused(result: Result<Task, EngineError>, names: &str) {
    let error = result.unwrap_err();
    assert_eq!((error.code, error.detail.as_str()), (HOLDS, names));
}

#[tokio::test]
async fn a_result_waits_until_the_other_repository_is_moved_away() {
    for committed in [true, false] {
        let all = fixture().await;
        let task = all.ready(true).await;
        let folder = folder_of(&task);
        let branch = &task.tree.as_ref().unwrap().branch;
        let inner = other(&folder, "一个/other one", committed);
        let looks = || {
            let status = git(&folder, &["status", "--porcelain", "-uall"]);
            (status, all.repo.git(&["rev-parse", branch]))
        };
        let before = looks();

        // The files of the task can be looked at.
        let changes = all.workspace.task_changes(&all.id, &task.id).await.unwrap();
        assert!(changes.files.iter().any(|file| file.path == "made.txt"));
        let found = all.workspace.task_repositories(&all.id, &task.id);
        assert_eq!(found.await.unwrap(), ["一个/other one"]);
        refused(all.accept(&task).await, "一个/other one");
        assert_eq!(looks(), before, "nothing is staged or committed");
        assert!(inner.join("work.txt").is_file());
        let now = all.workspace.task(&all.id, &task.id).unwrap();
        assert_eq!(now.state, State::Ready);

        std::fs::rename(&inner, all.repo.path.with_file_name("away")).unwrap();
        assert_eq!(all.accept(&task).await.unwrap().state, State::Accepted);
        assert!(!folder.exists());
        let files = all.repo.git(&["ls-tree", "-r", "--name-only", branch]);
        assert_eq!(files, "file.txt\nmade.txt");
    }
}

/// Agents commit as well, and then nothing is left to be staged.
#[tokio::test]
async fn a_note_that_the_agent_committed_counts_too() {
    let all = fixture().await;
    let task = all.ready(true).await;
    let folder = folder_of(&task);
    other(&folder, "inner", true);
    git(&folder, &["add", "--all"]);
    git(&folder, &["commit", "-q", "-m", "by the agent"]);
    refused(all.accept(&task).await, "inner");
    assert!(folder.join("inner/work.txt").is_file());
}

#[tokio::test]
async fn is_deleted_with_the_task_only_after_the_user_has_seen_it() {
    for committed in [true, false] {
        let all = fixture().await;
        let task = all.ready(true).await;
        let folder = folder_of(&task);
        other(&folder, "one", committed);
        refused(all.discard(&task, &[]).await, "one");
        // Another one has come since the user was asked.
        other(&folder, "two", committed);
        refused(all.discard(&task, &["one"]).await, "two");
        assert!(folder.join("one/work.txt").is_file() && folder.join("two/work.txt").is_file());
        assert_eq!(all.repo.git(&["for-each-ref", "refs/owo-backup"]), "");

        let done = all.discard(&task, &["one", "two"]).await.unwrap();
        assert_eq!(done.state, State::Discarded);
        assert!(!folder.exists());
        assert_eq!(all.repo.git(&["branch", "--list", "task/*"]), "");
        // The backup of the changes has all the rest.
        let backups = all.repo.engine().backups().await.unwrap();
        let changes = backups.iter().find(|backup| backup.action == "discard");
        let made = format!("{}:made.txt", changes.unwrap().commit);
        assert_eq!(all.repo.git(&["show", &made]), "x");
    }
}

/// Without a folder of its own, nothing is deleted.
#[tokio::test]
async fn in_the_project_it_is_moved_away_with_everything_in_it() {
    let all = fixture().await;
    all.repo.write(".gitignore", "deps/\n");
    let task = all.ready(false).await;
    other(&all.repo.path, "new/committed", true);
    other(&all.repo.path, "new/empty", false);
    other(&all.repo.path, "deps/ignored", false);
    let found = all.workspace.task_repositories(&all.id, &task.id);
    assert!(found.await.unwrap().is_empty());
    let done = all.discard(&task, &[]).await.unwrap();
    assert_eq!(done.state, State::Discarded);
    assert!(all.repo.path.join("deps/ignored/work.txt").is_file());

    let trash = all.repo.path.join(".git/owo-trash");
    let trash = std::fs::read_dir(trash).unwrap().next().unwrap();
    let trash = trash.unwrap().path();
    for name in ["new/committed", "new/empty"] {
        assert!(!all.repo.path.join(name).exists());
        let text = std::fs::read_to_string(trash.join(name).join("work.txt"));
        assert_eq!(text.unwrap(), "hours of work\n");
        assert!(trash.join(name).join(".git/HEAD").is_file());
    }
    let subject = git(&trash.join("new/committed"), &["log", "--format=%s"]);
    assert_eq!(subject, "work");
}

#[tokio::test]
async fn in_the_project_a_result_with_one_can_be_accepted() {
    let all = fixture().await;
    let task = all.ready(false).await;
    let inner = other(&all.repo.path, "inner", false);
    assert_eq!(all.accept(&task).await.unwrap().state, State::Accepted);
    assert!(inner.join("work.txt").is_file());
}

/// Downloaded packages often are repositories. Git passes over them.
#[tokio::test]
async fn ignored_ones_and_submodules_do_not_stand_in_the_way() {
    let library = TestRepo::new();
    let all = fixture().await;
    all.repo.write(".gitignore", "deps/\n");
    let from = library.path.to_str().unwrap();
    git(
        &all.repo.path,
        &["submodule", "--quiet", "add", from, "lib"],
    );
    all.repo.commit("add a library");
    let task = all.ready(true).await;
    let folder = folder_of(&task);
    git(&folder, &["submodule", "--quiet", "update", "--init"]);
    assert!(folder.join("lib/file.txt").is_file());
    other(&folder, "deps/one", true);
    other(&folder, "deps/two", false);
    let inside = Git::new(&folder).repositories_inside().await.unwrap();
    assert_eq!(inside, ["deps/one", "deps/two"]);
    let own = &all.workspace;
    let stopping = own.task_repositories(&all.id, &task.id).await.unwrap();
    assert!(stopping.is_empty(), "{stopping:?}");
    // Like everything that is ignored, they are named, and can be agreed to.
    let shown = own.task_ignored(&all.id, &task.id).await.unwrap();
    assert_eq!(shown.paths, ["deps/"]);
    let agreed = Agreed {
        ignored: shown.state,
        ..Agreed::default()
    };
    let done = own.accept_task(&all.id, &task.id, "feat: make it", &[], &agreed);
    assert_eq!(done.await.unwrap().state, State::Accepted);
}
