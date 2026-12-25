//! Work that Git does not ignore, and that no backup has: in a further folder, in
//! a submodule, and in another repository inside of the project. Git itself is
//! the judge: each command runs for real in the end.
#![allow(clippy::unwrap_used)]

mod common;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use common::TestRepo;
use common::ignored::*;
use owo_git_domain::git_command::{Effect, effect};
use owo_git_engine::git::Wish;

const LOSES: &str = "git_would_lose_work";

fn wish(folder: &Path, line: &str) -> Wish {
    Wish {
        args: line.split(' ').map(str::to_owned).collect(),
        folder: folder.to_owned(),
        input: Vec::new(),
        editor: false,
    }
}

/// Why a command is refused, and which names are given. It has to be the same
/// with and without a preview.
async fn refused(repo: &TestRepo, line: &str) -> Option<(&'static str, String)> {
    let (git, wish) = (repo.engine(), wish(&repo.path, line));
    let shown = git.rehearse_wish(&wish).await.err();
    let plain = git.passes_unseen(&wish).await.err();
    assert_eq!(shown, plain, "{line}");
    shown.map(|error| (error.code, error.detail))
}

fn really(repo: &TestRepo, line: &str) {
    let words: Vec<&str> = line.split(' ').collect();
    let _ = repo.try_git(&words);
}

/// Saves what is promised, as before a command that the user has agreed to.
async fn keep(repo: &TestRepo, wish: &Wish) {
    let operation = match effect(&wish.args) {
        Effect::Does(operation) => operation,
        other => panic!("{:?}: {other:?}", wish.args),
    };
    let kept = repo.engine().keep_before(operation, &wish.words()).await;
    kept.unwrap();
}

fn nest(place: &Path) {
    std::fs::create_dir_all(place).unwrap();
    let inner = TestRepo::at(place);
    inner.git(&["init", "-q", "-b", "main"]);
    inner.git(&["config", "user.name", "Test"]);
    inner.git(&["config", "user.email", "test@example.com"]);
    inner.git(&["config", "commit.gpgsign", "false"]);
    inner.write("y.txt", "mine\n");
    inner.commit("inner");
}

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

/// Without a branch, only the folder knows about its commits.
#[tokio::test]
async fn commits_without_a_branch_in_a_further_folder() {
    for gone in [false, true] {
        let repo = start();
        let folder = repo.path.with_file_name("further");
        let place = folder.to_str().unwrap();
        repo.git(&["worktree", "add", "-q", "--detach", place]);
        let there = TestRepo::at(&folder);
        there.write("file.txt", "lonely\n");
        there.commit("lonely");
        let commit = there.head();
        let line = match gone {
            true => "worktree prune --expire=now",
            false => "worktree remove further",
        };
        if gone {
            std::fs::remove_dir_all(&folder).unwrap();
        }
        keep(&repo, &wish(&repo.path, line)).await;
        really(&repo, line);
        let git = repo.engine();
        assert_eq!(git.worktrees().await.unwrap().len(), 1, "{line}");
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

/// A project with a submodule that has a rule for `.env`.
fn with_library() -> TestRepo {
    let library = start();
    let repo = TestRepo::new();
    let from = library.path.to_str().unwrap();
    let allow = ["-c", "protocol.file.allow=always", "submodule", "--quiet"];
    repo.git(&[&allow[..], &["add", from, "lib"]].concat());
    repo.commit("add a library");
    repo
}

#[tokio::test]
async fn submodules_with_work_in_them() {
    let ignored = "lib/.env";
    let new = "lib/new.txt";
    for (file, line, code) in [
        // Git does not mind, even without `--force`.
        (ignored, "submodule deinit lib", Some(DELETES)),
        (ignored, "rm lib", Some(DELETES)),
        (new, "submodule deinit --force lib", Some(LOSES)),
        (new, "submodule --quiet deinit -f -- ./lib/", Some(LOSES)),
        (new, "submodule deinit -f --all", Some(LOSES)),
        (new, "submodule deinit -f l*", Some(LOSES)),
        (new, "rm -f lib", Some(LOSES)),
        (new, "rm -f --cached lib", None),
        (new, "rm -f file.txt", None),
        (new, "submodule sync lib", None),
    ] {
        let repo = with_library();
        assert_eq!(refused(&repo, line).await, None, "{line}: nothing is in it");
        repo.write(file, MINE);
        let found = refused(&repo, line).await;
        really(&repo, line);
        let kept = repo.path.join(file).is_file();
        assert_eq!(kept, code.is_none(), "{line}: this is what Git does");
        assert_eq!(found, code.map(|code| (code, file.to_owned())), "{line}");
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
