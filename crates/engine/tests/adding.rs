//! Adding what is on the list already, under every name the folder has.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::TestRepo;
use owo_git_domain::model::AiPolicy;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Candidate, Workspace};

fn workspace(home: &Path) -> Workspace {
    Workspace::open(Home::isolated_in(home)).unwrap()
}

fn text(path: &Path) -> String {
    path.display().to_string()
}

#[tokio::test]
async fn a_known_project_is_recognised_and_stays_as_it_is() {
    let (repo, other) = (TestRepo::new(), TestRepo::new());
    repo.write("src/deep/x", "1\n");
    let home = tempfile::tempdir().unwrap();
    let workspace = workspace(home.path());
    let first = workspace.add_many(&[text(&repo.path)]).await.remove(0);
    assert!(!first.known);
    let mut entry = first.repo.unwrap();
    entry.name = "Shop".to_owned();
    entry.group = "Arbeit".to_owned();
    entry.pinned = true;
    entry.ai_policy = AiPolicy::Allow;
    workspace.update(entry.clone()).unwrap();

    let slash = format!("{}{}", text(&repo.path), std::path::MAIN_SEPARATOR);
    #[allow(unused_mut)]
    let mut names = vec![text(&repo.path), slash, text(&repo.path.join("src/deep"))];
    #[cfg(unix)]
    {
        let link = home.path().join("link");
        std::os::unix::fs::symlink(&repo.path, &link).unwrap();
        names.push(text(&link));
    }
    for name in &names {
        let again = workspace.add_many(std::slice::from_ref(name)).await;
        assert!(again[0].known, "{name}");
        assert_eq!(again[0].repo.as_ref(), Some(&entry), "{name}");
    }
    assert_eq!(workspace.repos(), std::slice::from_ref(&entry));

    // Each folder has its own answer.
    let missing = text(&home.path().join("missing"));
    let several = [text(&other.path), text(&repo.path), missing];
    let results = workspace.add_many(&several).await;
    let known: Vec<bool> = results.iter().map(|result| result.known).collect();
    assert_eq!(known, [false, true, false]);
    assert_eq!(results[2].error, Some("folder_missing"));
    assert_eq!(workspace.repos().len(), 2);
}

#[tokio::test]
async fn a_search_marks_what_is_known_under_any_name() {
    let (repo, other) = (TestRepo::new(), TestRepo::new());
    repo.write("src/deep/x", "1\n");
    repo.write(".gitignore", "left-out/\n");
    repo.write("left-out/x", "1\n");
    let home = tempfile::tempdir().unwrap();
    let workspace = workspace(home.path());
    workspace.add(&repo.path).await.unwrap();
    let find = |folder: PathBuf| workspace.find_in_folder(folder);
    let candidate = |path: String, added| Candidate { path, added };

    // A folder inside stands for the repository, as it does when it is dropped.
    let inside = find(repo.path.join("src/deep")).await.unwrap();
    let root = workspace.repos().remove(0).path;
    assert_eq!(inside, [candidate(root, true)]);
    assert_eq!(find(repo.path.join("left-out")).await.unwrap(), []);
    assert_eq!(find(home.path().to_owned()).await.unwrap(), []);

    let slash = PathBuf::from(format!("{}/", text(&repo.path)));
    let marked = workspace.candidates(vec![repo.path.clone(), slash, other.path.clone()]);
    let expected = [
        candidate(text(&repo.path), true),
        candidate(text(&other.path), false),
    ];
    assert_eq!(marked, expected);
}

#[tokio::test]
async fn what_a_project_brings_along_is_as_new_as_itself() {
    let repo = TestRepo::new();
    repo.write("x", "1\n");
    repo.git(&["add", "-A"]);
    repo.git(&["commit", "-qm", "init"]);
    let home = tempfile::tempdir().unwrap();
    let further = home.path().join("fix");
    repo.git(&["worktree", "add", "-q", "-b", "fix", &text(&further)]);
    let workspace = workspace(home.path());
    let both = [text(&repo.path), text(&further)];
    let before = workspace.candidates(both.iter().map(PathBuf::from).collect());
    assert!(before.iter().all(|one| !one.added));

    let results = workspace.add_many(&both).await;
    assert!(results.iter().all(|one| !one.known && one.repo.is_some()));
    // It belongs to the project and is none of its own.
    assert_eq!(workspace.repos().len(), 1);
    let again = workspace.add_many(&both).await;
    assert!(again.iter().all(|one| one.known));
}

#[cfg(unix)]
#[tokio::test]
async fn a_project_that_moved_is_known_through_the_link_it_left() {
    let repo = TestRepo::new();
    let home = tempfile::tempdir().unwrap();
    let old = home.path().join("code");
    let new = home.path().join("archive");
    std::fs::create_dir(&old).unwrap();
    std::fs::rename(repo.path.join(".git"), old.join(".git")).unwrap();
    let workspace = workspace(home.path());
    let entry = workspace.add(&old).await.unwrap();
    std::fs::rename(&old, &new).unwrap();
    std::os::unix::fs::symlink(&new, &old).unwrap();

    let names = [text(&old), text(&new)];
    let found = workspace.candidates(names.iter().map(PathBuf::from).collect());
    let path = names[0].clone();
    assert_eq!(found, [Candidate { path, added: true }]);
    for one in workspace.add_many(&names).await {
        assert!(one.known, "{}", one.path);
        assert_eq!(one.repo.as_ref(), Some(&entry));
    }
    // Its path stays as it was written down.
    assert_eq!(workspace.repos(), [entry]);
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_to_a_known_project_is_not_new() {
    let repo = TestRepo::new();
    let home = tempfile::tempdir().unwrap();
    let workspace = workspace(home.path());
    workspace.add(&repo.path).await.unwrap();
    let link = home.path().join("link");
    std::os::unix::fs::symlink(&repo.path, &link).unwrap();
    let found = workspace.find_in_folder(link.clone()).await.unwrap();
    let path = text(&link);
    assert_eq!(found, [Candidate { path, added: true }]);
}
