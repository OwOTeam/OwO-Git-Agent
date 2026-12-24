//! Logos of real folders.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::model::LogoChoice;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;

#[tokio::test]
async fn asks_only_when_there_are_several_designs() {
    let repo = TestRepo::new();
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    let id = entry.id.clone();
    repo.write("src/main.rs", "");
    repo.commit("code");
    let logo = workspace.logo(&id).await.unwrap();
    assert_eq!((logo.path, logo.undecided), (None, false));
    assert_eq!(logo.language.as_deref(), Some("rs"));

    repo.write("web/logo.svg", "<svg/>");
    repo.commit("one design");
    let logo = workspace.logo(&id).await.unwrap();
    assert_eq!(logo.path.as_deref(), Some("web/logo.svg"));
    assert!(!logo.undecided);

    repo.write("web/favicon.svg", "<svg/>");
    repo.commit("another design");
    assert!(workspace.logo(&id).await.unwrap().undecided);

    entry.logo = LogoChoice::File {
        path: "web/favicon.svg".to_owned(),
    };
    entry = workspace.update(entry).unwrap();
    let logo = workspace.logo(&id).await.unwrap();
    assert_eq!(logo.path.as_deref(), Some("web/favicon.svg"));
    assert!(!logo.undecided);
    entry.logo = LogoChoice::Language;
    workspace.update(entry).unwrap();
    assert_eq!(workspace.logo(&id).await.unwrap().path, None);
}

#[tokio::test]
async fn reads_pictures_only_inside_the_project() {
    let repo = TestRepo::new();
    let folder = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    repo.write("logo.svg", "<svg/>");
    std::fs::write(repo.path.with_file_name("secret.png"), "x").unwrap();
    let picture = workspace.logo_picture(&id, "logo.svg").await.unwrap();
    assert_eq!(picture.media_type, "image/svg+xml");
    assert_eq!(picture.bytes, b"<svg/>");
    #[cfg(unix)]
    std::os::unix::fs::symlink("../secret.png", repo.path.join("link.png")).unwrap();
    for path in ["../secret.png", "link.png", "file.txt", "none.png", ""] {
        let error = workspace.logo_picture(&id, path).await.err().unwrap();
        assert_eq!(error.code, "unknown_logo", "{path}");
    }
}
