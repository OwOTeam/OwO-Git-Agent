//! Fetching asks one remote after the other, like `git fetch --all`.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;

/// `origin`, then one that is gone, then one that has a branch of its own.
fn with_three() -> TestRepo {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let gone = repo.path.with_file_name("gone.git");
    repo.git(&["remote", "add", "gone", gone.to_str().unwrap()]);
    let last = repo.path.with_file_name("last.git");
    repo.git(&["clone", "-q", "--bare", ".", last.to_str().unwrap()]);
    repo.git(&["remote", "add", "last", last.to_str().unwrap()]);
    repo.colleague_pushes(&remote, "new.txt", "new\n", "add new");
    repo
}

#[tokio::test]
async fn one_remote_that_is_gone_does_not_stop_the_others() {
    for background in [false, true] {
        let repo = with_three();
        let before = repo.head();
        let error = repo.engine().fetch(background).await.unwrap_err();
        assert_eq!(error.code, "git_remote_missing", "{}", error.detail);
        assert!(error.detail.ends_with("error: could not fetch gone"));
        assert_ne!(repo.git(&["rev-parse", "origin/main"]), before);
        assert_eq!(repo.git(&["rev-parse", "last/main"]), before);
    }
}

#[tokio::test]
async fn leaves_out_what_the_user_has_left_out() {
    for (name, value) in [("skipFetchAll", "true"), ("skipDefaultUpdate", "yes")] {
        let repo = with_three();
        repo.git(&["config", &format!("remote.gone.{name}"), value]);
        repo.git(&["config", "remote.last.skipFetchAll", "false"]);
        repo.engine().fetch(false).await.unwrap();
        repo.git(&["rev-parse", "last/main"]);
    }
}

/// The table that Git shows says `[rejected]`, as after a push. Pulling first
/// would be the wrong advice here.
#[tokio::test]
async fn a_tag_that_differs_is_no_refused_push() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let tag = ["-c", "tag.gpgSign=false", "tag", "v1"];
    repo.git(&tag);
    repo.colleague_pushes(&remote, "new.txt", "new\n", "add new");
    TestRepo::at(&remote).git(&[&tag[..], &["main"]].concat());
    repo.git(&["config", "remote.origin.tagOpt", "--tags"]);
    let error = repo.engine().fetch(false).await.unwrap_err();
    assert_eq!(error.code, "git_failed");
    assert!(error.detail.contains("would clobber existing tag"));
}
