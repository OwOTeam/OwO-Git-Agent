//! Undo only this discard, even with partial staging.
#![allow(clippy::unwrap_used)]
mod common;

use common::TestRepo;

#[tokio::test]
async fn undo_only_restores_the_selected_files_and_never_replaces_new_edits() {
    let repo = TestRepo::new();
    let git = repo.engine();
    let tracked = vec!["file.txt".to_owned()];
    let new = vec!["draft.txt".to_owned()];
    repo.write("file.txt", "staged\n");
    git.stage(&tracked).await.unwrap();
    repo.write("file.txt", "working\n");
    repo.write("draft.txt", "idea\n");
    let (trash, backup) = git.discard_with_backup(&tracked, &new).await.unwrap();
    let trash: u64 = trash
        .unwrap()
        .file_name()
        .unwrap()
        .to_str()
        .unwrap()
        .parse()
        .unwrap();
    let request = |apply| {
        serde_json::from_value(serde_json::json!({
            "backup": backup, "trash": trash, "apply": apply,
        }))
        .unwrap()
    };
    assert!(
        git.undo_discard(&tracked, &new, &request(false))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(repo.read("file.txt"), "staged\n");
    repo.write("file.txt", "changed again\n");
    repo.write("draft.txt", "different\n");
    let blocked = git
        .undo_discard(&tracked, &new, &request(true))
        .await
        .unwrap();
    assert_eq!(blocked, ["file.txt", "draft.txt"]);
    assert_eq!(repo.read("draft.txt"), "different\n");
    git.stage(&tracked).await.unwrap();
    assert_eq!(
        git.undo_discard(&tracked, &[], &request(false))
            .await
            .unwrap(),
        tracked
    );
    repo.write("file.txt", "staged\n");
    git.stage(&tracked).await.unwrap();
    std::fs::remove_file(repo.path.join("draft.txt")).unwrap();
    repo.write("unrelated.txt", "new\n");
    assert!(
        git.undo_discard(&tracked, &new, &request(true))
            .await
            .unwrap()
            .is_empty()
    );
    assert_eq!(repo.read("file.txt"), "working\n");
    assert_eq!(repo.git(&["show", ":file.txt"]), "staged");
    assert_eq!(repo.read("draft.txt"), "idea\n");
    assert_eq!(repo.read("unrelated.txt"), "new\n");
}
