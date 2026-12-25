//! Programs that Git knows of. On Windows, GnuPG comes with Git and is in no
//! folder that other programs look into.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_engine::gpg::Gpg;

#[tokio::test]
async fn finds_the_program_that_git_would_use() {
    let repo = TestRepo::new();
    let git = repo.engine();
    assert!(git.finds_program("git").await.is_some());
    assert_eq!(git.finds_program("owo-does-not-exist").await, None);
    // The name is a name, whatever is in it.
    let made = git.path().join("made");
    let name = format!("git; echo > '{}'", made.display());
    assert_eq!(git.finds_program(&name).await, None);
    assert!(!made.exists());
}

#[tokio::test]
async fn finds_gnupg_without_any_settings() {
    let repo = TestRepo::new();
    let git = repo.engine();
    let version = Gpg::of(&git).await.unwrap().version().await.unwrap();
    assert!(version.starts_with("2."), "{version}");
}
