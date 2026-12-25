//! Commands of agents that nobody wants to see beforehand. What nobody can try
//! out is asked about all the same, and nothing goes that no backup has.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::guarded::{Fixture, questions, wish};
use common::ignored::MINE;
use owo_git_domain::task::State;
use owo_git_engine::workspace::Verdict;

fn says_no(verdict: Verdict) -> String {
    match verdict {
        Verdict::No(why) => why.into_owned(),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn what_cannot_be_rehearsed_is_always_asked_about() {
    let all = Fixture::at_work().await;
    let repo = all.repo();
    repo.write(".gitignore", ".env\n");
    repo.commit("rules");
    repo.git(&["switch", "-q", "-c", "other"]);
    repo.write(".env", "KEY=theirs\n");
    repo.git(&["add", "--force", ".env"]);
    repo.git(&["commit", "-q", "-m", "env"]);
    repo.git(&["switch", "-q", "main"]);
    repo.write(".env", MINE);
    all.shows_previews(false);
    for (args, why) in [
        // It would replace the file, and a trial run does not know the setting.
        (&["-c", "x=y", "switch", "other"][..], "starts_programs"),
        (&["--icase-pathspecs", "clean", "-fdx"], "unfamiliar"),
        (&["switch", "--no-such-option", "other"], "unfamiliar"),
        (&["read-tree", "--reset", "-u", "other"], "unfamiliar"),
        (&["sparse-checkout", "set", "src"], "unfamiliar"),
        (&["worktree", "prune"], "starts_programs"),
        (&["commit", "-S", "-m", "x"], "unfamiliar"),
        (&["no-such-command"], "unfamiliar"),
    ] {
        let before = all.git_questions();
        let waiting = all.wishes(wish(&repo.path, args));
        let (id, command, shown) = all.git_question().await;
        assert_eq!(shown.unknown.as_deref(), Some(why), "{args:?}");
        assert_eq!(command, format!("git {}", args.join(" ")));
        all.decides(&id, false).await;
        says_no(waiting.await.unwrap());
        assert_eq!(all.git_questions(), before + 1, "{args:?}");
    }
    assert_eq!(repo.read(".env"), MINE);

    // What can be tried out, and loses nothing, still runs at once.
    let before = all.git_questions();
    for args in [
        &["add", "file.txt"][..],
        &["switch", "-c", "new"],
        &["reset", "--hard"],
    ] {
        let verdict = all.wishes(wish(&repo.path, args)).await.unwrap();
        assert_eq!(verdict, Verdict::Go { checked: true }, "{args:?}");
    }
    assert_eq!(all.git_questions(), before);
}

/// The agent asks for a line, and the stand-in for `git` for the command in it.
/// One of the two questions is enough.
#[tokio::test]
async fn it_is_asked_about_once() {
    let all = Fixture::guarded().await;
    all.shows_previews(false);
    all.says("git worktree prune").await;
    let ready = all.until(State::Ready).await;
    assert_eq!(questions(&ready).len(), 1, "{:?}", ready.steps);
    // This one runs at once when it arrives, so it has to be asked about here.
    all.says("git add file.txt").await;
    let asking = all.until(State::Asking).await;
    assert_eq!(questions(&asking).len(), 2);
}

#[tokio::test]
async fn another_folder_of_the_project_counts_as_the_project() {
    let all = Fixture::at_work().await;
    let repo = all.repo();
    let further = repo.path.with_file_name("further");
    let place = further.to_str().unwrap();
    repo.git(&["worktree", "add", "-q", "-b", "x", place]);
    std::fs::write(further.join("file.txt"), "work\n").unwrap();

    // Whoever decides sees where it happens, and what.
    let waiting = all.wishes(wish(&further, &["reset", "--hard"]));
    let (id, command, shown) = all.git_question().await;
    assert_eq!(command, format!("git -C {place} reset --hard"));
    assert_eq!((shown.unknown, shown.files_total), (None, 1));
    all.decides(&id, true).await;
    assert_eq!(waiting.await.unwrap(), Verdict::Go { checked: true });
    let backups = repo.engine().backups().await.unwrap();
    let mut files = backups.iter().map(|backup| {
        let file = format!("{}:file.txt", backup.commit);
        repo.git(&["show", &file])
    });
    assert!(files.any(|text| text == "work"), "{backups:?}");

    all.shows_previews(false);
    let before = all.git_questions();
    std::fs::write(further.join("new.txt"), "new\n").unwrap();
    for args in [
        &["worktree", "remove", "--force", place][..],
        // From inside of the folder itself.
        &["-C", place, "worktree", "remove", "--force", "."],
    ] {
        let verdict = all.wishes(wish(&repo.path, args)).await.unwrap();
        let why = says_no(verdict);
        assert!(why.contains(": file.txt, new.txt."), "{why}");
    }
    assert_eq!(all.git_questions(), before, "nobody was asked");
}

/// Somebody goes on working in a folder while the question about it is open.
#[tokio::test]
async fn new_work_in_a_folder_is_kept_also_after_a_yes() {
    let all = Fixture::at_work().await;
    let repo = all.repo();
    let further = repo.path.with_file_name("further");
    let place = further.to_str().unwrap();
    repo.git(&["worktree", "add", "-q", "-b", "x", place]);
    let waiting = all.wishes(wish(&repo.path, &["worktree", "remove", "--force", place]));
    let (id, _, shown) = all.git_question().await;
    assert_eq!(shown.unknown.as_deref(), Some("starts_programs"));
    std::fs::write(further.join("new.txt"), "new\n").unwrap();
    all.decides(&id, true).await;
    let why = says_no(waiting.await.unwrap());
    assert!(why.contains(": new.txt."), "{why}");
}
