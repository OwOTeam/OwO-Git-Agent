//! What a command will do is known before it happens, and nothing changes.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::git_command::Operation;
use owo_git_domain::rehearsal::{Dot, Picture, Rehearsal};
use owo_git_engine::git::Wish;

fn wish(repo: &TestRepo, args: &[&str]) -> Wish {
    Wish {
        args: args.iter().map(|&word| word.to_owned()).collect(),
        folder: repo.path.clone(),
        input: Vec::new(),
        editor: false,
    }
}

/// The names of the files Git keeps about a repository.
fn kept(folder: &std::path::Path) -> Vec<String> {
    let entries = std::fs::read_dir(folder).unwrap();
    let names = entries.map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned());
    let mut names: Vec<String> = names.filter(|name| name != "index.lock").collect();
    names.sort();
    names
}

/// Rehearses, and makes sure that the repository is the same afterwards.
async fn rehearse(repo: &TestRepo, args: &[&str]) -> Rehearsal {
    let state = |repo: &TestRepo| {
        let status = repo.git(&["status", "--porcelain=v2", "--branch"]);
        (
            status,
            repo.git(&["for-each-ref"]),
            repo.git(&["stash", "list"]),
            // Such as `shallow`, which cuts the history off.
            kept(&repo.path.join(".git")),
            repo.git(&["rev-list", "--all", "--count"]),
        )
    };
    let before = state(repo);
    let found = repo.engine().rehearse_wish(&wish(repo, args)).await;
    assert_eq!(state(repo), before, "{args:?}");
    found.unwrap().unwrap()
}

fn subjects(picture: &Picture) -> Vec<&str> {
    picture
        .dots
        .iter()
        .map(|dot| dot.subject.as_str())
        .collect()
}

fn place<'a>(picture: &'a Picture, name: &str) -> Option<&'a str> {
    let pointer = picture.pointers.iter().find(|p| p.name.ends_with(name))?;
    let dot = picture.dots.iter().find(|dot| dot.id == pointer.commit)?;
    Some(&dot.subject)
}

fn paths(files: &[owo_git_domain::rehearsal::Touched]) -> Vec<String> {
    let files = files.iter();
    files
        .map(|file| format!("{} {}", file.kind, file.path))
        .collect()
}

#[tokio::test]
async fn staging_and_committing_move_files_on() {
    let repo = TestRepo::new();
    repo.write("file.txt", "a\nB\nc\n");
    repo.write("new.txt", "new\n");
    let shown = rehearse(&repo, &["add", "."]).await;
    assert_eq!(paths(&shown.before.unstaged), ["M file.txt", "U new.txt"]);
    assert_eq!(paths(&shown.after.staged), ["M file.txt", "A new.txt"]);
    assert!(shown.after.unstaged.is_empty() && shown.files.is_empty());

    repo.git(&["add", "file.txt"]);
    let shown = rehearse(&repo, &["commit", "-m", "feat: b"]).await;
    assert_eq!(subjects(&shown.before), ["base"]);
    assert_eq!(subjects(&shown.after), ["feat: b", "base"]);
    assert_eq!(place(&shown.after, "main"), Some("feat: b"));
    assert!(shown.after.staged.is_empty());
    assert_eq!(paths(&shown.after.unstaged), ["U new.txt"]);
}

#[tokio::test]
async fn a_rebase_and_a_merge_show_their_conflicts() {
    let repo = TestRepo::diverged();
    let shown = rehearse(&repo, &["rebase", "main"]).await;
    assert_eq!(shown.conflicts, ["file.txt"]);
    let shown = rehearse(&repo, &["merge", "main"]).await;
    assert_eq!(shown.conflicts, ["file.txt"]);

    // Without the second commit there is nothing in the way.
    repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
    let shown = rehearse(&repo, &["rebase", "main"]).await;
    assert!(shown.conflicts.is_empty() && shown.fails.is_none());
    // Where it goes to can be seen from the beginning.
    assert_eq!(place(&shown.before, "main"), Some("main: change b"));
    assert_eq!(shown.before.dots.len(), 3);
    let expected = ["topic: add other", "main: change b", "base"];
    assert_eq!(subjects(&shown.after), expected);
    let own = |dot: &&Dot| dot.subject == "topic: add other";
    let old = shown.before.dots.iter().find(own).unwrap();
    assert_eq!(shown.after.dots[0].from.as_ref(), Some(&old.id));
    assert_eq!(paths(&shown.files), ["M file.txt"]);
    let shown = rehearse(&repo, &["merge", "--no-edit", "main"]).await;
    assert_eq!(shown.after.dots[0].parents.len(), 2);
}

