//! Previews, merges, rebases and conflicts on real repositories.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;

use common::TestRepo;
use owo_git_domain::advice::{Reason, Strategy};
use owo_git_domain::conflict::blocks;
use owo_git_domain::status::ConflictKind;
use owo_git_engine::git::{
    Integration, OperationKind, OperationStep, Resolution, SideRole, WholeFile,
};

fn object_count(repo: &TestRepo) -> String {
    repo.git(&["count-objects"])
}

#[tokio::test]
async fn preview_predicts_both_ways_and_leaves_no_trace() {
    let repo = TestRepo::diverged();
    let (head, objects) = (repo.head(), object_count(&repo));
    let preview = repo.engine().preview("main").await.unwrap();

    assert_eq!(
        (preview.ahead, preview.behind, preview.published),
        (2, 1, 0)
    );
    assert_eq!(preview.merge_conflicts, ["file.txt"]);
    let stop = preview.rebase_stop.unwrap();
    assert_eq!(
        (stop.step, stop.files.as_slice()),
        (2, ["file.txt".to_owned()].as_slice())
    );
    assert_eq!(stop.commit.subject, "topic: change b");
    assert_eq!(preview.changed_on_both, ["file.txt"]);
    assert_eq!(preview.advice.reason, Reason::ResolveOnce);

    assert_eq!(repo.head(), head);
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
    assert_eq!(object_count(&repo), objects);

    // The real commands agree with the rehearsal.
    assert!(!repo.try_git(&["merge", "main"]).0);
    repo.git(&["merge", "--abort"]);
    assert!(!repo.try_git(&["rebase", "main"]).0);
    assert_eq!(repo.read(".git/rebase-merge/msgnum").trim(), "2");
}

#[tokio::test]
async fn preview_recommends_by_situation() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let advice = |source: &'static str| {
        let git = repo.engine();
        async move { git.preview(source).await.unwrap().advice }
    };
    assert_eq!(advice("origin/main").await.strategy, Strategy::Nothing);

    repo.colleague_pushes(&remote, "new.txt", "1\n", "colleague");
    repo.git(&["fetch", "-q"]);
    assert_eq!(advice("origin/main").await.strategy, Strategy::FastForward);

    // Private commit, no conflict, own upstream: keep the history straight.
    repo.write("mine.txt", "1\n");
    repo.commit("mine");
    assert_eq!(
        advice("origin/main").await.reason,
        Reason::KeepsHistoryLinear
    );

    // The same commit on another remote branch must not be rewritten.
    repo.git(&["push", "-q", "origin", "HEAD:refs/heads/shared"]);
    repo.git(&["fetch", "-q"]);
    assert_eq!(advice("origin/main").await.reason, Reason::AlreadyPublished);
}

#[tokio::test]
async fn a_conflict_with_the_remote_names_its_branch() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    // A clone has this one. It stands for the main branch, and is not a branch.
    repo.git(&["remote", "set-head", "origin", "main"]);
    repo.colleague_pushes(&remote, "file.txt", "a\nTHEIRS\nc\n", "theirs");
    repo.write("file.txt", "a\nMINE\nc\n");
    repo.commit("mine");
    repo.git(&["fetch", "-q"]);
    let git = repo.engine();
    let merged = git.integrate("origin/main", Strategy::Merge, false).await;
    assert_eq!(merged.unwrap(), Integration::Conflicts);
    let theirs = git.conflicts().await.unwrap().theirs;
    assert_eq!(theirs.name.as_deref(), Some("origin/main"));
}

