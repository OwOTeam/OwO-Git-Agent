//! An agent that may not push cannot, however it calls Git.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::TestRepo;
use owo_git_engine::agents::{Pushing, command};

/// A remote next to the repository, written as `address`.
fn with_remote(address: &str) -> TestRepo {
    let repo = TestRepo::new();
    let remote = repo.path.with_file_name("remote.git");
    repo.git(&["init", "-q", "--bare", remote.to_str().unwrap()]);
    let address = address.replace("REMOTE", remote.to_str().unwrap());
    repo.git(&["remote", "add", "origin", &address]);
    repo
}

async fn works(repo: &TestRepo, pushing: &Pushing, args: &[&str]) -> bool {
    let mut command = command(Path::new("git"), &repo.path, pushing);
    command.args(args).output().await.unwrap().status.success()
}

async fn refused(repo: &TestRepo) -> Pushing {
    let (remotes, push_only) = repo.engine().raw_addresses().await.unwrap();
    Pushing::Refused { remotes, push_only }
}

async fn is_tight(repo: &TestRepo) {
    let remote = repo.path.with_file_name("remote.git");
    let remote = remote.to_str().unwrap();
    let pushing = refused(repo).await;
    let ways: [&[&str]; 5] = [
        &["push", "origin", "main"],
        &["-C", ".", "push", "origin", "main"],
        &["push", remote, "main"],
        &["push", "../remote.git", "main"],
        &["push", &format!("file://{remote}"), "main"],
    ];
    for way in ways {
        assert!(!works(repo, &pushing, way).await, "{way:?}");
    }
    assert!(works(repo, &pushing, &["fetch", "origin"]).await);
    assert_eq!(repo.git(&["ls-remote", remote]), "");
    // The same way works when it is allowed.
    assert!(works(repo, &Pushing::Allowed, ways[0]).await);
}

#[tokio::test]
async fn whichever_way_the_address_is_written() {
    for address in ["REMOTE", "../remote.git", "file://REMOTE"] {
        is_tight(&with_remote(address)).await;
    }
}

#[tokio::test]
async fn also_if_the_user_has_rules_for_addresses() {
    let repo = with_remote("short:remote.git");
    let folder = repo.path.parent().unwrap().to_str().unwrap();
    for name in ["insteadOf", "pushInsteadOf"] {
        repo.git(&["config", &format!("url.{folder}/.{name}"), "short:"]);
    }
    is_tight(&repo).await;
}

#[tokio::test]
async fn also_if_another_address_is_for_pushing() {
    let repo = with_remote("../remote.git");
    let remote = repo.path.with_file_name("remote.git");
    repo.git(&["config", "remote.origin.pushurl", remote.to_str().unwrap()]);
    is_tight(&repo).await;
}