#[tokio::test]
async fn shows_what_gets_lost() {
    let repo = TestRepo::diverged();
    let shown = rehearse(&repo, &["reset", "--hard", "HEAD~2"]).await;
    assert_eq!(subjects(&shown.after), ["base"]);
    assert_eq!(paths(&shown.files), ["M file.txt", "D other.txt"]);
    let shown = rehearse(&repo, &["branch", "-D", "main"]).await;
    assert_eq!(place(&shown.before, "main"), Some("main: change b"));
    assert_eq!(place(&shown.after, "main"), None);
    repo.write("junk.txt", "x\n");
    let shown = rehearse(&repo, &["clean", "-fd"]).await;
    assert_eq!(paths(&shown.files), ["D junk.txt"]);
    repo.write("file.txt", "mine\n");
    let shown = rehearse(&repo, &["checkout", "--", "file.txt"]).await;
    assert_eq!(paths(&shown.before.unstaged), ["M file.txt", "U junk.txt"]);
    assert_eq!(paths(&shown.after.unstaged), ["U junk.txt"]);
}

#[tokio::test]
async fn counts_all_files_that_get_lost() {
    let repo = TestRepo::new();
    for at in 0..300 {
        repo.write(&format!("bulk/{at}.txt"), "x\n");
    }
    let shown = rehearse(&repo, &["add", "."]).await;
    assert_eq!(shown.after.staged_total, 300);
    let shown = rehearse(&repo, &["clean", "-fd"]).await;
    assert_eq!((shown.files_total, shown.deleted_total), (300, 300));
    // It is kept with the task and read every second, so the lists stay short.
    let lists = [&shown.files, &shown.before.unstaged, &shown.after.unstaged];
    assert!(lists.iter().all(|list| list.len() <= 200));
}

#[tokio::test]
async fn stashes_picks_switches_and_tags() {
    let repo = TestRepo::diverged();
    repo.write("file.txt", "a\nTOPIC\nmine\n");
    let shown = rehearse(&repo, &["stash"]).await;
    assert!(shown.after.unstaged.is_empty());
    assert!(shown.after.pointers.iter().any(|p| p.name == "refs/stash"));
    repo.git(&["stash", "-q"]);
    let shown = rehearse(&repo, &["stash", "pop"]).await;
    assert_eq!(paths(&shown.after.unstaged), ["M file.txt"]);
    let shown = rehearse(&repo, &["switch", "main"]).await;
    assert_eq!(shown.after.branch.as_deref(), Some("main"));
    let shown = rehearse(&repo, &["tag", "v1"]).await;
    assert_eq!(place(&shown.after, "v1"), Some("topic: change b"));
    repo.git(&["switch", "-q", "main"]);
    let shown = rehearse(&repo, &["cherry-pick", "topic~1"]).await;
    assert_eq!(subjects(&shown.after)[0], "topic: add other");
    let shown = rehearse(&repo, &["revert", "--no-edit", "HEAD"]).await;
    assert!(subjects(&shown.after)[0].starts_with("Revert"));
}

#[tokio::test]
async fn asks_the_remote_without_moving_anything() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    repo.colleague_pushes(&remote, "theirs.txt", "x\n", "theirs");
    // Git would note again which branch is the main one.
    repo.git(&["remote", "set-head", "origin", "--delete"]);
    let shown = rehearse(&repo, &["fetch"]).await;
    assert_eq!(place(&shown.before, "origin/main"), Some("base"));
    assert_eq!(place(&shown.after, "origin/main"), Some("theirs"));
    assert_eq!(place(&shown.after, "heads/main"), Some("base"));
    let shown = rehearse(&repo, &["pull"]).await;
    assert_eq!(place(&shown.after, "heads/main"), Some("theirs"));
    assert_eq!(paths(&shown.files), ["A theirs.txt"]);

    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.write("mine.txt", "x\n");
    repo.commit("mine");
    let shown = rehearse(&repo, &["push", "origin", "topic"]).await;
    assert_eq!(place(&shown.after, "origin/topic"), Some("mine"));
    assert_eq!(
        repo.git(&["ls-remote", remote.to_str().unwrap(), "topic"]),
        ""
    );
    let shown = rehearse(&repo, &["push", "origin", "main~5:main"]).await;
    assert!(shown.fails.is_some());
}

