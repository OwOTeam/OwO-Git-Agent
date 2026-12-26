//! Work that Git does not ignore, and that no backup has: in a further folder,
//! and in another repository inside of the project. Git itself is the judge:
//! each command runs for real in the end.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::Write;
use std::process::{Command, Stdio};

use common::TestRepo;
use common::ignored::*;
use common::lost::*;
use owo_git_engine::git::Wish;

#[tokio::test]
async fn a_further_folder_with_work_in_it() {
    let repo = start();
    let folder = repo.path.with_file_name("further");
    let place = folder.to_str().unwrap();
    let there = TestRepo::at(&folder);
    for (prepare, names) in [
        (
            &(|| there.write("file.txt", "changed\n")) as &dyn Fn(),
            "file.txt",
        ),
        (&|| there.write("new.txt", "new\n"), "new.txt"),
        (
            &|| {
                there.write("staged.txt", "staged\n");
                there.git(&["add", "staged.txt"]);
                there.write(".env", MINE);
            },
            ".env, staged.txt",
        ),
        (&|| nest(&folder.join("nested")), "nested/"),
        // Its commit is noted, and nothing else is different. The history is not.
        (
            &|| {
                nest(&folder.join("nested"));
                there.commit("a link");
            },
            "nested/",
        ),
    ] {
        repo.git(&["worktree", "add", "-q", "--detach", place]);
        let line = format!("worktree remove --force {place}");
        assert_eq!(refused(&repo, &line).await, None, "nothing is in it");
        prepare();
        for line in [
            line.as_str(),
            "worktree remove -f further",
            "worktree remove --force -- ../further",
            &format!("worktree remove {place}"),
        ] {
            let expected = Some((LOSES, names.to_owned()));
            assert_eq!(refused(&repo, line).await, expected, "{line}");
        }
        assert!(folder.is_dir());
        really(&repo, &line);
        assert!(!folder.exists(), "Git keeps it, so why refuse?");
    }
}

/// Git takes the end of a path only if one folder has it.
#[tokio::test]
async fn folders_with_the_same_name() {
    let repo = start();
    let above = repo.path.with_file_name("");
    for side in ["a", "b"] {
        let place = above.join(side).join("same");
        repo.git(&["worktree", "add", "-q", "--detach", place.to_str().unwrap()]);
    }
    std::fs::write(above.join("b/same/new.txt"), "new\n").unwrap();
    for (line, expected) in [
        ("worktree remove --force b/same", Some("new.txt")),
        ("worktree remove --force ../b/same", Some("new.txt")),
        ("worktree remove --force a/same", None),
        // Git does not know which one is meant, and does nothing.
        ("worktree remove --force same", None),
    ] {
        let expected = expected.map(|name| (LOSES, name.to_owned()));
        assert_eq!(refused(&repo, line).await, expected, "{line}");
    }
}

/// What can be built or downloaded again is no reason to keep a folder.
#[tokio::test]
async fn repositories_that_git_ignores_in_a_further_folder() {
    for (inner, expected) in [
        ("node_modules/x", None),
        ("out/x", Some((DELETES, "out/".to_owned()))),
    ] {
        let repo = start();
        let folder = repo.path.with_file_name("further");
        let place = folder.to_str().unwrap();
        repo.git(&["worktree", "add", "-q", "--detach", place]);
        nest(&folder.join(inner));
        let line = "worktree remove --force further";
        assert_eq!(refused(&repo, line).await, expected, "{inner}");
        really(&repo, line);
        assert!(!folder.exists());
    }
}

