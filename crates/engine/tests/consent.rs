//! A question about a command may only be left out when another one follows.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use common::guarded::{Fixture, begin, begin_in, questions, wish};
use owo_git_domain::task::{State, Step};
use owo_git_engine::workspace::{Agreed, Before, Verdict};

#[tokio::test]
async fn a_command_is_only_let_through_when_all_of_it_is_asked_about_later() {
    let all = Fixture::guarded().await;
    all.says("git add file.txt").await;
    let ready = all.until(State::Ready).await;
    assert_eq!(questions(&ready).len(), 1, "{:?}", ready.steps);

    // The end of a long line counts as much as its beginning.
    let long = format!("git add file.txt{}; touch trap", " ".repeat(5_000));
    for line in [
        long.as_str(),
        // The quotes only seem to belong together.
        "bash -lc 'git commit -m \"a'; touch EVIL; echo '\"b'",
        // The name of the command is inside of a setting.
        "git -c \"alias.x=!touch commit EVIL\" x",
        "git -c core.hooksPath=evil commit -m x",
        "git commit -m x\ntouch EVIL",
        // They count, although `--help` and `-n` are in them.
        "git push --dry-run --no-dry-run origin main && touch EVIL",
        "git unknown-command",
    ] {
        all.says(line).await;
        let asking = all.until(State::Asking).await;
        assert_eq!(questions(&asking).last().unwrap().1, line);
        all.answers("99").await;
        all.until(State::Ready).await;
    }
}

#[tokio::test]
async fn what_was_let_through_is_asked_about_also_elsewhere() {
    let all = Fixture::guarded().await;
    let other = TestRepo::new();
    let folder = other.path.to_str().unwrap().to_owned();
    let line = format!("hold git -C {folder} reset --hard");
    // It was not asked about, because the stand-in is going to do that.
    all.holds(&line).await;
    assert_eq!(questions(&all.now()).len(), 1);
    let own = all.kept.0.path.clone();

    // Another repository is none of our business, if nothing was promised.
    let free = wish(&own, &["-C", &folder, "commit", "-m", "x"]);
    let verdict = all.workspace.git_wish(&all.token(), free).await;
    assert!(matches!(verdict.unwrap(), Verdict::Go { .. }));

    let owed = wish(&own, &["-C", &folder, "reset", "--hard"]);
    let (workspace, token) = (Arc::clone(&all.workspace), all.token());
    let waiting = tokio::spawn(async move { workspace.git_wish(&token, owed).await });
    let asking = all.until(State::Asking).await;
    let Some(Step::Git { id, rehearsal, .. }) = asking.steps.last() else {
        panic!("{:?}", asking.steps);
    };
    assert_eq!(rehearsal.unknown.as_deref(), Some("elsewhere"));
    all.workspace
        .answer_task(&all.project, &all.task, id, false)
        .await
        .unwrap();
    assert!(matches!(waiting.await.unwrap().unwrap(), Verdict::No(_)));
}

#[tokio::test]
async fn a_push_that_is_not_allowed_is_refused_however_it_is_written() {
    let all = begin("git add file.txt").await;
    all.until(State::Asking).await;
    let folder = all.kept.0.path.clone();
    // This task may not push. The words that make it look harmless are values.
    for args in [
        &["push", "--dry-run", "--no-dry-run", "origin", "main"] as &[&str],
        &["push", "-o", "-n", "origin", "main"],
    ] {
        let verdict = all
            .workspace
            .git_wish(&all.token(), wish(&folder, args))
            .await;
        assert!(matches!(verdict.unwrap(), Verdict::No(_)), "{args:?}");
    }
}

#[tokio::test]
async fn secrets_are_asked_about_also_without_previews() {
    let all = Fixture::guarded().await;
    all.holds("hold git add file.txt").await;
    let mut settings = all.workspace.settings();
    settings.rehearse.on = false;
    all.workspace.save_settings(settings).unwrap();
    let repo = &all.kept.0;
    let commit = wish(&repo.path, &["commit", "-m", "x"]);
    let free = all.workspace.git_wish(&all.token(), commit.clone()).await;
    assert_eq!(free.unwrap(), Verdict::Go { checked: true });

    repo.write("app.ini", "port = 1\npassword = hunter2\n");
    repo.git(&["add", "app.ini"]);
    let (workspace, token) = (Arc::clone(&all.workspace), all.token());
    let waiting = tokio::spawn(async move { workspace.git_wish(&token, commit).await });
    let asking = all.until(State::Asking).await;
    let Some(Step::Git { id, rehearsal, .. }) = asking.steps.last() else {
        panic!("{:?}", asking.steps);
    };
    let secrets = rehearsal.secrets.as_ref().unwrap();
    let place = &secrets.places[0];
    assert_eq!((place.path.as_str(), place.line), ("app.ini", Some(2)));
    assert!(!secrets.failed && secrets.places.len() == 1);
    // What is kept about the task says where it is, not what it is.
    assert!(!format!("{asking:?}").contains("hunter2"));
    all.answers(id).await;
    let verdict = waiting.await.unwrap().unwrap();
    assert_eq!(verdict, Verdict::Go { checked: true });
}

