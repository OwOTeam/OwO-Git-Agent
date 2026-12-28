//! A file can stand in the folder in another way than Git would write it, for
//! example without the ends of lines that Windows uses. It is unchanged all the
//! same, so nothing that is rehearsed may stumble over it.
#![allow(clippy::unwrap_used)]

mod common;

use std::fs::File;
use std::time::{Duration, SystemTime};

use common::TestRepo;
use common::asking::{ask, chat_server, fixture};
use owo_git_domain::chat::{Consent, Question};
use owo_git_domain::rehearsal::Rehearsal;
use owo_git_domain::task::Outcome;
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

fn one_new_file() -> TestRepo {
    let repo = TestRepo::empty();
    for path in ["one.txt", "two.txt", "three.txt", "four.txt"] {
        commit_old(&repo, path, "first\nsecond\n");
    }
    repo.git(&["config", "core.autocrlf", "true"]);
    repo.write("TODO.md", "- [ ] New task\r\n");
    repo.git(&["add", "TODO.md"]);
    repo
}

fn previews_only_the_new_file(shown: &Rehearsal) {
    assert!(shown.before.unstaged.is_empty(), "{:?}", shown.before);
    assert!(shown.after.unstaged.is_empty(), "{:?}", shown.after);
    assert_eq!(shown.before.staged.len(), 1);
    assert_eq!(shown.before.staged[0].path, "TODO.md");
    assert!(shown.after.staged.is_empty());
}

fn committed_only_the_new_file(repo: &TestRepo) {
    assert_eq!(
        repo.git(&["diff", "--name-only", "HEAD^", "HEAD"]),
        "TODO.md"
    );
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
}

#[tokio::test]
async fn a_commit_proposed_in_chat_leaves_the_old_files_alone() {
    let args = json!({ "args": ["commit", "-m", "Add a task"] });
    let server = chat_server(&[("propose_git", args)]).await;
    let it = fixture(one_new_file(), "ollama", &server.url).await;
    let (answer, questions, _) = ask(&it, Consent::Once).await;
    assert_eq!(answer.unwrap().used[0].outcome, Outcome::Done);
    let [Question::Git { rehearsal, .. }] = &questions[..] else {
        panic!("{questions:?}");
    };
    previews_only_the_new_file(rehearsal.as_ref().unwrap());
    committed_only_the_new_file(&it.repo);
}

#[tokio::test]
async fn a_single_file_commit_preview_leaves_the_old_files_alone() {
    let world = World::of(one_new_file()).await;
    let plan = json!({ "does": "commit_file", "path": "TODO.md", "message": "Add a task" });
    let found = world.look(plan).await.unwrap();
    previews_only_the_new_file(found.rehearsal.as_ref().unwrap());
    world
        .workspace
        .commit_list(&world.id, "TODO.md", "Add a task", &[], Some(&found.seen))
        .await
        .unwrap();
    committed_only_the_new_file(&world.repo);
}

#[tokio::test]
async fn an_ordinary_commit_leaves_the_old_files_alone() {
    let world = World::of(one_new_file()).await;
    // The Changes view confirms the staged list from status, without a forecast.
    let before = world.repo.engine().status().await.unwrap();
    assert!(before.unstaged.is_empty());
    assert_eq!(before.staged.len(), 1);
    assert_eq!(before.staged[0].path, "TODO.md");
    world
        .workspace
        .commit(&world.id, "Add a task", false, &[])
        .await
        .unwrap();
    committed_only_the_new_file(&world.repo);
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
