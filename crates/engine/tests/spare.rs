//! Files that Git ignores are in no commit and no backup. Git replaces them
//! without a word, so this program refuses, for real and in the preview.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::ignored::*;
use owo_git_domain::advice::Strategy;
use owo_git_engine::git::{Git, OperationStep, ResetMode};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Plan, Workspace};
use serde_json::{Value, json};

fn plan(value: Value) -> Plan {
    serde_json::from_value(value).unwrap()
}

async fn workspace(repo: &TestRepo) -> (Workspace, String, tempfile::TempDir) {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    (workspace, id, home)
}

async fn carry_out(git: &Git, plan: &Plan) -> Result<(), &'static str> {
    let done = match plan {
        Plan::Pull => git.forward().await,
        Plan::Switch { name, remote } => git.switch(name, *remote).await,
        Plan::Branch { name, start } => git.create_branch(name, start.as_deref()).await,
        Plan::Stash { message } => git.stash(message).await,
        Plan::Unstash { index } => git.unstash(*index).await.map(drop),
        Plan::Restore { backup } => git.restore_backup(backup).await,
        Plan::Step { step, .. } => git.step_operation(*step).await.map(drop),
        Plan::Pick { commit } => git.pick(commit).await.map(drop),
        Plan::Revert { commit } => git.revert(commit).await.map(drop),
        Plan::Reset { commit, mode } => git.reset(commit, *mode).await,
        Plan::Tidy { head, steps } => git.tidy(head, steps, true).await.map(drop),
        other => panic!("{other:?}"),
    };
    done.map_err(|error| error.code)
}

/// The preview and the operation say the same, nothing is changed, and the same
/// content is no reason to refuse.
async fn refused(what: &str, scene: fn() -> TestRepo, wanted: impl Fn(&TestRepo) -> Value) {
    let repo = scene();
    let wanted = plan(wanted(&repo));
    let before = repo.git(&["for-each-ref"]);
    repo.write(".env", MINE);
    let (own, id, _home) = workspace(&repo).await;
    let shown = own.forecast(&id, &wanted).await.unwrap_err();
    assert_eq!(
        (shown.code, shown.detail.as_str()),
        (REPLACES, ".env"),
        "{what}"
    );
    let git = repo.engine();
    assert_eq!(carry_out(&git, &wanted).await, Err(REPLACES), "{what}");
    assert_eq!(repo.read(".env"), MINE, "{what}");
    assert_eq!(
        repo.git(&["for-each-ref"]),
        before,
        "{what}: also no backup"
    );

    repo.write(".env", "KEY=theirs\n");
    assert!(own.forecast(&id, &wanted).await.is_ok(), "{what}: the same");
    assert_eq!(carry_out(&git, &wanted).await, Ok(()), "{what}: the same");
}

#[tokio::test]
async fn switching_and_pulling() {
    let switch = |name: &'static str, remote: bool| move |_: &TestRepo| json!({ "does": "switch", "name": name, "remote": remote });
    refused("switch", start, switch("other", false)).await;
    let only_there = || {
        let repo = with_upstream(start(), "origin/main");
        repo.git(&["branch", "-q", "-D", "other"]);
        repo
    };
    refused(
        "switch to a remote branch",
        only_there,
        switch("origin/other", true),
    )
    .await;
    refused(
        "new branch",
        start,
        |_| json!({ "does": "branch", "name": "x", "start": "other" }),
    )
    .await;
    let behind = || with_upstream(start(), "origin/other");
    refused("pull", behind, |_| json!({ "does": "pull" })).await;
}

#[tokio::test]
async fn picking_reverting_and_resetting() {
    refused(
        "pick",
        start,
        |_| json!({ "does": "pick", "commit": "added" }),
    )
    .await;
    refused(
        "revert",
        dropped,
        |_| json!({ "does": "revert", "commit": "HEAD" }),
    )
    .await;
    let reset = |_: &TestRepo| json!({ "does": "reset", "commit": "added", "mode": "hard" });
    refused("reset", start, reset).await;
    refused(
        "give up a merge",
        waiting,
        |_| json!({ "does": "step", "step": "abort" }),
    )
    .await;
}

