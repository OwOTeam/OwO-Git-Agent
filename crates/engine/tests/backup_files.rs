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
