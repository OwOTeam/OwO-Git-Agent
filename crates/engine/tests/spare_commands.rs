//! Commands of agents and of the AI that would take files which Git ignores. The
//! copy for a preview does not have them, so they are looked at apart.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::TestRepo;
use common::asking::{ask, chat_server, fixture};
use common::ignored::*;
use owo_git_domain::chat::Consent;
use owo_git_domain::git_command::Operation;
use owo_git_domain::rehearsal::Rehearsal;
use owo_git_domain::task::Outcome;
use owo_git_engine::git::Wish;
use serde_json::json;

fn wish(folder: &Path, line: &str) -> Wish {
    Wish {
        args: line.split(' ').map(str::to_owned).collect(),
        folder: folder.to_owned(),
        input: Vec::new(),
        editor: false,
    }
}

async fn rehearsed(repo: &TestRepo, line: &str) -> Result<Rehearsal, (&'static str, String)> {
    let wish = wish(&repo.path, line);
    let git = repo.engine();
    let shown = git.rehearse_wish(&wish).await;
    // Without a preview, the answer is the same.
    let plain = git.spares_ignored(&wish).await;
    assert_eq!(plain.is_err(), shown.is_err(), "{line}");
    let shown = shown.map_err(|error| (error.code, error.detail))?;
    Ok(shown.unwrap())
}

/// The judge is Git itself: each command runs for real in the end, and has to be
/// refused exactly if the file does not survive it.
#[tokio::test]
async fn commands_of_agents() {
    let had = dropped as fn() -> TestRepo;
    for (scene, line) in [
        (start as fn() -> TestRepo, "switch other"),
        (start, "checkout other"),
        (start, "checkout -B x other"),
        (start, "checkout other -- ."),
        (start, "checkout other -- b.txt"),
        (start, "restore --source=other .env"),
        (start, "restore --source=other b.txt"),
        (start, "merge other"),
        (diverged, "merge --no-edit other"),
        (diverged, "merge --squash other"),
        (diverged, "rebase other"),
        (dropped_on_topic, "merge --no-edit main"),
        (dropped_on_topic, "rebase main"),
        (came_and_went, "rebase main"),
        (start, "cherry-pick added"),
        (start, "cherry-pick other"),
        (had, "revert --no-edit HEAD"),
        (had, "reset --hard HEAD~1"),
        (had, "reset --keep HEAD~1"),
        (had, "reset --mixed HEAD~1"),
        (had, "reset --hard HEAD"),
        (stashed, "stash pop"),
        (stashed, "stash apply --index"),
        (waiting, "merge --abort"),
        (|| with_upstream(start(), "origin/other"), "pull"),
        (
            || with_upstream(diverged(), "origin/other"),
            "pull --rebase",
        ),
        (start, "clean -fd"),
        (start, "clean -fdx"),
        (start, "clean -fdXq"),
        (start, "clean -fdx -e .env"),
        (start, "clean -fdx -- src"),
    ] {
        let repo = scene();
        repo.write(".env", MINE);
        let found = rehearsed(&repo, line).await;
        let words: Vec<&str> = line.split(' ').collect();
        let _ = repo.try_git(&words);
        let now = std::fs::read_to_string(repo.path.join(".env")).unwrap_or_default();
        let lost = if line.starts_with("clean") {
            DELETES
        } else {
            REPLACES
        };
        match found {
            Err(why) => {
                assert_eq!(why, (lost, ".env".to_owned()), "{line}");
                assert_ne!(now, MINE, "{line}: Git keeps it, so why refuse?");
            }
            Ok(_) => assert_eq!(now, MINE, "{line}: nobody has said that it goes"),
        }
    }
}

#[tokio::test]
async fn cleaning_says_what_it_deletes() {
    let repo = start();
    repo.write("node_modules/x.js", "1\n");
    let shown = rehearsed(&repo, "clean -fdx").await.unwrap();
    assert_eq!((shown.files_total, shown.deleted_total), (1, 1));
    assert_eq!(shown.files[0].path, "node_modules/");
    let shown = rehearsed(&repo, "clean -fd").await.unwrap();
    assert_eq!(shown.files_total, 0);
    assert!(repo.path.join("node_modules/x.js").is_file());
}

