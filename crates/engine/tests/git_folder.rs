//! Commands that lead into the folder of Git, and `checkout` with a file.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::os::unix::fs::symlink;
use std::path::PathBuf;

use common::TestRepo;
use owo_git_domain::git_command::Operation;
use owo_git_engine::git::{Git, Reach, Wish};

fn args(line: &str) -> Vec<String> {
    line.split(' ').map(str::to_owned).collect()
}

/// Links into the folder of Git, and out of the project.
fn repo() -> TestRepo {
    let repo = TestRepo::new();
    std::fs::create_dir(repo.path.join("web")).unwrap();
    repo.write("web/a.txt", "a\n");
    symlink(".git", repo.path.join("link")).unwrap();
    symlink("../link/hooks", repo.path.join("web/far")).unwrap();
    symlink(repo.path.with_file_name("outside"), repo.path.join("out")).unwrap();
    symlink(repo.path.join("web"), repo.path.join("same")).unwrap();
    std::fs::create_dir(repo.path.with_file_name("outside")).unwrap();
    repo.commit("links");
    repo
}

#[tokio::test]
async fn follows_links_as_the_system_does() {
    let repo = repo();
    let git = repo.engine();
    for (line, expected) in [
        ("mv file.txt new.txt", Reach::Project),
        ("mv link other", Reach::Project),
        ("restore origin/main", Reach::Project),
        ("mv file.txt link/x", Reach::GitFolder),
        ("mv file.txt link/", Reach::GitFolder),
        ("mv file.txt web/far/x", Reach::GitFolder),
        ("mv file.txt web/../link/x", Reach::GitFolder),
        ("restore -- link/config", Reach::GitFolder),
        ("rm --cached web/far/x", Reach::GitFolder),
        ("mv file.txt out/x", Reach::Elsewhere),
        ("mv file.txt ../outside/x", Reach::Elsewhere),
        // In the copy, this link still leads into the project itself.
        ("mv file.txt same/x", Reach::Elsewhere),
    ] {
        assert_eq!(
            git.reach(&repo.path, &args(line)).await.unwrap(),
            expected,
            "{line}"
        );
    }
    let web = repo.path.join("web");
    assert_eq!(
        git.reach(&web, &args("mv a.txt far/x")).await.unwrap(),
        Reach::GitFolder
    );
    assert_eq!(
        git.reach(&web, &args("mv a.txt ../b.txt")).await.unwrap(),
        Reach::Project
    );

    // Of a work tree, both folders count. One that lies in such a folder works.
    repo.git(&["worktree", "add", "-q", ".git/trees/topic"]);
    let tree = repo.path.join(".git/trees/topic");
    let git = Git::new(&tree);
    assert_eq!(
        git.reach(&tree, &args("mv file.txt b.txt")).await.unwrap(),
        Reach::Project
    );
    let hooks = repo.path.join(".git/hooks/x");
    let line = format!("mv file.txt {}", hooks.display());
    assert_eq!(
        git.reach(&tree, &args(&line)).await.unwrap(),
        Reach::GitFolder
    );
}

/// What reaches the project from somewhere else can be neither shown nor kept.
#[tokio::test]
async fn a_command_comes_from_a_folder_of_the_project() {
    let repo = repo();
    let further = repo.path.with_file_name("further");
    let place = further.to_str().unwrap();
    repo.git(&["worktree", "add", "-q", "-b", "topic", place]);
    let other = TestRepo::new();
    let own = format!("--git-dir={}", repo.path.join(".git").display());
    let top = format!("--work-tree={}", repo.path.display());
    let git = repo.engine();
    let web = repo.path.join("web");
    for (folder, words, expected) in [
        (&repo.path, vec!["reset"], false),
        (&web, vec!["reset"], false),
        (&web, vec!["-C", "..", "reset"], false),
        (&repo.path, vec!["--git-dir=.git", "reset"], false),
        (&other.path, vec![&own, &top, "reset"], false),
        // Another repository, and another folder of this one.
        (&other.path, vec!["reset"], false),
        (&further, vec!["reset"], false),
        (&repo.path, vec!["-C", ".git", "reset"], true),
        (
            &repo.path,
            vec!["-C", ".git/worktrees/further", "reset"],
            true,
        ),
        (&web, vec!["--git-dir=../.git", "reset"], true),
        (&other.path, vec![&own, "reset"], true),
        (&further, vec![&own, "reset"], true),
    ] {
        let wish = Wish {
            args: words.iter().map(|word| (*word).to_owned()).collect(),
            folder: folder.clone(),
            input: Vec::new(),
            editor: false,
        };
        let found = git.is_misplaced(&wish).await;
        assert_eq!(found, expected, "{words:?} in {}", folder.display());
    }
}

#[tokio::test]
async fn a_rehearsal_leaves_the_folder_of_git_alone() {
    let repo = repo();
    let config = repo.read(".git/config");
    for line in [
        "mv file.txt .git/config",
        "mv -f file.txt .git/config",
        "mv file.txt link/x",
        "mv file.txt same/x",
        "mv file.txt out/x",
    ] {
        let wish = Wish {
            args: args(line),
            folder: repo.path.clone(),
            input: Vec::new(),
            editor: false,
        };
        let rehearsal = repo.engine().rehearse_wish(&wish).await.unwrap().unwrap();
        assert_eq!(rehearsal.unknown.as_deref(), Some("unfamiliar"), "{line}");
        assert_eq!(rehearsal.before, rehearsal.after);
    }
    assert_eq!(repo.read(".git/config"), config);
    let there = |place: PathBuf| std::fs::read_dir(place).unwrap().count();
    assert_eq!(there(repo.path.with_file_name("outside")), 0);
    assert_eq!(there(repo.path.join("web")), 2);
}

#[tokio::test]
async fn a_name_can_be_a_branch_or_a_file() {
    let repo = repo();
    repo.git(&["branch", "topic"]);
    repo.with_remote();
    repo.git(&["update-ref", "refs/remotes/origin/theirs", "HEAD"]);
    std::fs::remove_file(repo.path.join("web/a.txt")).unwrap();
    for (line, expected) in [
        ("checkout topic", Operation::Switch),
        ("checkout HEAD~1", Operation::Switch),
        ("checkout theirs", Operation::Switch),
        ("checkout -", Operation::Switch),
        ("checkout -b file.txt", Operation::Switch),
        ("switch file.txt", Operation::Switch),
        ("checkout file.txt", Operation::Restore),
        ("checkout -q file.txt", Operation::Restore),
        // It is gone, and this brings it back.
        ("checkout web/a.txt", Operation::Restore),
    ] {
        let args = args(line);
        let found = repo.engine().operation_of(&args, Operation::Switch).await;
        assert_eq!(found, expected, "{line}");
    }
}
