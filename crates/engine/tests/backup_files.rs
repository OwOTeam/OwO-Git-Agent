//! A preview describes exactly the selected snapshot, including untracked files.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;

#[tokio::test]
async fn distinguish_same_subject_and_branch_by_the_saved_paths() {
    let repo = TestRepo::new();
    let git = repo.engine();
    for path in ["one.txt", "two.txt"] {
        repo.write(path, "old\n");
    }
    repo.commit("two files");
    for path in ["one.txt", "two.txt"] {
        repo.write(path, "new\nmore\n");
        git.discard(&[path.into()], &[]).await.unwrap();
    }
    let backups = git.backup_list().await.unwrap();
    assert_eq!(backups.len(), 2);
    for (saved, name) in backups.iter().zip(["two.txt", "one.txt"]) {
        assert_eq!(saved.backup.branch, "main");
        assert!(saved.branch_exists);
        let files = saved.files.as_ref().unwrap();
        assert_eq!(files.len(), 1);
        let item = &files[0];
        assert_eq!(item.path, name);
        assert_eq!((item.added, item.removed), (Some(2), Some(1)));
        assert_eq!(item.commit, saved.backup.commit);
        let diff = git.commit_diff(&item.commit, name, None).await.unwrap();
        assert_eq!(diff.hunks.len(), 1);
    }
}

#[tokio::test]
async fn stashed_new_files_are_in_the_third_parent_and_binary_counts_are_unknown() {
    let repo = TestRepo::new();
    let git = repo.engine();
    repo.write("file.txt", "different\n");
    repo.write("new file.txt", "new\n");
    repo.write("image.bin", "a\0b");
    git.stash("save").await.unwrap();
    git.drop_stash(0).await.unwrap();
    let row = git.backup_list().await.unwrap().remove(0);
    let files = row.files.unwrap();
    assert_eq!(files.len(), 3);
    let bin = files.iter().find(|f| f.path == "image.bin").unwrap();
    assert_eq!((bin.added, bin.removed), (None, None));
    let new = files.iter().find(|f| f.path == "new file.txt").unwrap();
    assert_ne!(new.commit, row.backup.commit);
    assert_eq!(new.added, Some(1));
    let diff = git.commit_diff(&new.commit, &new.path, None).await.unwrap();
    assert_eq!(diff.hunks.len(), 1);
}

#[tokio::test]
async fn only_the_discarded_difference_is_saved_and_both_entries_guard_the_index() {
    let repo = TestRepo::new();
    let git = repo.engine();
    repo.write("other.txt", "old\n");
    repo.commit("other");
    repo.write("staged.txt", "staged elsewhere\n");
    repo.write("file.txt", "staged\n");
    repo.git(&["add", "--all"]);
    repo.write("file.txt", "staged\nworking\n");
    repo.write("other.txt", "unrelated\n");
    git.discard(&["file.txt".into()], &[]).await.unwrap();
    let row = git.backup_list().await.unwrap().remove(0);
    let files = row.files.unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].path, "file.txt");
    assert_eq!((files[0].added, files[0].removed), (Some(1), Some(0)));
    let id = row.backup.id;
    git.unstage(&["file.txt".into()]).await.unwrap();
    let before = repo.git(&["status", "--porcelain"]);
    let error = git.restore_backup(&id).await.unwrap_err();
    assert_eq!(
        (error.code, error.detail.as_str()),
        ("git_would_overwrite", "file.txt")
    );
    assert_eq!(repo.git(&["status", "--porcelain"]), before);
    git.stage(&["file.txt".into()]).await.unwrap();
    git.restore_backup(&id).await.unwrap();
    assert_eq!(repo.read("file.txt"), "staged\nworking\n");
    assert_eq!(repo.git(&["show", ":file.txt"]), "staged");
    assert_eq!(repo.read("other.txt"), "unrelated\n");
    assert_eq!(repo.git(&["show", ":staged.txt"]), "staged elsewhere");
}

