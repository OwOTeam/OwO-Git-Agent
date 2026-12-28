//! A comparison from the history can also point backwards.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::diff::LineKind;
use owo_git_domain::status::ChangeKind;

#[tokio::test]
async fn swapping_commits_reverses_the_list_and_the_patch() {
    let repo = TestRepo::new();
    let first = repo.head();
    repo.write("added.txt", "a line\n");
    repo.commit("add");
    let second = repo.head();
    repo.write("later.txt", "another line\n");
    repo.commit("later");
    let git = repo.engine();
    for (from, to, kind, line) in [
        (&first, &second, ChangeKind::Added, LineKind::Added),
        (&second, &first, ChangeKind::Deleted, LineKind::Removed),
    ] {
        let comparison = git.compare(from, to, true).await.unwrap();
        assert_eq!(comparison.files.len(), 1);
        assert_eq!(comparison.files[0].path, "added.txt");
        assert_eq!(comparison.files[0].kind, kind);
        let diff = git
            .compare_file(from, to, "added.txt", None, true)
            .await
            .unwrap();
        assert_eq!(diff.hunks[0].lines[0].kind, line);
    }

    repo.git(&["switch", "-qc", "topic", &first]);
    repo.write("side.txt", "topic\n");
    repo.commit("topic");
    let other = repo.head();
    // Branch comparisons still show just the changes on the second branch.
    let branch = git.compare(&second, &other, false).await.unwrap();
    assert_eq!(branch.files.len(), 1);
    assert_eq!(branch.files[0].path, "side.txt");
    let direct = git.compare(&second, &other, true).await.unwrap();
    assert_eq!(direct.files.len(), 2);
    assert_eq!((direct.ahead, direct.behind), (1, 1));
}
