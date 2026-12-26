//! Fetching and pushing end when nothing comes any more, or when the user
//! stops them: with everything that Git has started for it.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::time::{Duration, Instant};

use common::TestRepo;
use common::slow::{behind, commit_large, has, write_hook};
use owo_git_engine::git::PushMode;

const MEGABYTE: usize = 1024 * 1024;

/// Git hands the data over to other programs. As long as they run, the push can
/// still arrive.
#[tokio::test]
async fn what_has_timed_out_does_not_arrive_later() {
    let repo = TestRepo::new();
    let remote = behind(&repo, "--pause 1000000 5");
    let before = has(&remote);
    commit_large(&repo, "video.bin", 3 * MEGABYTE);
    let git = repo.engine().patient_for(Duration::from_secs(2));
    let error = git.push(PushMode::Normal).await.unwrap_err();
    assert_eq!(error.code, "git_timeout");
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(has(&remote), before);
}

/// A large history over a slow line can take hours. What counts is whether
/// something still comes.
#[tokio::test]
async fn what_still_moves_may_take_its_time() {
    let repo = TestRepo::new();
    let remote = behind(&repo, "--rate 700000");
    commit_large(&repo, "video.bin", 5 * MEGABYTE);
    let limit = Duration::from_secs(4);
    let start = Instant::now();
    let git = repo.engine().patient_for(limit);
    git.push(PushMode::Normal).await.unwrap();
    assert!(start.elapsed() > limit);
    assert_eq!(has(&remote), repo.head());
}

/// But not if nobody has asked for it: nobody sees it, and whoever wants to
/// push has to wait until it is over.
#[tokio::test]
async fn automatic_fetching_ends_although_something_still_comes() {
    let repo = TestRepo::new();
    let remote = behind(&repo, "--rate 400000");
    let other = repo.path.with_file_name("other");
    let (from, to) = (remote.to_str().unwrap(), other.to_str().unwrap());
    repo.git(&["clone", "-q", from, to]);
    let other = TestRepo::at(&other);
    other.git(&["config", "user.name", "Test"]);
    other.git(&["config", "user.email", "test@example.com"]);
    other.git(&["config", "commit.gpgsign", "false"]);
    commit_large(&other, "video.bin", 6 * MEGABYTE);
    other.git(&["push", "-q"]);
    let git = repo.engine().patient_for(Duration::from_secs(3));
    let start = Instant::now();
    let error = git.fetch(true).await.unwrap_err();
    assert_eq!(error.code, "git_timeout");
    assert!(start.elapsed() < Duration::from_secs(6));
    // Whoever has asked for it gets everything.
    git.fetch(false).await.unwrap();
    assert!(start.elapsed() > Duration::from_secs(10));
}

/// Such as when the program ends: nobody is there to say that it has arrived.
#[tokio::test]
async fn what_is_given_up_ends_with_everything() {
    let repo = TestRepo::new();
    let remote = behind(&repo, "--pause 1000000 5");
    let before = has(&remote);
    commit_large(&repo, "video.bin", 3 * MEGABYTE);
    let git = repo.engine();
    let push = git.push(PushMode::Normal);
    let given_up = tokio::time::timeout(Duration::from_secs(2), push).await;
    assert!(given_up.is_err());
    tokio::time::sleep(Duration::from_secs(6)).await;
    assert_eq!(has(&remote), before);
}

/// An agent asks for a push in its own words. It is told the truth as well.
#[tokio::test]
async fn an_agent_hears_that_it_has_arrived() {
    let repo = TestRepo::new();
    let remote = behind(&repo, "");
    write_hook(&remote.join("hooks/pre-receive"), "sleep 4");
    repo.write("notes.txt", "small\n");
    repo.commit("add notes");
    let git = repo.engine().patient_for(Duration::from_secs(2));
    let words = ["push", "--quiet", "origin", "main"].map(str::to_owned);
    let (fine, said) = git.carry_out(Path::new(""), &words).await.unwrap();
    assert!(fine, "{said}");
    assert_eq!(has(&remote), repo.head());
}

/// `--quiet` keeps Git from saying what a trial would send. That is not the
/// same as nothing being left to send.
#[tokio::test]
async fn an_agent_hears_that_it_has_not_arrived() {
    let repo = TestRepo::new();
    behind(&repo, "--pause 1000000 60");
    commit_large(&repo, "video.bin", 3 * MEGABYTE);
    let git = repo.engine().patient_for(Duration::from_secs(2));
    let words = ["push", "--quiet", "origin", "main"].map(str::to_owned);
    let error = git.carry_out(Path::new(""), &words).await.unwrap_err();
    assert_eq!(error.code, "git_timeout");
}
