//! Commands of agents that nobody wants to see beforehand. What nobody can try
//! out is asked about all the same, and nothing goes that no backup has.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::guarded::{Fixture, questions, wish};
use common::ignored::{MINE, start};
use common::lost::add_library;
use owo_git_domain::task::State;
use owo_git_engine::git::Wish;
use owo_git_engine::workspace::Verdict;

fn says_no(verdict: Verdict) -> String {
    match verdict {
        Verdict::No(why) => why.into_owned(),
        other => panic!("{other:?}"),
    }
}

#[tokio::test]
async fn what_cannot_be_rehearsed_is_asked_about() {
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
        (&["sparse-checkout", "set", "src"], "out_of_sight"),
        (&["worktree", "prune"], "out_of_sight"),
        // Only the old records of Git lead to some commits.
        (&["reflog", "expire", "--all"], "out_of_sight"),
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
        &["worktree", "add", "-q", "-b", "more", "../more"],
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
    assert_eq!(shown.unknown.as_deref(), Some("out_of_sight"));
    std::fs::write(further.join("new.txt"), "new\n").unwrap();
    all.decides(&id, true).await;
    let why = says_no(waiting.await.unwrap());
    assert!(why.contains(": new.txt."), "{why}");
}

/// The same in a submodule, which another command would delete.
#[tokio::test]
async fn new_work_in_a_submodule_is_kept_also_after_a_yes() {
    let all = Fixture::at_work().await;
    let repo = all.repo();
    add_library(repo, &start(), "lib");
    let waiting = all.wishes(wish(&repo.path, &["rm", "lib"]));
    let (id, _, shown) = all.git_question().await;
    assert_eq!(shown.unknown, None);
    repo.write("lib/.env", MINE);
    all.decides(&id, true).await;
    let why = says_no(waiting.await.unwrap());
    assert!(why.contains(": lib/.env."), "{why}");
}

/// Then it is about the project, but nobody can say which of its folders. A
/// command that names a folder together with its own storage is an ordinary one.
#[tokio::test]
async fn only_a_folder_of_the_project_can_be_rehearsed() {
    let all = Fixture::at_work().await;
    let repo = all.repo();
    repo.write("src/a.txt", "a\n");
    repo.commit("a folder");
    repo.git(&["branch", "topic"]);
    let further = repo.path.with_file_name("further");
    let place = further.to_str().unwrap();
    repo.git(&["worktree", "add", "-q", "-b", "x", place]);
    std::fs::write(further.join("new.txt"), "new\n").unwrap();
    let storage = repo.path.join(".git");
    let named = format!("--git-dir={}", storage.display());
    let before = (repo.git(&["for-each-ref"]), all.git_questions());
    for on in [true, false] {
        all.shows_previews(on);
        for (folder, args) in [
            (&storage, &["branch", "-D", "topic"][..]),
            (&repo.path, &["-C", ".git", "worktree", "prune"]),
            (&repo.path.join("src"), &[named.as_str(), "reset", "--hard"]),
            (&further, &[named.as_str(), "reset", "--hard", "HEAD~1"]),
        ] {
            let why = says_no(all.wishes(wish(folder, args)).await.unwrap());
            assert!(
                why.contains("Run the command in the folder"),
                "{args:?}: {why}"
            );
        }
    }
    assert_eq!((repo.git(&["for-each-ref"]), all.git_questions()), before);

    let own = wish(&repo.path, &["--git-dir=.git", "branch", "new"]);
    assert_eq!(
        all.wishes(own).await.unwrap(),
        Verdict::Go { checked: true }
    );
    let other = TestRepo::new();
    let own = wish(&other.path, &["-C", ".git", "branch", "new"]);
    assert_eq!(
        all.wishes(own).await.unwrap(),
        Verdict::Go { checked: false }
    );
}

/// Many people have set one for themselves. Most commands never open it.
#[tokio::test]
async fn an_editor_counts_only_where_it_opens() {
    let all = Fixture::at_work().await;
    let repo = all.repo();
    all.shows_previews(false);
    let with_editor = |args: &[&str]| Wish {
        editor: true,
        ..wish(&repo.path, args)
    };
    for args in [
        &["add", "file.txt"][..],
        &["commit", "--allow-empty", "-m", "x"],
        &["switch", "-c", "new"],
    ] {
        let verdict = all.wishes(with_editor(args)).await.unwrap();
        assert_eq!(verdict, Verdict::Go { checked: true }, "{args:?}");
    }
    assert_eq!(all.git_questions(), 0);
    let waiting = all.wishes(with_editor(&["commit", "--amend"]));
    let (id, _, shown) = all.git_question().await;
    assert_eq!(shown.unknown.as_deref(), Some("starts_programs"));
    all.decides(&id, false).await;
    says_no(waiting.await.unwrap());
}
