//! The history of a submodule is in the folder of the task, and goes with it.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::task_folder::{fixture, folder_of, git};
use owo_git_domain::submodule::Loss;
use owo_git_domain::task::State;
use owo_git_engine::workspace::Agreed;

const UNPUSHED: &str = "task_holds_submodules";

#[tokio::test]
async fn work_in_a_submodule_has_to_be_pushed_first() {
    let library = TestRepo::new();
    let bare = library.path.with_file_name("library.git");
    let from = bare.to_str().unwrap();
    git(&library.path, &["clone", "-q", "--bare", ".", from]);
    let all = fixture().await;
    let add = ["submodule", "--quiet", "add", from, "libs/图 标"];
    git(&all.repo.path, &add);
    all.repo.commit("add a library");
    let task = all.ready(true).await;
    let folder = folder_of(&task);
    git(&folder, &["submodule", "--quiet", "update", "--init"]);
    let inside = folder.join("libs/图 标");
    let losses = async || {
        let found = all.workspace.task_submodules(&all.id, &task.id);
        found.await.unwrap()
    };
    assert_eq!(losses().await, []);

    // Neither of the two is on a branch that anybody would find again.
    git(&inside, &["commit", "-q", "--allow-empty", "-m", "one"]);
    std::fs::write(inside.join("new.txt"), "new\n").unwrap();
    git(&folder, &["add", "--all"]);
    let expected = losses().await;
    let short: Vec<_> = expected
        .iter()
        .map(|one| (one.path.as_str(), one.commits, one.files))
        .collect();
    assert_eq!(short, [("libs/图 标", 1, 1)]);
    let error = all.accept(&task).await.unwrap_err();
    assert_eq!(
        (error.code, error.detail.as_str()),
        (UNPUSHED, "libs/图 标")
    );
    let error = all.discard(&task, &["libs/图 标"]).await.unwrap_err();
    assert_eq!(error.code, UNPUSHED);
    assert!(inside.join("new.txt").is_file());

    // The user has seen one commit. Now there are two.
    git(&inside, &["commit", "-q", "--allow-empty", "-m", "two"]);
    let agreed = Agreed {
        submodules: expected,
        ..Agreed::default()
    };
    let error = all.workspace.discard_task(&all.id, &task.id, &agreed);
    assert_eq!(error.await.unwrap_err().code, UNPUSHED);

    std::fs::remove_file(inside.join("new.txt")).unwrap();
    git(&inside, &["push", "-q", "origin", "HEAD:refs/heads/new"]);
    assert_eq!(losses().await, []);
    let pushed = git(&inside, &["rev-parse", "HEAD"]);
    assert_eq!(all.accept(&task).await.unwrap().state, State::Accepted);
    let branch = &task.tree.as_ref().unwrap().branch;
    let noted = all
        .repo
        .git(&["rev-parse", &format!("{branch}:libs/图 标")]);
    assert_eq!(noted, pushed);
}

#[tokio::test]
async fn a_submodule_can_be_given_up_with_the_task() {
    let library = TestRepo::new();
    let all = fixture().await;
    let from = library.path.to_str().unwrap();
    let task = all.ready(true).await;
    let folder = folder_of(&task);
    // Made by the task, and its folder is gone again. The history is not.
    git(&folder, &["submodule", "--quiet", "add", from, "lib"]);
    let inside = folder.join("lib");
    git(&inside, &["switch", "-q", "-c", "mine"]);
    git(&inside, &["commit", "-q", "--allow-empty", "-m", "one"]);
    std::fs::write(inside.join("file.txt"), "changed\n").unwrap();
    git(&inside, &["stash", "-q"]);
    std::fs::remove_dir_all(&inside).unwrap();
    let found = all.workspace.task_submodules(&all.id, &task.id);
    let found = found.await.unwrap();
    // A stash is made of two commits.
    let short: Vec<_> = found.iter().map(|one| (one.commits, one.files)).collect();
    assert_eq!(short, [(3, 0)]);
    let agreed = Agreed {
        submodules: found,
        ..Agreed::default()
    };
    let done = all.workspace.discard_task(&all.id, &task.id, &agreed);
    assert_eq!(done.await.unwrap().state, State::Discarded);
    assert!(!folder.exists());
}

