//! What the user sees while something is fetched, pulled or pushed, and what
//! happens when it is stopped. The server is slow on purpose.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::slow::{commit_large, has, line, write_hook};
use common::underway::Fixture;
use owo_git_domain::transfer::{Kind, Step};
use owo_git_engine::workspace::{Plan, TransferOutcome as Outcome};

const MEGABYTE: usize = 1024 * 1024;

/// A further remote, asked after `origin` and through the same line.
fn second_remote(test: &Fixture) -> PathBuf {
    let second = test.repo.path.with_file_name("second.git");
    let from = test.remote.to_str().unwrap();
    let args = ["clone", "-q", "--bare", from, second.to_str().unwrap()];
    test.repo.git(&args);
    let address = format!("ssh://server{}", second.display());
    test.repo.git(&["remote", "add", "second", &address]);
    second
}

/// The server looks at everything for this long before it takes it.
fn works_for(remote: &Path, seconds: u32) {
    write_hook(
        &remote.join("hooks/pre-receive"),
        &format!("sleep {seconds}"),
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_push_tells_how_far_it_is() {
    let test = Fixture::new("--rate 2000000").await;
    commit_large(&test.repo, "video.bin", 3 * MEGABYTE);
    test.repo.write("notes.txt", "small\n");
    test.repo.commit("add notes");
    let running = test.push();
    let mut steps = Vec::new();
    let mut summary = false;
    while !running.is_finished() {
        if let Some(view) = test.last() {
            if steps.last() != Some(&view.step) {
                steps.push(view.step);
            }
            if view.step == Step::Uploading && !summary {
                summary = test.workspace.summaries().await[0].transferring;
            }
        }
        tokio::time::sleep(Duration::from_millis(2)).await;
    }
    running.await.unwrap().unwrap();
    let place = |step| steps.iter().position(|seen| *seen == step);
    assert!(
        place(Step::Connecting) < place(Step::Uploading),
        "{steps:?}"
    );
    assert!(place(Step::Uploading).is_some(), "{steps:?}");
    assert!(summary);

    let view = test.last().unwrap();
    assert_eq!((view.kind, view.rehearsal), (Kind::Push, false));
    assert_eq!(view.end.unwrap().outcome, Outcome::Done);
    assert!(view.bytes.unwrap() >= 3 * MEGABYTE as u64);
    assert!(!view.can_stop && !view.stopping);
    let load = view.load.unwrap();
    assert!(load.bytes >= view.bytes.unwrap());
    assert_eq!((load.commits, load.files), (2, 2));
    assert_eq!(load.largest.unwrap().path, "video.bin");
    let remote = view.remote.unwrap();
    assert_eq!((remote.name.as_str(), remote.github), ("origin", false));
    let error = test.workspace.stop_transfer(view.id).unwrap_err();
    assert_eq!(error.code, "transfer_settled");
    assert_eq!(has(&test.remote), test.repo.head());
}

#[tokio::test(flavor = "multi_thread")]
async fn a_push_stopped_on_the_way_does_not_arrive() {
    let test = Fixture::new("--rate 1000000").await;
    let before = has(&test.remote);
    commit_large(&test.repo, "video.bin", 4 * MEGABYTE);
    let running = test.push();
    test.stop_when(|view| view.step == Step::Uploading && view.bytes > Some(500_000))
        .await;
    assert_eq!(running.await.unwrap().unwrap_err().code, "transfer_stopped");
    let end = test.last().unwrap().end.unwrap();
    assert_eq!(end.outcome, Outcome::Stopped);
    tokio::time::sleep(Duration::from_secs(5)).await;
    assert_eq!(has(&test.remote), before);
    // And nothing is in the way of the next try.
    line(&test.repo, "");
    test.push().await.unwrap().unwrap();
    assert_eq!(has(&test.remote), test.repo.head());
}

/// Whoever stops it because nothing comes does not want to wait either.
#[tokio::test(flavor = "multi_thread")]
async fn stopping_does_not_wait_for_a_silent_server() {
    let test = Fixture::new("--silent").await;
    test.repo.write("notes.txt", "small\n");
    test.repo.commit("add notes");
    let running = test.push();
    test.until(|view| view.step == Step::Connecting && view.silent >= 1)
        .await;
    let start = Instant::now();
    test.stop_when(|_| true).await;
    assert_eq!(running.await.unwrap().unwrap_err().code, "transfer_stopped");
    assert!(start.elapsed() < Duration::from_secs(8));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_push_stopped_too_late_has_arrived() {
    let test = Fixture::new("").await;
    works_for(&test.remote, 3);
    test.repo.write("notes.txt", "small\n");
    test.repo.commit("add notes");
    // As the first push of a branch: Git also notes what it follows.
    test.repo.git(&["branch", "--unset-upstream"]);
    let running = test.push();
    test.stop_when(|view| view.step == Step::Server).await;
    test.until(|view| view.step == Step::Asking && !view.can_stop)
        .await;
    running.await.unwrap().unwrap();
    assert_eq!(test.last().unwrap().end.unwrap().outcome, Outcome::Arrived);
    assert_eq!(has(&test.remote), test.repo.head());
    let status = test.repo.engine().status().await.unwrap();
    assert_eq!(
        (status.upstream.as_deref(), status.ahead),
        (Some("origin/main"), 0)
    );
}

/// Then the server cannot have taken it, so nobody has to answer.
#[tokio::test(flavor = "multi_thread")]
async fn what_was_not_complete_is_not_there() {
    let test = Fixture::new("--rate 1000000").await;
    commit_large(&test.repo, "video.bin", 4 * MEGABYTE);
    let running = test.push();
    test.until(|view| view.bytes > Some(500_000)).await;
    // The server cannot be reached any more.
    test.repo.git(&["config", "core.sshCommand", "false"]);
    test.stop_when(|_| true).await;
    assert_eq!(running.await.unwrap().unwrap_err().code, "transfer_stopped");
    assert_eq!(test.last().unwrap().end.unwrap().outcome, Outcome::Stopped);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_line_that_breaks_is_told_as_such() {
    let test = Fixture::new("--rate 2000000 --drop 1500000").await;
    let before = has(&test.remote);
    commit_large(&test.repo, "video.bin", 4 * MEGABYTE);
    let error = test.push().await.unwrap().unwrap_err();
    assert_eq!(error.code, "git_network", "{}", error.detail);
    let view = test.last().unwrap();
    assert_eq!(view.end.unwrap().outcome, Outcome::Failed);
    assert!(view.bytes > Some(500_000));
    assert_eq!(has(&test.remote), before);
}

/// The server has everything, and only its answer gets lost. Git says then that
/// the push has failed.
#[tokio::test(flavor = "multi_thread")]
async fn a_line_that_breaks_at_the_end_does_not_hide_that_it_has_arrived() {
    let test = Fixture::new("--lose 100000").await;
    commit_large(&test.repo, "video.bin", MEGABYTE);
    test.push().await.unwrap().unwrap();
    let view = test.last().unwrap();
    assert_eq!(view.end.unwrap().outcome, Outcome::Arrived);
    assert_eq!(has(&test.remote), test.repo.head());
    let status = test.repo.engine().status().await.unwrap();
    assert_eq!(status.ahead, 0);
}

/// A server that says no has answered, so nobody has to ask it again.
#[tokio::test(flavor = "multi_thread")]
async fn a_push_that_is_refused_is_no_broken_line() {
    let test = Fixture::new("").await;
    let before = has(&test.remote);
    write_hook(
        &test.remote.join("hooks/pre-receive"),
        "echo 'Connection refused by the check' >&2\nexit 1",
    );
    test.repo.write("notes.txt", "small\n");
    test.repo.commit("add notes");
    let start = Instant::now();
    let error = test.push().await.unwrap().unwrap_err();
    assert!(
        error.detail.contains("hook declined"),
        "{}: {}",
        error.code,
        error.detail
    );
    assert!(start.elapsed() < Duration::from_secs(10));
    assert_eq!(has(&test.remote), before);
}

/// Everything was sent, and then the server cannot be reached any more. This
/// takes as long as the program goes on asking.
#[tokio::test(flavor = "multi_thread")]
async fn says_so_if_nobody_knows() {
    let test = Fixture::new("").await;
    works_for(&test.remote, 60);
    test.repo.write("notes.txt", "small\n");
    test.repo.commit("add notes");
    let running = test.push();
    test.until(|view| view.step == Step::Server).await;
    test.repo.git(&["config", "core.sshCommand", "false"]);
    test.stop_when(|_| true).await;
    assert_eq!(running.await.unwrap().unwrap_err().code, "push_unconfirmed");
    assert_eq!(test.last().unwrap().end.unwrap().outcome, Outcome::Unknown);
}

/// Git says nothing about a few large files unless they stay packed.
#[tokio::test(flavor = "multi_thread")]
async fn fetching_can_be_watched_and_stopped() {
    let test = Fixture::new("--rate 1000000").await;
    test.colleague_adds(4 * MEGABYTE);
    let known = test.repo.git(&["rev-parse", "origin/main"]);
    let running = test.fetch(false);
    test.stop_when(|view| view.step == Step::Downloading && view.bytes > Some(500_000))
        .await;
    assert_eq!(running.await.unwrap().unwrap_err().code, "transfer_stopped");
    assert_eq!(test.last().unwrap().end.unwrap().outcome, Outcome::Stopped);
    assert_eq!(test.repo.git(&["rev-parse", "origin/main"]), known);
    // The user wanted that, so it is no fault of the project.
    let summary = &test.workspace.summaries().await[0];
    assert_eq!((summary.fetch_error, summary.transferring), (None, false));
    line(&test.repo, "");
    test.fetch(false).await.unwrap().unwrap();
    assert!(test.last().unwrap().bytes.unwrap() >= 4 * MEGABYTE as u64);
    assert_ne!(test.repo.git(&["rev-parse", "origin/main"]), known);
}

/// What came from the first remote stays, and is no part of what was lost.
#[tokio::test(flavor = "multi_thread")]
async fn every_remote_counts_for_itself() {
    let test = Fixture::new("--rate 2000000").await;
    let known = test.repo.git(&["rev-parse", "origin/main"]);
    let second = second_remote(&test);
    test.colleague_adds(2 * MEGABYTE);
    test.somebody_adds(&second, "other", 4 * MEGABYTE);
    let first = 2 * MEGABYTE as u64;
    let running = test.fetch(false);
    test.stop_when(|view| {
        let at = view.remote.as_ref().map(|remote| remote.number);
        at == Some(2) && view.bytes > Some(first + 1_000_000)
    })
    .await;
    assert_eq!(running.await.unwrap().unwrap_err().code, "transfer_stopped");
    let view = test.last().unwrap();
    let end = view.end.unwrap();
    assert_eq!((end.outcome, end.updated), (Outcome::Stopped, 1));
    assert!(end.bytes.unwrap() < view.bytes.unwrap() - first + 100_000);
    assert_ne!(test.repo.git(&["rev-parse", "origin/main"]), known);

    // Now the second one is gone, and nothing has come from it.
    std::fs::rename(&second, second.with_extension("moved")).unwrap();
    test.somebody_adds(&test.remote, "again", MEGABYTE);
    test.fetch(false).await.unwrap().unwrap_err();
    let view = test.last().unwrap();
    assert!(view.bytes >= Some(MEGABYTE as u64));
    let end = view.end.unwrap();
    assert_eq!(
        (end.outcome, end.bytes, end.updated),
        (Outcome::Failed, None, 1)
    );
}

/// A check of the project can take minutes and say nothing. That is not the
/// fault of the network. Git LFS counts there, but only if it is asked to.
#[tokio::test(flavor = "multi_thread")]
async fn a_check_before_the_push_is_called_so() {
    let test = Fixture::new("").await;
    let hooks = test.repo.path.with_file_name("hooks");
    write_hook(
        &hooks.join("pre-push"),
        "sleep 2\n\
         [ \"$GIT_LFS_FORCE_PROGRESS\" = 1 ] || exit 1\n\
         printf 'Uploading LFS objects:  50%% (1/2), 5.0 MB | 1.0 MB/s\\r'\n\
         sleep 2",
    );
    let hooks = hooks.to_str().unwrap();
    test.repo.git(&["config", "core.hooksPath", hooks]);
    test.repo.write("notes.txt", "small\n");
    test.repo.commit("add notes");
    let running = test.push();
    test.until(|view| view.step == Step::Hook && view.silent >= 1)
        .await;
    test.until(|view| view.step == Step::Hook && (view.done, view.total) == (Some(1), Some(2)))
        .await;
    running.await.unwrap().unwrap();
    assert_eq!(has(&test.remote), test.repo.head());
}

/// An address can take the place of a remote, and it can contain a password.
#[tokio::test(flavor = "multi_thread")]
async fn an_address_is_shown_without_its_password() {
    let test = Fixture::new("").await;
    let place = test.remote.display();
    let address = format!("ssh://ann:never-show@server{place}");
    test.repo
        .git(&["config", "branch.main.pushRemote", &address]);
    test.repo.write("notes.txt", "small\n");
    test.repo.commit("add notes");
    test.push().await.unwrap().unwrap();
    assert_eq!(has(&test.remote), test.repo.head());
    let view = test.last().unwrap();
    let shown = format!("ssh://ann@server{place}");
    assert_eq!(view.remote.unwrap().name, shown);
    // Nobody knows here what is there already.
    assert_eq!(view.load, None);

    test.repo
        .git(&["config", "--unset", "branch.main.pushRemote"]);
    let other = "https://bob:never-show@example.com/b.git";
    test.repo.git(&["config", "remote.pushDefault", other]);
    let (remote, branch) = test.repo.engine().push_goal().await.unwrap();
    assert_eq!(remote, "https://bob@example.com/b.git");
    assert_eq!(branch, "main");
}

#[tokio::test(flavor = "multi_thread")]
async fn nobody_sees_the_automatic_fetching() {
    let test = Fixture::new("--rate 2000000").await;
    test.colleague_adds(2 * MEGABYTE);
    let running = test.fetch(true);
    while !running.is_finished() {
        assert_eq!(test.last(), None);
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    running.await.unwrap().unwrap();
}

#[tokio::test(flavor = "multi_thread")]
async fn waiting_can_be_stopped_too() {
    let test = Fixture::new("--rate 1000000").await;
    test.colleague_adds(3 * MEGABYTE);
    let first = test.fetch(true);
    tokio::time::sleep(Duration::from_millis(300)).await;
    let second = test.fetch(false);
    test.stop_when(|view| view.step == Step::Waiting).await;
    assert_eq!(second.await.unwrap().unwrap_err().code, "transfer_stopped");
    first.await.unwrap().unwrap();
}

/// The preview of a pull is what brings the commits. When it went well, the
/// question follows, and there is nothing more to say about it.
#[tokio::test(flavor = "multi_thread")]
async fn a_pull_is_seen_while_it_is_tried() {
    let test = Fixture::new("--rate 2000000").await;
    test.colleague_adds(2 * MEGABYTE);
    let (workspace, id) = (Arc::clone(&test.workspace), test.id.clone());
    let trial = tokio::spawn(async move { workspace.forecast(&id, &Plan::Pull).await });
    let view = test.until(|view| view.step == Step::Downloading).await;
    assert_eq!((view.kind, view.rehearsal), (Kind::Pull, true));
    let forecast = trial.await.unwrap().unwrap();
    assert_eq!(test.last(), None);
    let pull = test.workspace.pull(&test.id, Some(&forecast.seen));
    pull.await.unwrap();
    let view = test.last().unwrap();
    assert_eq!((view.step, view.rehearsal), (Step::Files, false));
    assert_eq!(view.end.unwrap().outcome, Outcome::Done);
    assert_eq!(has(&test.remote), test.repo.head());
}
