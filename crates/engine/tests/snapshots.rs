//! What an agent changes can be seen and taken back.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_engine::git::Start;

/// Staged, changed and new files next to each other.
fn busy() -> TestRepo {
    let repo = TestRepo::new();
    repo.write("staged.txt", "staged\n");
    repo.git(&["add", "staged.txt"]);
    repo.write("file.txt", "a\nmine\nc\n");
    repo.write("new.txt", "new\n");
    repo
}

#[tokio::test]
async fn a_snapshot_changes_nothing() {
    let repo = busy();
    let before = repo.git(&["status", "--porcelain"]);
    let beginning = repo.engine().begin("t").await.unwrap();
    assert_eq!(repo.git(&["status", "--porcelain"]), before);
    assert_eq!(repo.git(&["log", "--oneline", "main"]).lines().count(), 1);
    let show = |file: &str| repo.git(&["show", &format!("{}:{file}", beginning.files)]);
    assert_eq!(show("new.txt"), "new");
    assert_eq!(show("file.txt"), "a\nmine\nc");
}

#[tokio::test]
async fn everything_an_agent_did_can_be_taken_back() {
    let repo = busy();
    let before = repo.git(&["status", "--porcelain"]);
    let head = repo.head();
    let git = repo.engine();
    let beginning = git.begin("t").await.unwrap();

    // It changes, deletes, adds, commits and changes again.
    repo.write("file.txt", "all\ndifferent\n");
    std::fs::remove_file(repo.path.join("new.txt")).unwrap();
    repo.write("deep/er/added.txt", "x\n");
    repo.commit("by the agent");
    repo.write("staged.txt", "broken\n");
    repo.write("later.txt", "x\n");

    git.take_back(&beginning).await.unwrap();
    assert_eq!(repo.git(&["status", "--porcelain"]), before);
    assert_eq!(repo.head(), head);
    assert_eq!(repo.read("file.txt"), "a\nmine\nc\n");
    assert_eq!(repo.read("new.txt"), "new\n");
    assert_eq!(repo.read("staged.txt"), "staged\n");
    assert!(!repo.path.join("later.txt").exists());
    // There is a way back, also to the commit.
    let backups = git.backups().await.unwrap();
    let actions: Vec<_> = backups
        .iter()
        .map(|backup| backup.action.as_str())
        .collect();
    assert_eq!(actions, ["task", "discard"]);
    let commit = &backups[0].commit;
    assert_eq!(
        repo.git(&["log", "-1", "--format=%s", commit]),
        "by the agent"
    );
}

/// Git only notes seconds. If a file is as old as the index, it reads the file
/// again, because it may have changed within that second.
#[tokio::test]
async fn a_change_of_the_same_size_within_a_second_is_taken_back() {
    let repo = TestRepo::new();
    repo.git(&["config", "core.trustctime", "false"]);
    let then = std::time::SystemTime::now() - std::time::Duration::from_secs(60);
    let make_old = |file: &str| {
        let path = repo.path.join(file);
        let file = std::fs::File::options().write(true).open(path).unwrap();
        file.set_modified(then).unwrap();
    };
    make_old("file.txt");
    repo.git(&["add", "file.txt"]);
    make_old(".git/index");
    let git = repo.engine();
    let beginning = git.begin("t").await.unwrap();

    repo.write("file.txt", "a\nX\nc\n");
    make_old("file.txt");
    git.take_back(&beginning).await.unwrap();

    assert_eq!(repo.read("file.txt"), "a\nb\nc\n");
    let backup = &git.backups().await.unwrap()[0].commit;
    let kept = repo.git(&["show", &format!("{backup}:file.txt")]);
    assert_eq!(kept, "a\nX\nc");
}

#[tokio::test]
async fn refuses_when_another_branch_is_checked_out() {
    let repo = busy();
    let git = repo.engine();
    let beginning = git.begin("t").await.unwrap();
    repo.git(&["switch", "-q", "-c", "other"]);
    let error = git.take_back(&beginning).await.unwrap_err();
    assert_eq!(
        (error.code, error.detail.as_str()),
        ("task_other_branch", "main")
    );
}

#[tokio::test]
async fn works_before_the_first_commit() {
    let repo = TestRepo::empty();
    repo.write("a.txt", "a\n");
    let git = repo.engine();
    let beginning = git.begin("t").await.unwrap();
    repo.write("a.txt", "b\n");
    repo.write("b.txt", "b\n");
    git.take_back(&beginning).await.unwrap();
    assert_eq!(repo.read("a.txt"), "a\n");
    assert!(!repo.path.join("b.txt").exists());
}

#[tokio::test]
async fn a_worktree_comes_and_goes() {
    let repo = busy();
    let git = repo.engine();
    let folder = repo.path.with_file_name("trees").join("one");
    let start = Start::New {
        name: "task/one".to_owned(),
        start: None,
    };
    git.add_worktree(&folder, &start).await.unwrap();
    assert!(folder.join("file.txt").is_file() && !folder.join("new.txt").exists());
    std::fs::write(folder.join("rest.txt"), "x").unwrap();
    git.remove_worktree(&folder).await.unwrap();
    assert!(!folder.exists());
    assert_eq!(repo.git(&["branch", "--list", "task/one"]), "task/one");
    // Again, after it is gone.
    git.remove_worktree(&folder).await.unwrap();
    // The project itself is never removed.
    git.remove_worktree(&repo.path).await.unwrap();
    assert!(repo.path.is_dir());
}

/// What is ignored by now is not in the backup, so its content goes aside.
#[tokio::test]
async fn a_file_that_became_ignored_is_not_lost_when_taking_back() {
    let repo = TestRepo::new();
    let git = repo.engine();
    let beginning = git.begin("t1").await.unwrap();
    repo.write(".gitignore", "file.txt\n");
    repo.git(&["rm", "-q", "--cached", "file.txt"]);
    repo.commit("ignore it");
    repo.write("file.txt", "written later\n");
    git.take_back(&beginning).await.unwrap();
    assert_eq!(repo.read("file.txt"), "a\nb\nc\n");
    let trash = std::fs::read_dir(repo.path.join(".git/owo-trash")).unwrap();
    let mut kept = trash.map(|entry| entry.unwrap().path().join("file.txt"));
    let kept = kept.find(|file| file.is_file()).unwrap();
    assert_eq!(std::fs::read_to_string(kept).unwrap(), "written later\n");
}