/// Git then names what it would delete with `..` in front.
#[tokio::test]
async fn cleaning_more_than_the_folder_in_which_it_runs() {
    for (file, expected) in [
        (".env", (DELETES, ".env".to_owned())),
        ("nested/y.txt", (LOSES, "nested/".to_owned())),
        ("src/deep/.env", (DELETES, "src/deep/.env".to_owned())),
    ] {
        for line in ["clean -ffdx ../..", "clean -ffdx -- ../", "clean -ffdx :/"] {
            let repo = start();
            repo.write("src/deep/a.txt", "a\n");
            repo.commit("a folder");
            match file {
                "nested/y.txt" => nest(&repo.path.join("nested")),
                _ => repo.write(file, MINE),
            }
            let place = repo.path.join("src/deep");
            let found = refused_in(&repo, &place, line).await;
            let words: Vec<&str> = line.split(' ').collect();
            let _ = repo.try_git(&[&["-C", "src/deep"][..], &words].concat());
            let is_lost = !repo.path.join(file).exists();
            assert_eq!(found, is_lost.then(|| expected.clone()), "{file}: {line}");
        }
    }
}

/// Without a branch, only the folder knows about its commits.
#[tokio::test]
async fn commits_without_a_branch_in_a_further_folder() {
    for (line, gone, left) in [
        ("worktree remove further", false, 1),
        ("worktree prune --expire=now", true, 1),
        // The new one takes its place.
        ("worktree add --force --detach ../further", true, 2),
    ] {
        let repo = start();
        let folder = repo.path.with_file_name("further");
        let place = folder.to_str().unwrap();
        repo.git(&["worktree", "add", "-q", "--detach", place]);
        let there = TestRepo::at(&folder);
        there.write("file.txt", "lonely\n");
        there.commit("lonely");
        let commit = there.head();
        if gone {
            std::fs::remove_dir_all(&folder).unwrap();
        }
        keep(&repo, &wish(&repo.path, line)).await;
        really(&repo, line);
        let git = repo.engine();
        assert_eq!(git.worktrees().await.unwrap().len(), left, "{line}");
        let backups = git.backups().await.unwrap();
        let kept = backups.iter().find(|backup| backup.commit == commit);
        git.restore_backup(&kept.unwrap().id).await.unwrap();
        assert_eq!(repo.git(&["rev-parse", "from-further"]), commit);
    }
}

/// `other` has a file where a repository of its own is in the folder.
fn in_the_way(noted: bool) -> TestRepo {
    let repo = start();
    repo.git(&["switch", "-q", "other"]);
    repo.write("nested", "a file\n");
    repo.commit("nested");
    repo.git(&["switch", "-q", "main"]);
    gone(&repo);
    nest(&repo.path.join("nested"));
    if noted {
        repo.commit("a link");
    }
    repo
}

#[tokio::test]
async fn another_repository_in_the_folder() {
    for (noted, line, is_lost) in [
        (false, "clean -ffd", true),
        (false, "clean -f -d -f", true),
        (false, "clean -ffdxq", true),
        (false, "reset --hard other", true),
        (false, "checkout -f other", true),
        (false, "checkout other -- nested", true),
        (false, "restore --source=other nested", true),
        (true, "reset --hard other", true),
        (false, "clean -fd", false),
        (false, "clean -fdx", false),
        (false, "clean -ffd -- src", false),
        (false, "reset --hard HEAD", false),
        (false, "stash -u", false),
        (true, "clean -ffdx", false),
    ] {
        let repo = in_the_way(noted);
        let found = refused(&repo, line).await;
        really(&repo, line);
        let now = std::fs::read_to_string(repo.path.join("nested/y.txt"));
        assert_eq!(now.is_err(), is_lost, "{line}: this is what Git does");
        let expected = is_lost.then(|| (LOSES, "nested/".to_owned()));
        assert_eq!(found, expected, "{line}");
    }
}