#[tokio::test]
async fn merge_conflict_can_be_resolved_and_undone() {
    let repo = TestRepo::diverged();
    let git = repo.engine();
    let before = repo.head();
    let result = git.integrate("main", Strategy::Merge, false).await.unwrap();
    assert_eq!(result, Integration::Conflicts);

    let overview = git.conflicts().await.unwrap();
    assert_eq!(overview.operation.unwrap().kind, OperationKind::Merge);
    assert_eq!(overview.ours.name.as_deref(), Some("topic"));
    assert_eq!(overview.theirs.role, SideRole::IncomingBranch);
    assert_eq!(overview.theirs.name.as_deref(), Some("main"));

    let file = git.conflict_file("file.txt").await.unwrap();
    let block = blocks(&file.segments).next().unwrap().clone();
    assert_eq!(
        (block.ours.as_str(), block.theirs.as_str()),
        ("TOPIC\n", "MAIN\n")
    );
    assert_eq!(block.base.as_deref(), Some("b\n"));

    // Not finished yet, and an outdated view must not overwrite the file.
    let error = git
        .step_operation(OperationStep::Continue)
        .await
        .unwrap_err();
    assert_eq!(error.code, "conflicts_left");
    let stale = Resolution {
        texts: BTreeMap::new(),
        version: "old".to_owned(),
    };
    assert_eq!(
        git.resolve_file("file.txt", &stale).await.unwrap_err().code,
        "file_changed"
    );
    let empty = Resolution {
        texts: BTreeMap::new(),
        version: file.version.clone(),
    };
    assert_eq!(
        git.resolve_file("file.txt", &empty).await.unwrap_err().code,
        "conflicts_left"
    );

    let texts = BTreeMap::from([(0, "BOTH\n".to_owned())]);
    let resolution = Resolution {
        texts,
        version: file.version,
    };
    #[cfg(unix)]
    {
        // A link in its place would lead the text out of the project.
        let (place, outside) = (repo.path.join("file.txt"), repo.path.with_extension("away"));
        std::fs::rename(&place, &outside).unwrap();
        std::os::unix::fs::symlink(&outside, &place).unwrap();
        let error = git.resolve_file("file.txt", &resolution).await;
        assert_eq!(error.unwrap_err().code, "bad_path");
        std::fs::rename(&outside, &place).unwrap();
    }
    git.resolve_file("file.txt", &resolution).await.unwrap();
    assert_eq!(repo.read("file.txt"), "a\nBOTH\nc\n");

    // A second try is possible until the merge is finished.
    git.reopen_conflict("file.txt").await.unwrap();
    assert_eq!(git.conflicts().await.unwrap().files.len(), 1);
    let version = git.conflict_file("file.txt").await.unwrap().version;
    git.resolve_file(
        "file.txt",
        &Resolution {
            version,
            ..resolution
        },
    )
    .await
    .unwrap();

    let result = git.step_operation(OperationStep::Continue).await.unwrap();
    assert_eq!(result, Integration::Done);
    assert_eq!(repo.git(&["rev-list", "--count", "--merges", "HEAD"]), "1");

    // And the finished merge can be taken back.
    let backup = git.backups().await.unwrap().remove(0);
    assert_eq!(
        (backup.action.as_str(), backup.branch.as_str()),
        ("merge", "topic")
    );
    git.restore_backup(&backup.id).await.unwrap();
    assert_eq!(repo.head(), before);
    assert_eq!(git.backups().await.unwrap()[0].action, "restore");
}

#[tokio::test]
async fn rebase_names_the_sides_correctly() {
    let repo = TestRepo::diverged();
    let git = repo.engine();
    let before = repo.head();
    let result = git
        .integrate("main", Strategy::Rebase, false)
        .await
        .unwrap();
    assert_eq!(result, Integration::Conflicts);

    let overview = git.conflicts().await.unwrap();
    let operation = overview.operation.unwrap();
    assert_eq!((operation.step, operation.total), (Some(2), Some(2)));
    assert_eq!(operation.branch.as_deref(), Some("topic"));
    // Git calls `main` "ours" here. The roles keep that from being confusing.
    assert_eq!(overview.ours.role, SideRole::RebaseTarget);
    assert_eq!(overview.ours.name.as_deref(), Some("main"));
    assert_eq!(overview.theirs.role, SideRole::MovedCommit);
    assert_eq!(overview.theirs.commit.unwrap().subject, "topic: change b");

    let (ours, theirs) = git.conflict_commits("file.txt").await.unwrap();
    assert_eq!(ours[0].subject, "main: change b");
    assert_eq!(
        (theirs.len(), theirs[0].subject.as_str()),
        (1, "topic: change b")
    );

    git.step_operation(OperationStep::Abort).await.unwrap();
    assert_eq!(repo.head(), before);
    assert_eq!(git.operation().await.unwrap(), None);

    // Skipping the commit finishes the rebase without it.
    git.integrate("main", Strategy::Rebase, false)
        .await
        .unwrap();
    let result = git.step_operation(OperationStep::Skip).await.unwrap();
    assert_eq!(result, Integration::Done);
    assert_eq!(repo.read("file.txt"), "a\nMAIN\nc\n");
}

