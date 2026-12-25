//! Commands of agents and of the AI that would take files which Git ignores. The
//! copy for a preview does not have them, so they are looked at apart.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::TestRepo;
use common::asking::{ask, chat_server, fixture};
use common::ignored::*;
use owo_git_domain::chat::{Consent, Question};
use owo_git_domain::git_command::Operation;
use owo_git_domain::rehearsal::Rehearsal;
use owo_git_domain::task::Outcome;
use owo_git_engine::git::{Git, Wish};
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
    let plain = git.passes_unseen(&wish).await;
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

/// It asks in any case. But then the user has to hear that nobody could try it.
#[tokio::test]
async fn the_ai_says_what_cannot_be_rehearsed_also_without_previews() {
    let calls = [("propose_git", json!({ "args": ["rebase", "--abort"] }))];
    let server = chat_server(&calls).await;
    let repo = TestRepo::diverged();
    // It has stopped, and would start the program again later on.
    assert!(!repo.try_git(&["rebase", "--exec", "false", "main"]).0);
    let all = fixture(repo, "ollama", &server.url).await;
    let mut settings = all.workspace.settings();
    settings.rehearse.on = false;
    all.workspace.save_settings(settings).unwrap();
    let (_, questions, changed) = ask(&all, Consent::No).await;
    let [
        Question::Git {
            rehearsal: Some(shown),
            ..
        },
    ] = &questions[..]
    else {
        panic!("{questions:?}");
    };
    assert_eq!(shown.unknown.as_deref(), Some("starts_programs"));
    assert!(!changed);
}

/// The files of a submodule are its own, and Git replaces them just the same.
#[tokio::test]
async fn opening_a_commit_in_a_submodule() {
    let library = start();
    let all = TestRepo::new();
    let from = library.path.to_str().unwrap();
    let allow = ["-c", "protocol.file.allow=always", "submodule", "--quiet"];
    all.git(&[&allow[..], &["add", from, "lib"]].concat());
    let inside = all.path.join("lib");
    let own = Git::new(&inside);
    let old = own.head().await.unwrap();
    // The project notes the commit that has the file, and an older one is open.
    all.git(&["-C", "lib", "switch", "-q", "--detach", "origin/other"]);
    all.commit("add a library");
    all.git(&["-C", "lib", "switch", "-q", "--detach", &old]);
    std::fs::write(inside.join(".env"), MINE).unwrap();
    let wanted = all.git(&["rev-parse", "HEAD:lib"]);
    let one = own.open_commit(&wanted).await.unwrap_err();
    let noted = all.engine().open_noted("lib").await.unwrap_err();
    assert_eq!((one.code, noted.code), (REPLACES, REPLACES));
    assert_eq!(std::fs::read_to_string(inside.join(".env")).unwrap(), MINE);
    std::fs::remove_file(inside.join(".env")).unwrap();
    all.engine().open_noted("lib").await.unwrap();
}