/// From a folder inside of the project, Git names files with `../`.
#[tokio::test]
async fn cleaning_reaches_up_from_a_folder() {
    let repo = start();
    repo.write("src/deep/x.txt", "1\n");
    repo.commit("a folder");
    repo.write(".env", MINE);
    repo.write("node_modules/x.js", "1\n");
    let git = repo.engine();
    for (folder, line) in [
        ("src", "clean -fdx .."),
        ("src/deep", "clean -fdx ../.."),
        ("src/deep", "clean -fdx :/"),
    ] {
        let wish = wish(&repo.path.join(folder), line);
        let error = git.rehearse_wish(&wish).await.unwrap_err();
        assert_eq!((error.code, &*error.detail), (DELETES, ".env"), "{line}");
        assert!(git.spares_ignored(&wish).await.is_err(), "{line}");
    }
    std::fs::remove_file(repo.path.join(".env")).unwrap();
    let wish = wish(&repo.path.join("src"), "clean -fdx ..");
    let shown = git.rehearse_wish(&wish).await.unwrap().unwrap();
    assert_eq!(shown.files[0].path, "node_modules/");
}

#[tokio::test]
async fn a_further_folder_of_the_project_keeps_them() {
    let repo = start();
    let folder = repo.path.with_file_name("further");
    let place = folder.to_str().unwrap();
    repo.git(&["worktree", "add", "-q", "-b", "x", place]);
    std::fs::write(folder.join(".env"), MINE).unwrap();
    let kept = || Err((DELETES, ".env".to_owned()));
    for line in [
        format!("worktree remove --force {place}"),
        // Git does not mind either without `--force`.
        format!("worktree remove {place}"),
        "worktree remove further".to_owned(),
        "worktree remove ../further".to_owned(),
    ] {
        assert_eq!(rehearsed(&repo, &line).await.map(drop), kept(), "{line}");
    }
    std::fs::remove_file(folder.join(".env")).unwrap();
    // What is in no commit goes along with `--force`.
    std::fs::write(folder.join("file.txt"), "changed\n").unwrap();
    std::fs::write(folder.join("new.txt"), "new\n").unwrap();
    let line = format!("worktree remove --force {place}");
    let (code, names) = rehearsed(&repo, &line).await.unwrap_err();
    assert_eq!(code, DELETES);
    assert!(
        names.contains("file.txt") && names.contains("new.txt"),
        "{names}"
    );
    std::fs::remove_file(folder.join("new.txt")).unwrap();
    repo.git(&["-C", place, "checkout", "-q", "--", "file.txt"]);
    let line = format!("worktree remove {place}");
    assert!(rehearsed(&repo, &line).await.is_ok());
}

/// Between the question and the answer, such a file can appear.
#[tokio::test]
async fn a_new_one_is_another_question() {
    let repo = start();
    let git = repo.engine();
    let args: Vec<String> = ["switch", "other"].map(str::to_owned).to_vec();
    let operation = Operation::Switch;
    let before = git.basis(operation, &args).await.unwrap();
    assert_eq!(git.basis(operation, &args).await.unwrap(), before);
    repo.write(".env", MINE);
    assert_ne!(git.basis(operation, &args).await.unwrap(), before);
}

/// The model hears the reason, and the user is not asked about it.
#[tokio::test]
async fn the_ai_cannot_propose_it() {
    for on in [true, false] {
        for args in [&["switch", "other"][..], &["clean", "-f", "-d", "-x"]] {
            let calls = [("propose_git", json!({ "args": args }))];
            let server = chat_server(&calls).await;
            let all = fixture(start(), "ollama", &server.url).await;
            let mut settings = all.workspace.settings();
            settings.rehearse.on = on;
            all.workspace.save_settings(settings).unwrap();
            all.repo.write(".env", MINE);
            let (answer, questions, changed) = ask(&all, Consent::Once).await;
            assert!(questions.is_empty() && !changed, "{args:?} {questions:?}");
            assert_ne!(answer.unwrap().used[0].outcome, Outcome::Done);
            assert_eq!(all.repo.read(".env"), MINE);
        }
    }
}