#[tokio::test]
async fn files_that_only_the_user_has_are_kept_also_without_previews() {
    let all = Fixture::guarded().await;
    all.holds("hold git add file.txt").await;
    let repo = &all.kept.0;
    repo.write(".gitignore", ".env\n");
    repo.commit("rules");
    repo.git(&["switch", "-q", "-c", "other"]);
    repo.write(".env", "KEY=theirs\n");
    repo.git(&["add", "--force", ".env"]);
    repo.git(&["commit", "-q", "-m", "env"]);
    repo.git(&["switch", "-q", "main"]);
    repo.write(".env", "KEY=mine\n");
    for on in [true, false] {
        let mut settings = all.workspace.settings();
        settings.rehearse.on = on;
        all.workspace.save_settings(settings).unwrap();
        for (args, says) in [
            (&["switch", "other"][..], "would replace files"),
            (&["clean", "-fdx"], "would delete files"),
        ] {
            let steps = all.now().steps.len();
            let asked = wish(&repo.path, args);
            let verdict = all.workspace.git_wish(&all.token(), asked).await;
            let Verdict::No(why) = verdict.unwrap() else {
                panic!("{args:?}");
            };
            assert!(why.contains(says) && why.contains(": .env."), "{why}");
            assert_eq!(all.now().steps.len(), steps, "nobody was asked");
        }
    }
}

#[tokio::test]
async fn a_result_with_secrets_is_not_taken_over_unseen() {
    let all = begin_in("git add file.txt", true).await;
    all.until(State::Asking).await;
    all.answers("99").await;
    let tree = all.until(State::Ready).await.tree.unwrap();
    std::fs::write(tree.folder.join("app.ini"), "password = hunter2\n").unwrap();
    let (workspace, project, task) = (&all.workspace, &all.project, &all.task);
    let accept = workspace
        .accept_task(project, task, "feat: x", &[], &Agreed::default())
        .await;
    assert_eq!(accept.unwrap_err().code, "secrets_found");
    assert!(tree.folder.is_dir());

    let before = Before::Task { task: task.clone() };
    let found = workspace.look_for_secrets(project, &before).await.unwrap();
    let seen: Vec<String> = found.findings.into_iter().map(|one| one.id).collect();
    let accept = workspace
        .accept_task(project, task, "feat: x", &seen, &Agreed::default())
        .await;
    assert_eq!(accept.unwrap().state, State::Accepted);
    assert!(!tree.folder.exists());
}

#[tokio::test]
async fn what_changed_after_the_question_is_asked_about_again() {
    let all = Fixture::guarded().await;
    all.holds("hold git add file.txt").await;
    let repo = &all.kept.0;
    repo.git(&["reset", "-q", "--hard"]);
    for text in ["first\n", "second\n"] {
        repo.write("file.txt", text);
        repo.git(&["stash", "push", "-q"]);
    }
    let drop = wish(&repo.path, &["stash", "drop", "stash@{1}"]);
    let (workspace, token) = (Arc::clone(&all.workspace), all.token());
    let waiting = tokio::spawn(async move { workspace.git_wish(&token, drop).await });
    let open = async |count: usize| {
        for _ in 0..1000 {
            let task = all.workspace.task(&all.project, &all.task).unwrap();
            let asked = task.steps.iter().filter_map(|step| match step {
                Step::Git { id, allowed, .. } => Some((id.clone(), *allowed)),
                _ => None,
            });
            let asked: Vec<_> = asked.collect();
            if asked.len() == count && asked[count - 1].1.is_none() {
                return asked[count - 1].0.clone();
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("no question");
    };
    let first = open(1).await;
    // Now another one is the second.
    repo.write("file.txt", "third\n");
    repo.git(&["stash", "push", "-q"]);
    let agree = async |id: &str| {
        let answer = all.workspace.answer_task(&all.project, &all.task, id, true);
        answer.await.unwrap();
    };
    agree(&first).await;
    let second = open(2).await;
    assert!(!waiting.is_finished());
    agree(&second).await;
    assert!(matches!(
        waiting.await.unwrap().unwrap(),
        Verdict::Go { .. }
    ));

    // Nobody is asked about the folder of Git.
    for args in [
        &["mv", "file.txt", ".git/x"],
        &["mv", "file.txt", "a/../.GIT/x"],
    ] {
        let verdict = all
            .workspace
            .git_wish(&all.token(), wish(&repo.path, args))
            .await;
        assert!(matches!(verdict.unwrap(), Verdict::No(why) if why.contains(".git")));
    }
}

#[tokio::test]
async fn each_turn_must_find_git_again_and_only_its_own_gate_can_ask() {
    let all = begin("git add file.txt").await;
    all.until(State::Asking).await;
    let key = all.token();
    let bridge = all.bridge_key();
    let visitor = || owo_git_domain::visits::Visitor::new("one", "codex", "");
    assert!(all.workspace.task_caller(&key).is_none());
    assert!(all.workspace.task_caller(&bridge).is_none());
    assert!(all.workspace.bridge_caller(&key, visitor()).is_none());
    let caller = all.workspace.bridge_caller(&bridge, visitor()).unwrap();
    assert!(caller.is_bridge());
    let status = || wish(&all.repo().path, &["status"]);
    assert!(all.workspace.git_wish(&bridge, status()).await.is_err());
    all.workspace.git_wish(&key, status()).await.unwrap();
    all.answers("99").await;
    all.until(State::Ready).await;
    assert!(all.workspace.git_wish(&key, status()).await.is_err());
    all.workspace
        .say_to_task(&all.project, &all.task, "run git add file.txt")
        .await
        .unwrap();
    assert!(all.workspace.git_wish(&key, status()).await.is_err());
    assert!(all.workspace.bridge_caller(&bridge, visitor()).is_none());
    all.skip_greeting();
    let next = all.until(State::Asking).await;
    assert_eq!(questions(&next).len(), 2);
    all.answers("99").await;
    all.until(State::Ready).await;
}