#[tokio::test]
async fn stashes_that_leave_the_list() {
    for (line, leave) in [
        ("stash drop", 1),
        ("stash drop -q stash@{1}", 1),
        ("stash drop 1", 1),
        ("stash clear", 3),
        ("reflog delete stash@{1}", 1),
        ("reflog expire --expire=now --all", 3),
        ("update-ref -d refs/stash", 3),
        ("stash pop", 0),
        ("stash apply stash@{1}", 0),
        ("stash push -u -m drop", 0),
        ("stash -m clear", 0),
    ] {
        let repo = TestRepo::new();
        let list = || repo.git(&["stash", "list", "--format=%H"]);
        for text in ["one\n", "two\n", "three\n"] {
            repo.write("file.txt", text);
            repo.git(&["stash", "push", "-q"]);
        }
        repo.write("other.txt", "x\n");
        let before = list();
        keep(&repo, &wish(&repo.path, line)).await;
        really(&repo, line);
        let after = list();
        let backups = repo.engine().backups().await.unwrap();
        let has = |commit: &str| backups.iter().any(|backup| backup.commit == commit);
        let left: Vec<&str> = before
            .lines()
            .filter(|commit| !after.contains(commit))
            .collect();
        if leave == 0 {
            let mut saved = backups.iter().filter(|backup| backup.action == "stash");
            assert!(saved.next().is_none(), "{line}: {backups:?}");
            continue;
        }
        assert_eq!(left.len(), leave, "{line}: this is what Git does");
        assert!(left.iter().all(|commit| has(commit)), "{line}: {backups:?}");
    }
}

/// The list of backups has an end, and older ones would fall out of it.
#[tokio::test]
async fn more_stashes_than_the_backups_can_hold() {
    let repo = TestRepo::new();
    let stashes = ["one\n", "two\n"].map(|text| {
        repo.write("file.txt", text);
        repo.git(&["stash", "create"])
    });
    for at in 0..51 {
        repo.git(&["stash", "store", "-m", "x", &stashes[at % 2]]);
    }
    repo.git(&["checkout", "-q", "--", "file.txt"]);
    let (code, names) = refused(&repo, "stash clear").await.unwrap();
    assert_eq!(code, LOSES);
    assert!(names.starts_with("stash@{0}, "), "{names}");
    assert_eq!(refused(&repo, "stash drop").await, None);
}

/// `git update-ref --stdin` reads what it does from a list.
#[tokio::test]
async fn branches_in_a_list() {
    let repo = TestRepo::diverged();
    let old = repo.head();
    repo.git(&["switch", "-q", "main"]);
    let wish = Wish {
        input: b"start\ndelete refs/heads/topic\ncommit\n".to_vec(),
        ..wish(&repo.path, "update-ref --stdin")
    };
    keep(&repo, &wish).await;
    let backups = repo.engine().backups().await.unwrap();
    let mut kept = backups.iter().filter(|backup| backup.branch == "topic");
    assert_eq!(kept.next().unwrap().commit, old);
}

/// A backup needs a commit, and a copy a project that is not too large.
#[tokio::test]
async fn without_a_way_back_somebody_has_to_look() {
    let passes = async |repo: &TestRepo, line: &str| {
        let passes = repo.engine().passes_unseen(&wish(&repo.path, line)).await;
        passes.unwrap()
    };
    let repo = TestRepo::empty();
    repo.write("file.txt", "never committed\n");
    repo.git(&["add", "file.txt"]);
    for line in ["reset --hard", "rm -f file.txt", "clean -fd"] {
        assert!(!passes(&repo, line).await, "{line}");
    }
    assert!(passes(&repo, "add file.txt").await && passes(&repo, "commit -m x").await);
    repo.commit("base");
    assert!(passes(&repo, "reset --hard").await);

    let blob = repo.git(&["rev-parse", "HEAD:file.txt"]);
    let lines: String = (0..30_001)
        .map(|at| format!("100644 {blob} 0\tbig/{at}\n"))
        .collect();
    let mut child = Command::new("git")
        .args(["update-index", "--index-info"])
        .current_dir(&repo.path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let mut input = child.stdin.take().unwrap();
    input.write_all(lines.as_bytes()).unwrap();
    drop(input);
    assert!(child.wait().unwrap().success());
    assert!(!passes(&repo, "reset --hard").await);
    // These lose nothing, however large it is.
    assert!(passes(&repo, "add file.txt").await && passes(&repo, "commit -m x").await);
}