#[tokio::test]
async fn restoring_previews_the_move_and_checks_other_branches_before_writing() {
    use owo_git_engine::store::Home;
    use owo_git_engine::workspace::{Plan, Workspace};

    let repo = TestRepo::new();
    let git = repo.engine();
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    let base = repo.head();
    repo.write("file.txt", "newer\n");
    repo.write("gone.txt", "other\n");
    repo.commit("forward");
    repo.git(&[
        "update-ref",
        "refs/owo-backup/1798000000000/merge/main",
        &base,
    ]);
    let restore = Plan::Restore {
        backup: "1798000000000".into(),
    };
    let preview = workspace
        .forecast(&id, &restore)
        .await
        .unwrap()
        .rehearsal
        .unwrap();
    assert_eq!(preview.files.len(), 2);
    assert!(
        preview
            .files
            .iter()
            .any(|f| f.kind == 'D' && f.path == "gone.txt")
    );
    assert_eq!(repo.read("gone.txt"), "other\n");

    repo.write("file.txt", "lost\n");
    repo.write("gone.txt", "also lost\n");
    git.discard(&["file.txt".into(), "gone.txt".into()], &[])
        .await
        .unwrap();
    let saved = git
        .backups()
        .await
        .unwrap()
        .into_iter()
        .find(|b| b.action == "discard")
        .unwrap();
    repo.git(&["switch", "-q", "-c", "older", &base]);
    let restore = Plan::Restore {
        backup: saved.id.clone(),
    };
    let error = workspace.forecast(&id, &restore).await.unwrap_err();
    assert_eq!(error.code, "git_would_overwrite");
    assert_eq!(error.detail, "file.txt\ngone.txt");
    let mut settings = workspace.settings();
    settings.rehearse.on = false;
    workspace.save_settings(settings).unwrap();
    let hidden = workspace.forecast(&id, &restore).await.unwrap_err();
    assert_eq!(hidden.detail, error.detail);
    assert_eq!(
        git.restore_backup(&saved.id).await.unwrap_err().detail,
        error.detail
    );
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
    assert_eq!(repo.read("file.txt"), "a\nb\nc\n");
}

#[tokio::test]
async fn legacy_discard_does_not_apply_part_of_a_conflicting_stash() {
    let repo = TestRepo::diverged();
    let git = repo.engine();
    repo.write("file.txt", "from stash\n");
    repo.write("other.txt", "also stashed\n");
    repo.git(&["stash", "push", "-q"]);
    repo.git(&[
        "update-ref",
        "refs/owo-backup/1798000000000/discard/topic",
        "refs/stash",
    ]);
    repo.git(&["switch", "-q", "main"]);
    let error = git.restore_backup("1798000000000").await.unwrap_err();
    assert_eq!(error.code, "git_would_overwrite");
    assert!(error.detail.contains("file.txt"));
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
    repo.git(&["switch", "-q", "topic"]);
    git.restore_backup("1798000000000").await.unwrap();
    assert_eq!(repo.read("file.txt"), "from stash\n");
    assert_eq!(repo.read("other.txt"), "also stashed\n");
}

#[tokio::test]
async fn abort_preview_names_the_unstaged_resolution_that_git_keeps() {
    use owo_git_engine::git::OperationStep;
    use owo_git_engine::store::Home;
    use owo_git_engine::workspace::{Plan, Workspace};

    let repo = TestRepo::diverged();
    let git = repo.engine();
    assert!(!repo.try_git(&["cherry-pick", "main"]).0);
    repo.write("file.txt", "resolution\n");
    git.stage(&["file.txt".into()]).await.unwrap();
    git.unstage(&["file.txt".into()]).await.unwrap();
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    let abort = Plan::Step {
        step: OperationStep::Abort,
        decision: None,
        message: None,
    };
    let preview = workspace
        .forecast(&id, &abort)
        .await
        .unwrap()
        .rehearsal
        .unwrap();
    assert_eq!(preview.after.unstaged[0].path, "file.txt");
    assert!(git.operation().await.unwrap().is_some());
    git.step_operation(OperationStep::Abort).await.unwrap();
    assert_eq!(repo.read("file.txt"), "resolution\n");
    assert!(git.operation().await.unwrap().is_none());
}
