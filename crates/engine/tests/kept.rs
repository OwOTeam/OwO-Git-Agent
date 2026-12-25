//! What a preview says is kept as a backup can be got back afterwards. This
//! holds for everything the user can do, not only for what is listed today.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::HashSet;

use common::TestRepo;
use owo_git_domain::rehearsal::Rehearsal;
use owo_git_engine::git::{Git, NewTag, OperationStep};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Plan, Workspace};
use serde_json::{Value, json};

/// Does it with the functions that the interface reaches. A new operation does
/// not compile before it is here. If it can take commits away, it also needs a
/// scene below.
async fn carry_out(git: &Git, plan: &Plan) {
    let done = match plan {
        Plan::Pull => git.forward().await,
        Plan::Push { mode } => git.push(*mode).await,
        Plan::Switch { name, remote } => git.switch(name, *remote).await,
        Plan::Branch { name, start } => git.create_branch(name, start.as_deref()).await,
        Plan::DeleteBranch { name } => git.delete_branch(name, true).await,
        Plan::DeleteRemoteBranch { name } => git.delete_remote_branch(name).await,
        Plan::Prune { name } => git.prune_remote(name).await,
        Plan::Stash { message } => git.stash(message).await,
        Plan::Unstash { index } => git.unstash(*index).await.map(drop),
        Plan::Step { step } => git.step_operation(*step).await.map(drop),
        Plan::Pick { commit } => git.pick(commit).await.map(drop),
        Plan::Revert { commit } => git.revert(commit).await.map(drop),
        Plan::Reset { commit, mode } => git.reset(commit, *mode).await,
        Plan::Tidy { head, steps } => git.tidy(head, steps, true).await.map(drop),
        Plan::Tag {
            name,
            target,
            message,
        } => {
            let tag = NewTag {
                name: name.clone(),
                target: target.clone(),
                message: message.clone(),
                sign: false,
            };
            git.create_tag(&tag).await
        }
        Plan::SignTag { name } => git.renew_tag(name, false).await,
        // These only add commits, and the last two only to a wiki.
        Plan::PushTags { .. } | Plan::CommitWiki { .. } | Plan::SyncWiki => Ok(()),
    };
    done.unwrap();
}

/// As the page counts them: neither there afterwards, nor in a new version.
fn gone(shown: &Rehearsal) -> Vec<String> {
    let now: HashSet<_> = shown.after.dots.iter().map(|dot| &dot.id).collect();
    let versions: HashSet<_> = shown.after.dots.iter().flat_map(|dot| &dot.from).collect();
    let stays = |id| now.contains(id) || versions.contains(id);
    let old = shown.before.dots.iter().map(|dot| &dot.id);
    old.filter(|id| !stays(*id)).cloned().collect()
}

/// `count` commits are said to be gone, and all of them can be brought back.
async fn keeps(scene: &str, repo: TestRepo, plan: Value, count: usize) {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    let plan: Plan = serde_json::from_value(plan).unwrap();
    let shown = workspace.forecast(&id, &plan).await.unwrap().rehearsal;
    let lost = gone(&shown.unwrap());
    assert_eq!(lost.len(), count, "{scene}");
    let git = repo.engine();
    carry_out(&git, &plan).await;
    let leads = |commit: &str, from: &str| {
        let args = ["merge-base", "--is-ancestor", commit, from];
        repo.try_git(&args).0
    };
    let is_here = |commit: &str| {
        let branches = ["for-each-ref", "--contains", commit, "refs/heads"];
        leads(commit, "HEAD") || !repo.git(&branches).is_empty()
    };
    assert!(!lost.iter().any(|commit| is_here(commit)), "{scene}");
    for commit in &lost {
        // It came back together with the one after it.
        if is_here(commit) {
            continue;
        }
        let backups = git.backups().await.unwrap();
        let kept = backups.iter().find(|b| leads(commit, &b.commit));
        let kept = kept.unwrap_or_else(|| panic!("{scene}: no backup of {commit}"));
        git.restore_backup(&kept.id).await.unwrap();
        assert!(is_here(commit), "{scene}: {commit} did not come back");
    }
}

/// `main` checked out, and a commit that no branch leads to.
fn loose() -> TestRepo {
    let repo = TestRepo::new();
    repo.git(&["checkout", "-q", "--detach"]);
    repo.write("loose.txt", "x\n");
    repo.commit("loose");
    repo
}

/// `diverged`, stopped at the second commit of `topic`.
fn rebasing() -> TestRepo {
    let repo = TestRepo::diverged();
    assert!(!repo.try_git(&["rebase", "main"]).0);
    repo
}

/// `side` is only on the remote, with a commit of its own.
fn only_there() -> TestRepo {
    let repo = TestRepo::new();
    repo.with_remote();
    repo.git(&["switch", "-q", "-c", "side"]);
    repo.write("side.txt", "x\n");
    repo.commit("side");
    repo.git(&["push", "-q", "origin", "side"]);
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-q", "-D", "side"]);
    repo
}

