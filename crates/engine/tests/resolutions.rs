//! A resolved file is no longer in the unmerged index, even after unstaging.
#![allow(clippy::unwrap_used)]
mod common;

use common::TestRepo;
use owo_git_domain::advice::Strategy;
use owo_git_engine::git::{Integration, OperationStep};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Plan, Workspace};
use serde_json::json;

#[tokio::test]
async fn finishing_uses_the_reviewed_resolution_and_merge_message() {
    for stage in [false, true] {
        let home = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let repo = TestRepo::diverged();
        let id = workspace.add(&repo.path).await.unwrap().id;
        let git = repo.engine();
        git.integrate("main", Strategy::Merge, false).await.unwrap();
        assert!(
            git.merge_title()
                .await
                .unwrap()
                .unwrap()
                .starts_with("Merge ")
        );
        let paths = vec!["file.txt".to_owned()];
        repo.write("file.txt", "a\nBOTH\nc\n");
        git.stage(&paths).await.unwrap();
        git.unstage(&paths).await.unwrap();
        repo.write("other.txt", "unrelated\n");

        let plan = |decision| -> Plan {
            serde_json::from_value(json!({
                "does": "step", "step": "continue", "decision": decision,
                "message": "merge: combined\n\nBody"
            }))
            .unwrap()
        };
        let request = plan(json!(null));
        let forecast = workspace.forecast(&id, &request).await.unwrap();
        let pending = forecast.pending.unwrap();
        assert_eq!(pending.paths, paths);
        assert!(forecast.rehearsal.is_none());
        assert!(workspace.step(&id, &request, None, &[]).await.is_err());
        assert!(workspace.commit(&id, "oops", false, &[]).await.is_err());

        let chosen = plan(json!({ "pending": pending, "stage": stage }));
        let mut blank = chosen.clone();
        if let Plan::Step { message, .. } = &mut blank {
            *message = Some(" ".into());
        }
        assert_eq!(
            workspace
                .step(&id, &blank, None, &[])
                .await
                .unwrap_err()
                .code,
            "empty_message"
        );
        assert!(git.status().await.unwrap().staged.is_empty());
        let shown = workspace.forecast(&id, &chosen).await.unwrap();
        let after = shown.rehearsal.unwrap().after;
        assert_eq!(after.dots[0].subject, "merge: combined");
        assert!(git.status().await.unwrap().staged.is_empty());
        repo.write("file.txt", "a\nNEW!\nc\n");
        let err = workspace
            .step(&id, &chosen, Some(&shown.seen), &[])
            .await
            .unwrap_err();
        assert_eq!(err.code, "git_state_changed");
        repo.write("file.txt", "a\nBOTH\nc\n");
        workspace
            .step(&id, &chosen, Some(&shown.seen), &[])
            .await
            .unwrap();
        assert_eq!(
            repo.git(&["log", "-1", "--format=%B"]),
            "merge: combined\n\nBody"
        );
        let expected = if stage { "BOTH" } else { "TOPIC" };
        assert_eq!(
            repo.git(&["show", "HEAD:file.txt"]),
            format!("a\n{expected}\nc")
        );
        assert_eq!(repo.git(&["show", "HEAD:other.txt"]), "x");
        assert!(repo.git(&["diff"]).contains("unrelated"));
    }
}

#[tokio::test]
async fn later_pick_cannot_replace_the_unstaged_result() {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let repo = TestRepo::diverged();
    repo.write("file.txt", "a\nLATER\nc\n");
    repo.commit("another change to the same file");
    let id = workspace.add(&repo.path).await.unwrap().id;
    let git = repo.engine();
    git.integrate("main", Strategy::Rebase, false)
        .await
        .unwrap();
    repo.write("file.txt", "first\n");
    git.stage(&["file.txt".to_owned()]).await.unwrap();
    repo.write("file.txt", "edited\n");
    let pending = git.pending_resolutions().await.unwrap().unwrap();
    let plan: Plan = serde_json::from_value(json!({
        "does": "step", "step": "continue", "decision": {"pending": pending, "stage": false},
    }))
    .unwrap();
    assert_eq!(
        workspace.forecast(&id, &plan).await.unwrap_err().code,
        "git_dirty"
    );
    assert_eq!(
        workspace
            .step(&id, &plan, None, &[])
            .await
            .unwrap_err()
            .code,
        "git_dirty"
    );
    assert_eq!(repo.git(&["show", ":file.txt"]), "first");
    assert_eq!(repo.read("file.txt"), "edited\n");
}

#[tokio::test]
async fn the_same_guard_applies_to_rebase_and_pick_after_editing() {
    for (pick, stage) in [(true, true), (false, true), (true, false), (false, false)] {
        let home = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let repo = TestRepo::diverged();
        let id = workspace.add(&repo.path).await.unwrap().id;
        let git = repo.engine();
        let result = if pick {
            git.pick("main").await.unwrap()
        } else {
            git.integrate("main", Strategy::Rebase, false)
                .await
                .unwrap()
        };
        assert_eq!(result, Integration::Conflicts);
        repo.write("file.txt", "first\n");
        git.stage(&["file.txt".to_owned()]).await.unwrap();
        repo.write("file.txt", "edited\n");
        assert_eq!(
            git.pending_resolutions().await.unwrap().unwrap().paths,
            ["file.txt"]
        );
        assert!(git.step_operation(OperationStep::Continue).await.is_err());
        assert!(git.operation().await.unwrap().is_some());
        assert_eq!(repo.git(&["show", ":file.txt"]), "first");
        let pending = git.pending_resolutions().await.unwrap().unwrap();
        let plan: Plan = serde_json::from_value(json!({
            "does": "step", "step": "continue", "decision": {"pending": pending, "stage": stage},
        }))
        .unwrap();
        let shown = workspace.forecast(&id, &plan).await.unwrap();
        workspace
            .step(&id, &plan, Some(&shown.seen), &[])
            .await
            .unwrap();
        assert_eq!(
            repo.git(&["show", "HEAD:file.txt"]),
            if stage { "edited" } else { "first" }
        );
        assert_eq!(repo.read("file.txt"), "edited\n");
    }
}

/// What aborting loses is only said if there is something to lose.
#[tokio::test]
async fn a_running_operation_knows_whether_conflicts_were_solved() {
    let repo = TestRepo::diverged();
    let resolved = async || repo.engine().operation().await.unwrap().unwrap().resolved;
    // Git puts what it merges itself into the index, which is no solution of anybody.
    repo.git(&["switch", "-q", "main"]);
    repo.write("alone.txt", "1\n");
    repo.commit("alone");
    repo.git(&["switch", "-q", "-"]);
    assert!(!repo.try_git(&["merge", "main"]).0);
    assert!(
        repo.git(&["diff", "--cached", "--name-only"])
            .contains("alone.txt")
    );
    assert!(!resolved().await);

    repo.write("file.txt", "both\n");
    assert!(!resolved().await);
    repo.git(&["add", "file.txt"]);
    assert!(resolved().await);
    repo.git(&["restore", "--staged", "file.txt"]);
    assert!(resolved().await);
    repo.git(&["merge", "--abort"]);
    // What is not staged survives that, and no rebase would begin.
    repo.git(&["restore", "file.txt"]);

    // The second step of a rebase: what was solved in the first is not known any more.
    assert!(!repo.try_git(&["rebase", "main"]).0);
    assert!(resolved().await);
}