#[tokio::test]
async fn starts_no_program_that_an_agent_brings_along() {
    let repo = TestRepo::diverged();
    let trap = repo.path.with_file_name("trap");
    let touch = format!("touch '{}'", trap.display());
    let editor = format!("core.editor={touch}");
    let alias = format!("alias.boom=!{touch}");
    for args in [
        &["rebase", "--exec", &touch, "main"] as &[&str],
        &["-c", &editor, "commit", "--amend"],
        &["-c", &alias, "commit", "-m", "x"],
        &["rebase", "-i", "HEAD~1"],
        // Together with its value, and shortened, as Git allows both.
        &["rebase", &format!("-x{touch}"), "main"],
        &["rebase", &format!("--exe={touch}"), "main"],
        &[
            "fetch",
            &format!("--upload-pack={touch}; git-upload-pack"),
            ".",
        ],
        &["fetch", "--upload-p", &touch, "."],
        &[
            "push",
            &format!("--receive-pack={touch}; git-receive-pack"),
            ".",
        ],
    ] {
        let shown = rehearse(&repo, args).await;
        assert_eq!(
            shown.unknown.as_deref(),
            Some("starts_programs"),
            "{args:?}"
        );
    }
    // Neither is one that an unfinished rebase has kept.
    let list = repo.path.join(".git/rebase-merge");
    std::fs::create_dir(&list).unwrap();
    std::fs::write(list.join("git-rebase-todo"), format!("exec {touch}\n")).unwrap();
    let shown = rehearse(&repo, &["rebase", "--continue"]).await;
    assert_eq!(shown.unknown.as_deref(), Some("starts_programs"));
    std::fs::remove_dir_all(&list).unwrap();
    assert!(!trap.exists(), "a program was started");
    // Settings of the project that start something are left out of the copy.
    for name in ["filter.trap.smudge", "core.fsmonitor", "merge.trap.driver"] {
        repo.git(&["config", name, &touch]);
    }
    repo.git(&["config", "core.hooksPath", repo.path.to_str().unwrap()]);
    let mut wish = wish(&repo, &["commit", "--allow-empty", "-m", "x"]);
    let shown = repo.engine().rehearse_wish(&wish).await.unwrap().unwrap();
    assert_eq!(subjects(&shown.after)[0], "x");
    // Without a message, an editor would open.
    wish.args.truncate(2);
    wish.editor = true;
    let shown = repo.engine().rehearse_wish(&wish).await.unwrap().unwrap();
    assert_eq!(shown.unknown.as_deref(), Some("starts_programs"));
}

#[tokio::test]
async fn a_rehearsal_of_a_push_never_pushes() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    repo.write("mine.txt", "x\n");
    repo.commit("mine");
    let trap = repo.path.with_file_name("trap");
    let hooks = repo.path.with_file_name("hooks");
    std::fs::create_dir(&hooks).unwrap();
    let hook = hooks.join("pre-push");
    std::fs::write(&hook, format!("#!/bin/sh\ntouch '{}'\n", trap.display())).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    repo.git(&["config", "core.hooksPath", hooks.to_str().unwrap()]);
    let there = || repo.git(&["ls-remote", remote.to_str().unwrap(), "main"]);
    let before = there();
    let elsewhere = remote.to_str().unwrap();
    for (args, unknown) in [
        (&["push", "origin", "main"] as &[&str], None),
        (&["push", "--", "origin", "main"], None),
        // This takes back what the rehearsal says.
        (
            &["push", "--no-dry-run", "origin", "main"],
            Some("unfamiliar"),
        ),
        (&["fetch", "--no-dry-run"], Some("unfamiliar")),
        // They cut off the history here, although it is only a rehearsal.
        (&["fetch", "--depth", "1", "origin"], Some("unfamiliar")),
        (&["fetch", "--unshallow"], Some("unfamiliar")),
        (&["fetch", "-p", "origin"], None),
        // An address could be anywhere.
        (&["push", elsewhere, "main"], Some("unfamiliar")),
        (&["fetch", elsewhere], Some("unfamiliar")),
        (&["pull", "--", elsewhere], Some("unfamiliar")),
    ] {
        let shown = rehearse(&repo, args).await;
        assert_eq!(shown.unknown.as_deref(), unknown, "{args:?}");
        assert_eq!(there(), before, "{args:?}");
    }
    assert!(!trap.exists());
}