/// Nobody can push these, so the user may agree. Not to anything else.
#[tokio::test]
async fn ignored_files_of_a_submodule_are_named_before_they_go() {
    let library = TestRepo::new();
    library.write(".gitignore", ".env\n");
    library.commit("rules");
    let bare = library.path.with_file_name("library.git");
    let from = bare.to_str().unwrap();
    git(&library.path, &["clone", "-q", "--bare", ".", from]);
    let all = fixture().await;
    git(
        &all.repo.path,
        &["submodule", "--quiet", "add", from, "lib"],
    );
    all.repo.commit("add a library");
    let task = all.ready(true).await;
    let folder = folder_of(&task);
    git(&folder, &["submodule", "--quiet", "update", "--init"]);
    let inside = folder.join("lib");
    std::fs::write(inside.join(".env"), "KEY=1\n").unwrap();
    let losses = async || {
        let found = all.workspace.task_submodules(&all.id, &task.id);
        found.await.unwrap()
    };
    let accept = async |agreed: &[Loss]| {
        let agreed = Agreed {
            submodules: agreed.to_vec(),
            ..Agreed::default()
        };
        let done = all
            .workspace
            .accept_task(&all.id, &task.id, "feat: make it", &[], &agreed);
        done.await.map(|task| task.state)
    };
    let shown = losses().await;
    assert_eq!(shown[0].ignored, [".env"]);
    assert!(shown[0].is_ignored_only());
    assert_eq!(accept(&[]).await.unwrap_err().code, UNPUSHED);

    // Work that came later is not covered, and neither is it by agreeing to it.
    git(&inside, &["commit", "-q", "--allow-empty", "-m", "one"]);
    assert_eq!(accept(&shown).await.unwrap_err().code, UNPUSHED);
    let more = losses().await;
    assert_eq!(accept(&more).await.unwrap_err().code, UNPUSHED);
    assert!(inside.join(".env").is_file());

    git(&inside, &["reset", "-q", "--hard", "HEAD~1"]);
    let shown = losses().await;
    assert_eq!(accept(&shown).await.unwrap(), State::Accepted);
    assert!(!folder.exists());
}

#[tokio::test]
async fn only_a_tag_keeps_a_detached_commit_after_the_folder_is_gone() {
    let all = fixture().await;
    let library = TestRepo::new();
    library.git(&["tag", "published"]);
    let task = all.ready(true).await;
    let folder = folder_of(&task);
    git(
        &folder,
        &["submodule", "add", library.path.to_str().unwrap(), "lib"],
    );
    let inside = folder.join("lib");
    let losses = async || {
        all.workspace
            .task_submodules(&all.id, &task.id)
            .await
            .unwrap()
    };
    git(&inside, &["switch", "--detach", "published"]);
    assert!(losses().await.is_empty());
    git(&inside, &["commit", "--allow-empty", "-m", "private"]);
    git(&inside, &["tag", "--no-sign", "local"]);
    git(&inside, &["switch", "--detach", "published"]);
    let shown = losses().await;
    assert_eq!(shown[0].commits, 1);
    git(&inside, &["tag", "another", "local"]);
    let now = losses().await;
    assert_eq!(now[0].commits, 1);
    assert_ne!(shown[0].state, now[0].state);

    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(losses().await[0].commits, 1);
    assert_eq!(all.discard(&task, &[]).await.unwrap_err().code, UNPUSHED);
}

#[tokio::test]
async fn removing_the_task_folder_does_not_consent_to_losing_submodule_history() {
    let all = fixture().await;
    let library = TestRepo::new();
    let task = all.ready(true).await;
    let folder = folder_of(&task);
    git(
        &folder,
        &["submodule", "add", library.path.to_str().unwrap(), "lib"],
    );
    git(
        &folder.join("lib"),
        &["commit", "--allow-empty", "-m", "only here"],
    );
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(all.discard(&task, &[]).await.unwrap_err().code, UNPUSHED);
    let submodules = all
        .workspace
        .task_submodules(&all.id, &task.id)
        .await
        .unwrap();
    assert_eq!(submodules[0].commits, 1);
    all.workspace
        .discard_task(
            &all.id,
            &task.id,
            &Agreed {
                submodules,
                ..Default::default()
            },
        )
        .await
        .unwrap();
}