#[tokio::test]
async fn a_commit_that_became_empty_is_explained() {
    let repo = TestRepo::diverged();
    let git = repo.engine();
    git.integrate("main", Strategy::Rebase, false)
        .await
        .unwrap();
    git.resolve_whole("file.txt", WholeFile::Ours, None)
        .await
        .unwrap();
    // Depending on its version Git drops the commit by itself or stops.
    match git.step_operation(OperationStep::Continue).await {
        Ok(result) => assert_eq!(result, Integration::Done),
        Err(error) => {
            assert_eq!(error.code, "empty_commit");
            git.step_operation(OperationStep::Skip).await.unwrap();
        }
    }
    assert_eq!(repo.read("file.txt"), "a\nMAIN\nc\n");
}

#[tokio::test]
async fn uncommitted_changes_stop_a_merge_unless_put_aside() {
    let repo = TestRepo::new();
    repo.git(&["switch", "-q", "-c", "topic"]);
    repo.write("new.txt", "1\n");
    repo.commit("new");
    repo.git(&["switch", "-q", "main"]);
    repo.write("file.txt", "a\nb\nc\nwork\n");
    let git = repo.engine();
    let error = git
        .integrate("topic", Strategy::FastForward, false)
        .await
        .unwrap_err();
    assert_eq!(error.code, "git_dirty");
    git.integrate("topic", Strategy::FastForward, true)
        .await
        .unwrap();
    assert_eq!(repo.read("file.txt"), "a\nb\nc\nwork\n");
    assert_eq!(repo.read("new.txt"), "1\n");
}

#[tokio::test]
async fn a_file_deleted_on_one_side_offers_whole_choices() {
    for (choice, exists) in [(WholeFile::Ours, true), (WholeFile::Theirs, false)] {
        let repo = TestRepo::new();
        repo.git(&["switch", "-q", "-c", "remove"]);
        repo.git(&["rm", "-q", "file.txt"]);
        repo.git(&["commit", "-q", "-m", "remove"]);
        repo.git(&["switch", "-q", "main"]);
        repo.write("file.txt", "a\nchanged\nc\n");
        repo.commit("change");
        let git = repo.engine();
        git.integrate("remove", Strategy::Merge, false)
            .await
            .unwrap();
        let file = git.conflict_file("file.txt").await.unwrap();
        assert_eq!(
            (file.kind, file.opaque),
            (ConflictKind::DeletedByThem, true)
        );
        git.resolve_whole("file.txt", choice, None).await.unwrap();
        git.step_operation(OperationStep::Continue).await.unwrap();
        assert_eq!(repo.path.join("file.txt").exists(), exists);
    }
}

#[tokio::test]
async fn a_long_history_and_unrelated_branches_do_not_break_the_preview() {
    let repo = TestRepo::new();
    repo.git(&["switch", "-q", "--orphan", "island"]);
    repo.write("island.txt", "1\n");
    repo.commit("island");
    let preview = repo.engine().preview("main").await.unwrap();
    assert_eq!(preview.advice.reason, Reason::UnrelatedHistory);
    assert_eq!(
        repo.engine().preview("missing").await.unwrap_err().code,
        "git_unknown_revision"
    );
    assert_eq!(
        repo.engine().preview("--all").await.unwrap_err().code,
        "git_unknown_revision"
    );
}

#[tokio::test]
async fn preview_only_lists_what_will_change_in_this_folder() {
    let repo = TestRepo::new();
    let git = repo.engine();
    repo.git(&["branch", "topic"]);
    repo.write("from-main.txt", "incoming\n");
    repo.commit("incoming");
    repo.git(&["switch", "topic"]);
    for diverged in [false, true] {
        if diverged {
            repo.write("local.txt", "mine\n");
            repo.commit("local");
        }
        let objects = object_count(&repo);
        let plan = git.preview("main").await.unwrap();
        assert_eq!(plan.merge_files.len(), 1);
        assert_eq!(plan.merge_files[0].path, "from-main.txt");
        let diff = git.merge_diff("main", "from-main.txt", None).await.unwrap();
        assert_eq!(diff.hunks[0].lines[0].text, "incoming");
        assert_eq!(object_count(&repo), objects);
    }
}
