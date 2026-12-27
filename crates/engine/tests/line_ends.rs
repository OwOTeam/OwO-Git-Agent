//! A file can stand in the folder in another way than Git would write it, for
//! example without the ends of lines that Windows uses. It is unchanged all the
//! same, so nothing that is rehearsed may stumble over it.
#![allow(clippy::unwrap_used)]

mod common;

use std::fs::File;
use std::time::{Duration, SystemTime};

use common::TestRepo;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Forecast, Plan, Workspace};
use serde_json::{Value, json};

struct World {
    repo: TestRepo,
    workspace: Workspace,
    id: String,
    _home: tempfile::TempDir,
}

impl World {
    async fn of(repo: TestRepo) -> Self {
        let home = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let id = workspace.add(&repo.path).await.unwrap().id;
        World {
            repo,
            workspace,
            id,
            _home: home,
        }
    }

    async fn look(&self, plan: Value) -> owo_git_engine::Result<Forecast> {
        let plan: Plan = serde_json::from_value(plan).unwrap();
        self.workspace.forecast(&self.id, &plan).await
    }

    /// Looks at the pull, which shows no change that nobody made, and pulls.
    async fn pulls(&self) {
        assert_eq!(self.repo.git(&["status", "--porcelain"]), "");
        let found = self.look(json!({ "does": "pull" })).await.unwrap();
        let after = &found.rehearsal.as_ref().unwrap().after;
        assert_eq!((after.staged.len(), after.unstaged.len()), (0, 0));
        let seen = Some(found.seen.as_str());
        self.workspace.pull(&self.id, seen).await.unwrap();
        assert_eq!(self.repo.git(&["status", "--porcelain"]), "");
    }
}

/// Commits a file that is older than the index, or Git would read it again.
fn commit_old(repo: &TestRepo, file: &str, text: &str) {
    repo.write(file, text);
    let old = SystemTime::now() - Duration::from_secs(60);
    let options = File::options().write(true).open(repo.path.join(file));
    options.unwrap().set_modified(old).unwrap();
    repo.commit("feat: a file");
}

#[tokio::test]
async fn a_file_with_the_ends_of_another_system_is_no_change() {
    let repo = TestRepo::new();
    commit_old(&repo, "notes.txt", "one\ntwo\nthree\n");
    let remote = repo.with_remote();
    repo.colleague_pushes(&remote, "notes.txt", "one\ntwo\nthree\nfour\n", "feat: 4");
    // Written by a program with `\n`. Git itself would write `\r\n` from now on.
    repo.git(&["config", "core.autocrlf", "true"]);
    World::of(repo).await.pulls().await;
}

#[tokio::test]
async fn a_file_that_a_new_rule_would_convert_is_no_change() {
    let repo = TestRepo::new();
    commit_old(&repo, "notes.txt", "one\r\ntwo\r\n");
    commit_old(&repo, ".gitattributes", "*.txt text\n");
    let remote = repo.with_remote();
    repo.colleague_pushes(&remote, "other.md", "1\n", "feat: one");
    World::of(repo).await.pulls().await;
}

#[tokio::test]
async fn a_real_change_is_still_one() {
    let repo = TestRepo::new();
    commit_old(&repo, "notes.txt", "one\ntwo\nthree\n");
    commit_old(&repo, "same-size.txt", "one\n");
    let remote = repo.with_remote();
    repo.colleague_pushes(&remote, "notes.txt", "one\ntwo\nthree\nfour\n", "feat: 4");
    repo.git(&["config", "core.autocrlf", "true"]);
    repo.write("notes.txt", "MINE\ntwo\nthree\n");
    repo.write("same-size.txt", "two\n");
    repo.write("new.txt", "new\n");
    repo.git(&["add", "--intent-to-add", "new.txt"]);
    let world = World::of(repo).await;

    let before = world.repo.engine().moment().await.unwrap();
    assert_eq!(before.unstaged.len(), 3);
    let plan = json!({ "does": "branch", "name": "side", "start": "HEAD" });
    let shown = world.look(plan).await.unwrap().rehearsal.unwrap().after;
    assert_eq!(shown.unstaged, before.unstaged);
    assert_eq!(shown.staged, before.staged);

    // The rehearsal says what Git says about the real folder.
    let rehearsed = world.look(json!({ "does": "pull" })).await.unwrap_err();
    let carried_out = world.repo.engine().pull().await.unwrap_err();
    assert_eq!(rehearsed.code, carried_out.code);
}