#[tokio::test]
async fn tidying_up() {
    // `added` is on the remote, and the two commits after it are not.
    let scene = || {
        let repo = dropped();
        repo.with_remote();
        repo.git(&["update-ref", "refs/remotes/origin/main", "added"]);
        repo.git(&["update-ref", "-d", "refs/remotes/origin/topic"]);
        repo.write("d.txt", "d\n");
        repo.commit("d");
        repo
    };
    let steps = |repo: &TestRepo, turned: bool, message: Option<&str>| {
        let ids = repo.git(&["rev-list", "--reverse", "added..HEAD"]);
        let step = |id| json!({ "commit": id, "action": "keep", "message": message });
        let mut steps: Vec<Value> = ids.lines().map(step).collect();
        if turned {
            steps.reverse();
        }
        plan(json!({ "does": "tidy", "head": repo.head(), "steps": steps }))
    };
    // Git goes on from the first commit, and never back to where the file was.
    let repo = scene();
    repo.write(".env", MINE);
    let renamed = steps(&repo, false, Some("another name"));
    assert_eq!(carry_out(&repo.engine(), &renamed).await, Ok(()));
    assert_eq!(repo.read(".env"), MINE);
    // In another order, it has to.
    let repo = scene();
    repo.write(".env", MINE);
    let turned = steps(&repo, true, None);
    assert_eq!(carry_out(&repo.engine(), &turned).await, Err(REPLACES));
    assert_eq!(repo.read(".env"), MINE);
}

#[tokio::test]
async fn stashes() {
    refused(
        "take out",
        stashed,
        |_| json!({ "does": "unstash", "index": 0 }),
    )
    .await;
    let staged = || {
        let repo = start();
        repo.git(&["merge", "-q", "--ff-only", "added"]);
        repo.git(&["rm", "-q", "--cached", ".env"]);
        repo
    };
    refused("put aside", staged, |_| json!({ "does": "stash" })).await;
}

#[tokio::test]
async fn merging_and_rebasing() {
    use Strategy::{FastForward, Merge, Rebase};
    for (what, scene, source, strategy) in [
        (
            "fast-forward",
            start as fn() -> TestRepo,
            "other",
            FastForward,
        ),
        ("merge", diverged, "other", Merge),
        ("rebase", diverged, "other", Rebase),
        (
            "rebase onto what still has it",
            dropped_on_topic,
            "main",
            Rebase,
        ),
        ("rebase of what had it", came_and_went, "main", Rebase),
    ] {
        let repo = scene();
        repo.write(".env", MINE);
        let git = repo.engine();
        let refused = git.integrate(source, strategy, false).await.unwrap_err();
        assert_eq!(
            (refused.code, refused.detail.as_str()),
            (REPLACES, ".env"),
            "{what}"
        );
        assert_eq!(repo.read(".env"), MINE, "{what}");
        assert!(git.backups().await.unwrap().is_empty(), "{what}");
    }
    // Neither way is possible, so there is nothing to compare.
    let repo = diverged();
    repo.write(".env", MINE);
    assert_eq!(
        repo.engine().preview("other").await.unwrap_err().code,
        REPLACES
    );
}

/// Git leaves the file alone in these, so nobody is stopped.
#[tokio::test]
async fn what_git_leaves_alone_is_not_refused() {
    // We have dropped it, and they have not touched it.
    let repo = dropped_on_topic();
    repo.write(".env", MINE);
    let git = repo.engine();
    assert!(git.preview("main").await.is_ok());
    git.integrate("main", Strategy::Merge, false).await.unwrap();
    // Nothing is new there, but a rebase takes our merge apart, from `main` on.
    let rebase = git.integrate("main", Strategy::Rebase, false).await;
    assert_eq!(rebase.unwrap_err().code, REPLACES);
    repo.git(&["reset", "-q", "--keep", "HEAD~1"]);
    git.integrate("added", Strategy::Rebase, false)
        .await
        .unwrap();
    git.reset("added", ResetMode::Mixed).await.unwrap();
    assert_eq!(repo.read(".env"), MINE);

    // Staged as deleted, and a new branch from the same commit.
    let repo = start();
    repo.git(&["merge", "-q", "--ff-only", "added"]);
    repo.git(&["rm", "-q", "--cached", ".env"]);
    repo.write(".env", MINE);
    repo.engine().create_branch("new", None).await.unwrap();
    assert_eq!(repo.read(".env"), MINE);

    // Built and downloaded things can be made again.
    let repo = start();
    repo.git(&["switch", "-q", "other"]);
    repo.write("node_modules/x.js", "theirs\n");
    repo.git(&["add", "--force", "node_modules"]);
    repo.git(&["commit", "-q", "-m", "packages"]);
    repo.git(&["switch", "-q", "main"]);
    repo.write("node_modules/x.js", "mine\n");
    repo.engine().switch("other", false).await.unwrap();
}