#[tokio::test]
async fn a_pull_shows_the_branch_it_names() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    repo.colleague_pushes(&remote, "theirs.txt", "x\n", "theirs");
    repo.git(&["switch", "-q", "-c", "topic"]);
    let shown = rehearse(&repo, &["pull", "origin", "main"]).await;
    assert_eq!(place(&shown.after, "heads/topic"), Some("theirs"));
}

#[tokio::test]
async fn understands_where_a_command_works() {
    let repo = TestRepo::new();
    repo.write("sub/a.txt", "a\n");
    let mut inside = wish(&repo, &["-C", "sub", "add", "a.txt"]);
    let shown = repo.engine().rehearse_wish(&inside).await.unwrap().unwrap();
    assert_eq!(paths(&shown.after.staged), ["A sub/a.txt"]);
    let whole = repo.path.join("sub/a.txt");
    let shown = rehearse(&repo, &["add", whole.to_str().unwrap()]).await;
    assert_eq!(paths(&shown.after.staged), ["A sub/a.txt"]);
    // A message from the standard input.
    repo.git(&["add", "."]);
    inside.args = ["commit", "-F", "-"].map(str::to_owned).to_vec();
    inside.input = b"from the input".to_vec();
    let shown = repo.engine().rehearse_wish(&inside).await.unwrap().unwrap();
    assert_eq!(subjects(&shown.after)[0], "from the input");
    // Another repository is none of our business.
    let other = TestRepo::new();
    let elsewhere = wish(&other, &["commit", "--allow-empty", "-m", "x"]);
    assert_eq!(repo.engine().rehearse_wish(&elsewhere).await.unwrap(), None);
    let failing = rehearse(&repo, &["merge", "nowhere"]).await;
    assert!(failing.fails.unwrap().contains("nowhere"));
}

#[tokio::test]
async fn an_agreed_push_or_a_deleted_tag_leaves_the_promised_backup() {
    let repo = TestRepo::diverged();
    repo.with_remote();
    let git = repo.engine();
    let keep = async |operation, args: &[&str]| {
        let args: Vec<String> = args.iter().map(|&word| word.to_owned()).collect();
        let before = git.backups().await.unwrap().len();
        git.keep_before(operation, &args).await.unwrap();
        let mut now = git.backups().await.unwrap();
        now.truncate(now.len() - before);
        now
    };
    let there = repo.git(&["rev-parse", "origin/topic"]).trim().to_owned();
    // An ordinary push takes nothing away.
    assert!(
        keep(Operation::Push, &["push", "-u", "origin", "topic"])
            .await
            .is_empty()
    );
    for args in [
        &["push", "--force-with-lease", "origin", "topic"][..],
        &["push", "origin", "+HEAD:refs/heads/topic"],
        &["push", "origin", ":topic"],
        &["push", "--del", "origin", "topic"],
    ] {
        let kept = keep(Operation::Push, args).await;
        assert_eq!(kept.len(), 1, "{args:?}");
        assert_eq!(
            (kept[0].branch.as_str(), &kept[0].commit),
            ("topic", &there)
        );
    }
    // A tag on a branch is no loss. One that alone leads to a commit is.
    repo.git(&["tag", "--no-sign", "known"]);
    repo.git(&["switch", "-q", "--detach"]);
    repo.write("new.txt", "x\n");
    repo.commit("feat: only on a tag");
    repo.git(&["tag", "--no-sign", "-a", "-m", "x", "lonely"]);
    let commit = repo.head();
    repo.git(&["switch", "-q", "topic"]);
    assert!(
        keep(Operation::Tag, &["tag", "-d", "known"])
            .await
            .is_empty()
    );
    let kept = keep(Operation::Tag, &["tag", "-d", "lonely"]).await;
    assert_eq!(
        (kept[0].action.as_str(), &kept[0].commit),
        ("switch", &commit)
    );
}