#[tokio::test]
async fn leaving_or_deleting_a_branch() {
    let switch = json!({ "does": "switch", "name": "main" });
    keeps("switch", loose(), switch, 1).await;
    let repo = loose();
    repo.with_remote();
    repo.git(&["branch", "-q", "-D", "main"]);
    let switch = json!({ "does": "switch", "name": "origin/main", "remote": true });
    keeps("switch to a remote branch", repo, switch, 1).await;
    let branch = json!({ "does": "branch", "name": "new", "start": "main" });
    keeps("new branch", loose(), branch, 1).await;

    let repo = TestRepo::diverged();
    repo.git(&["switch", "-q", "main"]);
    let delete = json!({ "does": "delete_branch", "name": "topic" });
    keeps("delete", repo, delete, 2).await;
    let delete = json!({ "does": "delete_remote_branch", "name": "origin/side" });
    keeps("delete on the remote", only_there(), delete, 1).await;
    let repo = only_there();
    let remote = repo.path.with_file_name("remote.git");
    let there = ["--git-dir", remote.to_str().unwrap()];
    repo.git(&[&there[..], &["branch", "-q", "-D", "side"]].concat());
    let prune = json!({ "does": "prune", "name": "origin" });
    keeps("prune", repo, prune, 1).await;
}

#[tokio::test]
async fn moving_a_branch() {
    let reset = json!({ "does": "reset", "commit": "main", "mode": "hard" });
    keeps("reset", TestRepo::diverged(), reset, 2).await;
    let reset = json!({ "does": "reset", "commit": "main", "mode": "hard" });
    keeps("reset without a branch", loose(), reset, 1).await;

    let repo = TestRepo::diverged();
    let (first, head) = (repo.git(&["rev-parse", "HEAD~1"]), repo.head());
    let steps =
        json!([{ "commit": first, "action": "drop" }, { "commit": head, "action": "keep" }]);
    let tidy = json!({ "does": "tidy", "head": head, "steps": steps });
    // The base commit is on the remote of nobody, so it belongs to the list.
    repo.git(&["update-ref", "refs/remotes/origin/main", "main"]);
    keeps("tidy", repo, tidy, 1).await;

    let repo = TestRepo::new();
    repo.with_remote();
    repo.write("mine.txt", "x\n");
    repo.commit("pushed");
    repo.git(&["push", "-q"]);
    repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
    repo.write("other.txt", "y\n");
    repo.commit("instead");
    let push = json!({ "does": "push", "mode": "force_with_lease" });
    keeps("force", repo, push, 1).await;
}

#[tokio::test]
async fn ending_what_was_begun_in_another_program() {
    let step = |step: &str| json!({ "does": "step", "step": step });
    // Which has left no backup, so this is the only chance to make one.
    keeps("give up a rebase", rebasing(), step("abort"), 1).await;
    // Both old ones, also the one that has a new version since before.
    keeps("leave out a commit", rebasing(), step("skip"), 2).await;
    let repo = TestRepo::diverged();
    repo.git(&["switch", "-q", "main"]);
    assert!(!repo.try_git(&["cherry-pick", "topic~1", "topic"]).0);
    keeps("give up several picks", repo, step("abort"), 1).await;
    let repo = TestRepo::diverged();
    repo.git(&["checkout", "-q", "--detach", "main"]);
    assert!(!repo.try_git(&["cherry-pick", "topic~1", "topic"]).0);
    keeps("the same without a branch", repo, step("abort"), 1).await;
}

/// Git shows the old commits nowhere during such a rebase.
#[tokio::test]
async fn a_rebase_without_a_branch_keeps_the_old_commits() {
    let repo = TestRepo::diverged();
    let old = repo.head();
    repo.git(&["checkout", "-q", "--detach"]);
    repo.git(&["branch", "-q", "-D", "topic"]);
    assert!(!repo.try_git(&["rebase", "main"]).0);
    let git = repo.engine();
    git.step_operation(OperationStep::Skip).await.unwrap();
    let backup = git.backups().await.unwrap().remove(0);
    assert_eq!((backup.branch.as_str(), &backup.commit), ("", &old));
    git.switch("main", false).await.unwrap();
    git.restore_backup(&backup.id).await.unwrap();
    assert_eq!(repo.git(&["rev-parse", "recovered"]), old);
}

/// Only the last hundred are kept, so useless ones would push out others.
#[tokio::test]
async fn nothing_is_saved_when_nothing_is_lost() {
    // What Git refuses is not saved again with every attempt.
    let repo = loose();
    let git = repo.engine();
    repo.write("loose.txt", "mine\n");
    for _ in 0..2 {
        assert!(git.switch("main", false).await.is_err());
    }
    assert_eq!(git.backups().await.unwrap().len(), 1);

    let repo = TestRepo::diverged();
    let git = repo.engine();
    git.switch("main", false).await.unwrap();
    repo.git(&["checkout", "-q", "--detach", "topic"]);
    git.create_branch("side", Some("main")).await.unwrap();
    assert!(!repo.try_git(&["merge", "topic"]).0);
    git.step_operation(OperationStep::Abort).await.unwrap();
    assert!(!repo.try_git(&["merge", "topic"]).0);
    repo.write("file.txt", "a\nBOTH\nc\n");
    repo.git(&["add", "file.txt"]);
    git.step_operation(OperationStep::Continue).await.unwrap();
    assert_eq!(git.backups().await.unwrap(), []);
}

/// Older versions left backups without a branch, and refused to restore them.
#[tokio::test]
async fn a_backup_without_a_branch_becomes_a_new_one() {
    let repo = loose();
    let old = repo.head();
    let git = repo.engine();
    let mode = owo_git_engine::git::ResetMode::Hard;
    git.reset("main", mode).await.unwrap();
    git.switch("main", false).await.unwrap();
    repo.git(&["branch", "recovered"]);
    let backup = git.backups().await.unwrap().remove(0);
    assert_eq!((backup.branch.as_str(), &backup.commit), ("", &old));
    git.restore_backup(&backup.id).await.unwrap();
    // The name was in use, and nothing else moves.
    assert_eq!(repo.git(&["rev-parse", "recovered-2"]), old);
    assert_eq!(repo.git(&["branch", "--show-current"]), "main");
}