#[tokio::test]
async fn restoring_a_backup() {
    let repo = start();
    repo.git(&["merge", "-q", "--ff-only", "other"]);
    let git = repo.engine();
    git.reset("HEAD~2", ResetMode::Hard).await.unwrap();
    let backup = git.backups().await.unwrap().remove(0);
    repo.write(".env", MINE);
    let refused = git.restore_backup(&backup.id).await.unwrap_err();
    assert_eq!(refused.code, REPLACES);
    assert_eq!(git.backups().await.unwrap().len(), 1);
    gone(&repo);
    git.restore_backup(&backup.id).await.unwrap();
    assert_eq!(repo.read(".env"), "KEY=theirs\n");
}

#[tokio::test]
async fn folders_letters_and_links() {
    let far = || {
        let repo = start();
        repo.git(&["switch", "-q", "other"]);
        repo.write("out/report.txt", "theirs\n");
        repo.git(&["add", "--force", "out"]);
        repo.git(&["commit", "-q", "-m", "report"]);
        repo.git(&["switch", "-q", "main"]);
        repo
    };
    let switch = async |repo: &TestRepo| {
        let done = repo.engine().switch("other", false).await;
        done.map_err(|error| (error.code, error.detail))
    };
    let kept = |names: &str| Err((REPLACES, names.to_owned()));
    // In a folder that is ignored as a whole, only the same file counts.
    let repo = far();
    repo.write("out/mine.txt", "mine\n");
    assert_eq!(switch(&repo).await, Ok(()));
    let repo = far();
    repo.write("out/report.txt", "mine\n");
    assert_eq!(switch(&repo).await, kept("out/report.txt"));
    // A folder where a file will be, and the other way round.
    let repo = start();
    repo.write(".env/key.txt", "mine\n");
    assert_eq!(switch(&repo).await, kept(".env/"));
    assert_eq!(repo.read(".env/key.txt"), "mine\n");
    let repo = far();
    repo.write(".gitignore", "out\n");
    repo.commit("other rules");
    repo.write("out", "mine\n");
    assert_eq!(switch(&repo).await, kept("out"));
    // Where capital letters make no difference, it is the same file.
    let repo = start();
    repo.git(&["config", "core.ignorecase", "true"]);
    repo.write(".env", MINE);
    assert_eq!(switch(&repo).await, kept(".env"));
    // Only the first names are listed.
    let repo = start();
    repo.git(&["switch", "-q", "other"]);
    for at in 0..8 {
        repo.write(&format!("{at}.log"), "theirs\n");
    }
    repo.git(&["add", "--force", "."]);
    repo.git(&["commit", "-q", "-m", "logs"]);
    repo.git(&["switch", "-q", "main"]);
    for at in 0..8 {
        repo.write(&format!("{at}.log"), "mine\n");
    }
    let names = "0.log, 1.log, 2.log, 3.log, 4.log … (+3)";
    assert_eq!(switch(&repo).await, kept(names));
    #[cfg(unix)]
    {
        // What a link leads to stays where it is.
        let repo = start();
        let away = repo.path.with_extension("away");
        std::fs::write(&away, MINE).unwrap();
        std::os::unix::fs::symlink(&away, repo.path.join(".env")).unwrap();
        assert_eq!(switch(&repo).await, Ok(()));
        assert_eq!(std::fs::read_to_string(&away).unwrap(), MINE);
    }
}

#[tokio::test]
async fn going_on_with_a_rebase() {
    // The first commit is in conflict, and a later one has the file.
    let repo = start();
    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.write("file.txt", "topic\n");
    repo.commit("topic");
    add_env(&repo, "add env");
    drop_env(&repo, "drop env");
    repo.git(&["switch", "-q", "main"]);
    repo.write("file.txt", "main\n");
    repo.commit("main");
    repo.git(&["switch", "-q", "topic"]);
    gone(&repo);
    assert!(!repo.try_git(&["rebase", "main"]).0);
    repo.write("file.txt", "both\n");
    repo.git(&["add", "file.txt"]);
    repo.write(".env", MINE);
    let git = repo.engine();
    for step in [OperationStep::Continue, OperationStep::Skip] {
        let refused = git.step_operation(step).await.unwrap_err();
        assert_eq!(refused.code, REPLACES, "{step:?}");
    }
    assert_eq!(repo.read(".env"), MINE);
    git.step_operation(OperationStep::Abort).await.unwrap();
    assert_eq!(repo.read(".env"), MINE);
}
