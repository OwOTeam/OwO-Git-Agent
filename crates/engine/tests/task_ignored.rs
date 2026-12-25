//! Files that Git ignores are in no commit and no backup. They go with the
//! folder of a task only after the user has seen them.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::task_folder::{Fixture, fixture, folder_of, git};
use owo_git_domain::task::State;
use owo_git_engine::workspace::{Agreed, IgnoredFiles, Task};

const UNSEEN: &str = "task_holds_ignored";

fn write(folder: &Path, name: &str) {
    let file = folder.join(name);
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    std::fs::write(file, "KEY=1\n").unwrap();
}

/// A task that is ready, in a project that ignores these.
async fn ready() -> (Fixture, Task) {
    let all = fixture().await;
    let rules = ".env\n*.pdf\n*.log\nnode_modules\n__pycache__/\ntarget/\nout/\nempty/\n";
    all.repo.write(".gitignore", rules);
    all.repo.write("build/release.sh", "echo\n");
    all.repo.commit("rules");
    let task = all.ready(true).await;
    (all, task)
}

async fn seen(all: &Fixture, task: &Task) -> IgnoredFiles {
    all.workspace.task_ignored(&all.id, &task.id).await.unwrap()
}

/// Agrees to lose what was shown.
async fn finish(
    all: &Fixture,
    task: &Task,
    accept: bool,
    shown: &IgnoredFiles,
) -> Result<State, &'static str> {
    let agreed = Agreed {
        ignored: shown.state.clone(),
        ..Agreed::default()
    };
    let own = &all.workspace;
    let done = if accept {
        let words = "feat: make it";
        own.accept_task(&all.id, &task.id, words, &[], &agreed)
            .await
    } else {
        own.discard_task(&all.id, &task.id, &agreed).await
    };
    done.map(|task| task.state).map_err(|error| error.code)
}

#[tokio::test]
async fn accepting_names_them_before_they_go() {
    let (all, task) = ready().await;
    let folder = folder_of(&task);
    write(&folder, ".env");
    write(&folder, "docs/report.pdf");
    let start = git(&folder, &["rev-parse", "HEAD"]);
    assert_eq!(all.accept(&task).await.unwrap_err().code, UNSEEN);
    // Nothing has happened yet.
    assert_eq!(git(&folder, &["rev-parse", "HEAD"]), start);
    assert!(folder.join(".env").is_file() && folder.join("made.txt").is_file());

    let shown = seen(&all, &task).await;
    assert_eq!(shown.total, 2);
    assert_eq!(shown.paths, [".env", "docs/"]);
    let done = finish(&all, &task, true, &shown).await;
    assert_eq!(done, Ok(State::Accepted));
    assert!(!folder.exists());
}

#[tokio::test]
async fn taking_back_names_them_before_they_go() {
    let (all, task) = ready().await;
    let folder = folder_of(&task);
    write(&folder, ".env");
    assert_eq!(all.discard(&task, &[]).await.unwrap_err().code, UNSEEN);
    assert!(folder.join(".env").is_file() && folder.join("made.txt").is_file());

    let shown = seen(&all, &task).await;
    let done = finish(&all, &task, false, &shown).await;
    assert_eq!(done, Ok(State::Discarded));
    assert!(!folder.exists());
}

#[tokio::test]
async fn what_can_be_made_again_is_no_question() {
    for accept in [true, false] {
        let (all, task) = ready().await;
        let folder = folder_of(&task);
        write(&folder, "node_modules/x/index.js");
        write(&folder, "web/node_modules/y/.env");
        write(&folder, "web/page.txt");
        write(&folder, "target/debug/app");
        write(&folder, "web/__pycache__/page.pyc");
        // Git gives a folder with nothing else in it as one entry.
        write(&folder, "tool/node_modules/z/index.js");
        std::fs::create_dir(folder.join("empty")).unwrap();
        // The content of a link is somewhere else, and stays there.
        #[cfg(unix)]
        {
            use std::os::unix::fs::symlink;
            symlink(&all.repo.path, folder.join("shared.log")).unwrap();
            std::fs::create_dir_all(folder.join("out/links")).unwrap();
            symlink(&all.repo.path, folder.join("out/links/one")).unwrap();
        }
        assert_eq!(seen(&all, &task).await, IgnoredFiles::default());
        let done = finish(&all, &task, accept, &IgnoredFiles::default()).await;
        assert!(done.is_ok(), "{done:?}");
        assert!(!folder.exists());
        assert!(all.repo.path.join("build/release.sh").is_file());
    }
    // Only the folder itself is judged by its name. Here it is part of the project.
    let (all, task) = ready().await;
    write(&folder_of(&task), "build/.env");
    assert_eq!(seen(&all, &task).await.paths, ["build/.env"]);
}

#[tokio::test]
async fn more_than_what_was_shown_is_another_question() {
    for accept in [true, false] {
        let (all, task) = ready().await;
        let folder = folder_of(&task);
        for at in 10..35 {
            write(&folder, &format!("{at}.log"));
        }
        let shown = seen(&all, &task).await;
        assert_eq!((shown.paths.len(), shown.total), (20, 25));
        // Not among the names that are given, but it counts.
        write(&folder, "z.pdf");
        let done = finish(&all, &task, accept, &shown).await;
        assert_eq!(done, Err(UNSEEN));
        assert!(folder.join("z.pdf").is_file());
        let shown = seen(&all, &task).await;
        assert_eq!(shown.total, 26);
        assert!(finish(&all, &task, accept, &shown).await.is_ok());
    }
}
