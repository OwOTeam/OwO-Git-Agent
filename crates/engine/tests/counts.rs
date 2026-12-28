//! The numbers in the switch above the history.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::zone::Zone;
use owo_git_engine::git::LogQuery;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{CommitCount, Workspace};

async fn setup(repo: &TestRepo) -> (Workspace, String) {
    let home = repo.path.with_file_name("owo-home");
    let workspace = Workspace::open(Home::isolated_in(&home)).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    (workspace, id)
}

fn add_commit(repo: &TestRepo, subject: &str) {
    repo.write("file.txt", subject);
    repo.commit(subject);
}

fn exactly(commits: u32) -> CommitCount {
    CommitCount {
        commits,
        shallow: false,
    }
}

/// How many rows the list has, with all of its pages.
async fn listed(repo: &TestRepo, all: bool) -> u32 {
    let query = LogQuery {
        all,
        limit: 200,
        ..LogQuery::default()
    };
    repo.engine().log(&query).await.unwrap().len() as u32
}

#[tokio::test]
async fn commits_are_counted_in_the_range_of_the_list() {
    let repo = TestRepo::diverged();
    repo.with_remote();
    repo.git(&["switch", "-q", "--detach"]);
    add_commit(&repo, "only a tag leads here");
    repo.git(&["tag", "--no-sign", "aside"]);
    repo.git(&["switch", "-q", "main"]);
    let (workspace, id) = setup(&repo).await;
    let current = workspace.commit_count(&id, false).await.unwrap();
    let all = workspace.commit_count(&id, true).await.unwrap();
    assert_eq!(current, exactly(listed(&repo, false).await));
    assert_eq!(all, exactly(listed(&repo, true).await));
    assert!(all.commits > current.commits + 1);
}

#[tokio::test]
async fn counts_follow_commits_branches_and_fetches() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let (workspace, id) = setup(&repo).await;
    let count = async |all| workspace.commit_count(&id, all).await.unwrap().commits;
    assert_eq!((count(false).await, count(true).await), (1, 1));

    add_commit(&repo, "two");
    assert_eq!((count(false).await, count(true).await), (2, 2));
    repo.git(&["switch", "-q", "-c", "old", "HEAD~1"]);
    assert_eq!((count(false).await, count(true).await), (1, 2));
    repo.colleague_pushes(&remote, "theirs.txt", "1\n", "three");
    repo.git(&["fetch", "-q"]);
    assert_eq!((count(false).await, count(true).await), (1, 3));

    // The people belong to the current branch, as their list does.
    let people = async || workspace.contributors(&id).await.unwrap().people.len();
    assert_eq!(people().await, 1);
    repo.git(&["switch", "-q", "--detach", "origin/main"]);
    let authors = repo.git(&["log", "--format=%ae"]);
    let authors: std::collections::HashSet<&str> = authors.lines().collect();
    assert_eq!(people().await, authors.len());
}

#[tokio::test]
async fn an_empty_repository_has_no_commits_and_nobody() {
    let repo = TestRepo::empty();
    let (workspace, id) = setup(&repo).await;
    for all in [false, true] {
        let count = workspace.commit_count(&id, all).await.unwrap();
        assert_eq!(count, exactly(0));
        assert_eq!(listed(&repo, all).await, 0);
    }
    assert!(workspace.contributors(&id).await.unwrap().people.is_empty());
    add_commit(&repo, "one");
    let count = workspace.commit_count(&id, true).await.unwrap();
    assert_eq!(count, exactly(1));
}

#[tokio::test]
async fn a_shallow_clone_says_so_until_the_rest_arrives() {
    let whole = TestRepo::new();
    whole.git(&["config", "user.name", "Bob"]);
    whole.git(&["config", "user.email", "bob@example.com"]);
    add_commit(&whole, "two");
    add_commit(&whole, "three");
    let part = whole.path.with_file_name("part");
    let part = part.to_str().unwrap();
    let address = format!("file://{}", whole.path.display());
    whole.git(&["clone", "-q", "--depth=2", &address, part]);
    let workspace =
        Workspace::open(Home::isolated_in(whole.path.with_file_name("owo-home"))).unwrap();
    let id = workspace.add(part.as_ref()).await.unwrap().id;
    let count = workspace.commit_count(&id, true).await.unwrap();
    assert_eq!((count.commits, count.shallow), (2, true));
    assert_eq!(workspace.contributors(&id).await.unwrap().people.len(), 1);

    // No branch moves, but there is more to count.
    whole.git(&["-C", part, "fetch", "-q", "--unshallow"]);
    let count = workspace.commit_count(&id, true).await.unwrap();
    assert_eq!(count, exactly(3));
    assert_eq!(workspace.contributors(&id).await.unwrap().people.len(), 2);
}

#[tokio::test]
async fn changing_the_calendar_changes_the_week_without_moving_the_branch() {
    let repo = TestRepo::new();
    repo.git(&[
        "commit",
        "--amend",
        "--no-edit",
        "--date=2026-12-20T23:30:00Z",
    ]);
    let (workspace, id) = setup(&repo).await;
    for (offset, start) in [
        (0, "2026-12-14"),
        (60, "2026-12-21"),
        (-60, "2026-12-14"),
        (0, "2026-12-14"),
    ] {
        let data = workspace
            .contributors_in(&id, Zone::fixed(offset))
            .await
            .unwrap();
        assert_eq!(data.people[0].weeks[0].start, start);
    }
}
