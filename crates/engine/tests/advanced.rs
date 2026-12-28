//! Picking, reverting, resetting, tidying up, remotes and looking back.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::labels::LabelKind;
use owo_git_domain::tidy::{TidyAction, TidyStep};
use owo_git_engine::git::{Integration, OperationStep, ResetMode};

fn subjects(repo: &TestRepo) -> Vec<String> {
    let log = repo.git(&["log", "--format=%s"]);
    log.lines().map(str::to_owned).collect()
}

fn step(commit: &str, action: TidyAction, message: Option<&str>) -> TidyStep {
    TidyStep {
        commit: commit.to_owned(),
        action,
        message: message.map(str::to_owned),
    }
}

/// `main` with the commits base, one, two and three, each with its own file.
fn three() -> TestRepo {
    let repo = TestRepo::new();
    for name in ["one", "two", "three"] {
        repo.write(&format!("{name}.txt"), name);
        repo.commit(name);
    }
    repo
}

#[tokio::test]
async fn picks_and_reverts_with_a_way_back() {
    let repo = TestRepo::new();
    repo.git(&["switch", "-qc", "topic"]);
    repo.write("new.txt", "1\n");
    repo.commit("topic work");
    repo.git(&["switch", "-q", "main"]);
    // With the same parent, the copy would be the very same commit.
    repo.write("other.txt", "1\n");
    repo.commit("main work");
    let git = repo.engine();
    assert_eq!(git.pick("topic").await.unwrap(), Integration::Done);
    assert!(repo.path.join("new.txt").exists());
    assert_eq!(git.revert("HEAD").await.unwrap(), Integration::Done);
    assert!(!repo.path.join("new.txt").exists());
    assert_eq!(subjects(&repo)[0], "Revert \"topic work\"");
    let actions: Vec<_> = git.backups().await.unwrap();
    let actions: Vec<_> = actions
        .iter()
        .map(|backup| backup.action.as_str())
        .collect();
    assert_eq!(actions, ["revert", "cherry-pick"]);
    // A merge is taken back as a whole.
    repo.git(&["merge", "-q", "--no-ff", "--no-edit", "topic"]);
    assert!(repo.path.join("new.txt").exists());
    assert_eq!(git.revert("HEAD").await.unwrap(), Integration::Done);
    assert!(!repo.path.join("new.txt").exists());
}

#[tokio::test]
async fn a_pick_that_conflicts_waits_for_the_user() {
    let repo = TestRepo::new();
    repo.git(&["switch", "-qc", "topic"]);
    repo.write("file.txt", "a\ntopic\nc\n");
    repo.commit("topic");
    repo.git(&["switch", "-q", "main"]);
    repo.write("file.txt", "a\nmain\nc\n");
    repo.commit("main");
    let git = repo.engine();
    assert_eq!(git.pick("topic").await.unwrap(), Integration::Conflicts);
    assert_eq!(
        git.pick("topic").await.unwrap_err().code,
        "operation_running"
    );
}

#[tokio::test]
async fn resets_in_three_ways_and_keeps_what_was_there() {
    let repo = three();
    let git = repo.engine();
    git.reset("HEAD~1", ResetMode::Soft).await.unwrap();
    assert_eq!(git.status().await.unwrap().staged.len(), 1);
    git.reset("HEAD", ResetMode::Mixed).await.unwrap();
    let status = git.status().await.unwrap();
    assert_eq!((status.staged.len(), status.unstaged.len()), (0, 1));
    repo.write("one.txt", "changed");
    git.reset("HEAD~1", ResetMode::Hard).await.unwrap();
    assert_eq!(subjects(&repo), ["one", "base"]);
    assert_eq!(repo.read("one.txt"), "one");
    // Both the commits and the uncommitted change can come back.
    let backups = git.backups().await.unwrap();
    let change = backups
        .iter()
        .find(|backup| backup.action == "discard")
        .unwrap();
    git.restore_backup(&change.id).await.unwrap();
    assert_eq!(repo.read("one.txt"), "changed");
}

#[tokio::test]
async fn tidies_up_commits_that_were_not_pushed() {
    let repo = TestRepo::new();
    repo.with_remote();
    for name in ["one", "two", "three", "four"] {
        repo.write(&format!("{name}.txt"), name);
        repo.commit(name);
    }
    let git = repo.engine();
    let list = git.unpublished().await.unwrap();
    let ids: Vec<&str> = list
        .commits
        .iter()
        .map(|commit| commit.id.as_str())
        .collect();
    assert_eq!(list.commits[0].subject, "one");
    assert!(!list.more);
    let [one, two, three, four] = ids[..] else {
        panic!("{ids:?}")
    };
    use TidyAction::{Drop, Join, Keep};
    let message = "feat: \"both\" $(x)\n\nWith a body";
    let steps = [
        step(three, Keep, None),
        step(one, Keep, Some(message)),
        step(two, Join, None),
        step(four, Drop, None),
    ];
    assert_eq!(
        git.tidy(&list.head, &steps, false).await.unwrap(),
        Integration::Done
    );
    assert_eq!(subjects(&repo), ["feat: \"both\" $(x)", "three", "base"]);
    assert_eq!(repo.git(&["log", "-1", "--format=%B"]).trim(), message);
    assert!(repo.path.join("two.txt").exists() && !repo.path.join("four.txt").exists());
    // The list is outdated now.
    let error = git.tidy(&list.head, &steps, false).await.unwrap_err();
    assert_eq!(error.code, "git_history_changed");
    // Everything can be dropped, and the backup brings it back.
    let list = git.unpublished().await.unwrap();
    let steps: Vec<_> = list
        .commits
        .iter()
        .map(|commit| step(&commit.id, Drop, None))
        .collect();
    git.tidy(&list.head, &steps, false).await.unwrap();
    assert_eq!(subjects(&repo), ["base"]);
    let last = git.backups().await.unwrap().remove(0);
    assert_eq!(last.action, "tidy");
    git.restore_backup(&last.id).await.unwrap();
    assert_eq!(subjects(&repo).len(), 3);
}

#[tokio::test]
async fn tidying_goes_on_after_a_conflict() {
    let repo = TestRepo::empty();
    for (text, subject) in [("1\n", "one"), ("2\n", "two"), ("3\n", "three")] {
        repo.write("file.txt", text);
        repo.commit(subject);
    }
    let git = repo.engine();
    let list = git.unpublished().await.unwrap();
    use TidyAction::{Drop, Keep};
    let steps = [
        step(&list.commits[0].id, Keep, None),
        step(&list.commits[1].id, Drop, None),
        step(&list.commits[2].id, Keep, Some("renamed")),
    ];
    assert_eq!(
        git.tidy(&list.head, &steps, false).await.unwrap(),
        Integration::Conflicts
    );
    repo.write("file.txt", "3\n");
    repo.git(&["add", "file.txt"]);
    let next = owo_git_engine::git::OperationStep::Continue;
    assert_eq!(git.step_operation(next).await.unwrap(), Integration::Done);
    assert_eq!(subjects(&repo), ["renamed", "one"]);
}

#[tokio::test]
async fn a_merge_ends_the_list_of_commits_to_tidy() {
    let repo = three();
    repo.git(&["switch", "-qc", "side", "HEAD~1"]);
    repo.write("side.txt", "1");
    repo.commit("side");
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["merge", "-q", "--no-edit", "side"]);
    repo.write("last.txt", "1");
    repo.commit("last");
    let list = repo.engine().unpublished().await.unwrap();
    assert!(list.more);
    assert_eq!(list.commits.len(), 1);
}

#[tokio::test]
async fn manages_remotes_and_their_branches() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let git = repo.engine();
    git.create_remote("fork", "https://ann:secret@example.com/x.git")
        .await
        .unwrap();
    let remotes = git.remotes().await.unwrap();
    let fork = remotes.iter().find(|remote| remote.name == "fork").unwrap();
    assert_eq!(
        (fork.url.as_str(), fork.hides_password),
        ("https://ann@example.com/x.git", true)
    );
    for (name, url) in [
        ("-x", "u"),
        ("a..b", "u"),
        ("ok", "--upload-pack=x"),
        ("ok", " "),
    ] {
        assert!(git.create_remote(name, url).await.is_err(), "{name} {url}");
    }
    git.change_remote("fork", "mine", Some("https://example.com/y.git"))
        .await
        .unwrap();
    assert_eq!(git.remotes().await.unwrap()[1].name, "mine");
    git.remove_remote("mine").await.unwrap();
    assert_eq!(git.remotes().await.unwrap().len(), 1);

    repo.git(&["branch", "old/name"]);
    git.rename_branch("old/name", "new/name").await.unwrap();
    git.set_upstream("new/name", Some("origin/main"))
        .await
        .unwrap();
    let branches = git.branches().await.unwrap();
    let branch = branches
        .iter()
        .find(|branch| branch.name == "new/name")
        .unwrap();
    assert_eq!(branch.upstream.as_deref(), Some("origin/main"));
    git.set_upstream("new/name", None).await.unwrap();
    assert!(
        git.set_upstream("new/name", Some("origin/none"))
            .await
            .is_err()
    );

    repo.git(&["push", "-q", "origin", "new/name"]);
    git.delete_remote_branch("origin/new/name").await.unwrap();
    let there = repo.git(&["ls-remote", "--heads", remote.to_str().unwrap()]);
    assert!(!there.contains("new/name") && there.contains("main"));
    assert_eq!(git.backups().await.unwrap()[0].branch, "new/name");
    assert!(git.delete_remote_branch("origin/none").await.is_err());
    git.prune_remote("origin").await.unwrap();
}

#[tokio::test]
async fn looks_back() {
    let repo = three();
    repo.git(&["tag", "-am", "x", "v1", "HEAD~1"]);
    repo.git(&["branch", "side", "HEAD~1"]);
    repo.write("one.txt", "one\nnew\n");
    let git = repo.engine();

    let detail = git.commit_detail("HEAD~1").await.unwrap();
    let labels: Vec<_> = detail
        .labels
        .iter()
        .map(|l| (l.kind, l.name.as_str()))
        .collect();
    assert_eq!(
        labels,
        [(LabelKind::Branch, "side"), (LabelKind::Tag, "v1")]
    );
    assert_eq!(detail.committer, "Test");
    let around = git.containing("HEAD~1").await.unwrap();
    assert_eq!(
        around.iter().map(|l| l.name.as_str()).collect::<Vec<_>>(),
        ["main", "side"]
    );
    assert!(around[0].current);

    let blame = git.blame("one.txt", None).await.unwrap();
    assert_eq!(blame.blocks.last().unwrap().commit, None);
    let blame = git.blame("one.txt", Some("HEAD")).await.unwrap();
    assert_eq!(blame.blocks[0].subject, "one");
    assert!(git.blame("../x", None).await.is_err());

    let steps = git.reflog().await.unwrap();
    assert_eq!(
        (steps[0].action.as_str(), steps[0].subject.as_str()),
        ("commit", "three")
    );
    assert!(steps[0].date.starts_with("20"));

    let difference = git.compare("side", "main", false).await.unwrap();
    assert_eq!((difference.ahead, difference.behind), (1, 0));
    assert_eq!(difference.files[0].path, "three.txt");
    let diff = git
        .compare_file("side", "main", "three.txt", None, false)
        .await
        .unwrap();
    assert_eq!(diff.hunks.len(), 1);
}

#[tokio::test]
async fn commits_without_a_branch_are_kept_when_they_are_left() {
    let repo = three();
    let git = repo.engine();
    // Nothing is lost by looking at an old commit.
    repo.git(&["checkout", "-q", "HEAD~1"]);
    git.switch("main", false).await.unwrap();
    assert!(git.backups().await.unwrap().is_empty());

    repo.git(&["checkout", "-q", "HEAD~1"]);
    repo.write("loose.txt", "loose");
    repo.commit("loose");
    let loose = repo.head();
    // A branch that begins here keeps them by itself.
    git.create_branch("beside", None).await.unwrap();
    assert!(git.backups().await.unwrap().is_empty());

    repo.git(&["checkout", "-q", "--detach"]);
    repo.git(&["branch", "-D", "beside"]);
    git.switch("main", false).await.unwrap();
    let backup = git.backups().await.unwrap().remove(0);
    assert_eq!(
        (backup.action.as_str(), backup.commit),
        ("switch", loose.clone())
    );
    // They come back beside what is here now, as often as wanted.
    let main = repo.head();
    git.restore_backup(&backup.id).await.unwrap();
    git.restore_backup(&backup.id).await.unwrap();
    assert_eq!(
        repo.git(&["rev-parse", "recovered", "recovered-2"]),
        format!("{loose}\n{loose}")
    );
    assert_eq!(
        (repo.head(), repo.git(&["branch", "--show-current"])),
        (main, "main".to_owned())
    );
}

#[tokio::test]
async fn giving_up_a_rebase_keeps_what_was_moved_so_far() {
    let repo = TestRepo::diverged();
    let git = repo.engine();
    let old = repo.head();
    // The first commit has been moved, the second one stops.
    assert!(!repo.try_git(&["rebase", "main"]).0);
    let moved = repo.head();
    git.step_operation(OperationStep::Abort).await.unwrap();
    assert_eq!(repo.head(), old);
    let backup = git.backups().await.unwrap().remove(0);
    assert_eq!((backup.action.as_str(), backup.commit), ("switch", moved));
}

#[tokio::test]
async fn a_rebase_begun_elsewhere_has_a_way_back_too() {
    let repo = TestRepo::diverged();
    let git = repo.engine();
    let old = repo.head();
    assert!(!repo.try_git(&["rebase", "main"]).0);
    git.step_operation(OperationStep::Skip).await.unwrap();
    assert_ne!(repo.head(), old);
    let backup = git.backups().await.unwrap().remove(0);
    assert_eq!((backup.action.as_str(), &backup.commit), ("rebase", &old));
    git.restore_backup(&backup.id).await.unwrap();
    assert_eq!(repo.head(), old);
}

#[tokio::test]
async fn a_backup_that_cannot_be_restored_yet_stays_on_top() {
    let repo = TestRepo::diverged();
    let git = repo.engine();
    let old = repo.head();
    git.reset("HEAD~1", ResetMode::Mixed).await.unwrap();
    let before = git.backups().await.unwrap();
    // What the later commit had changed is in the way.
    let error = git.restore_backup(&before[0].id).await.unwrap_err();
    assert_eq!(error.code, "git_would_overwrite");
    assert_eq!(git.backups().await.unwrap(), before);
    git.stash("").await.unwrap();
    let backup = &git.backups().await.unwrap()[0];
    git.restore_backup(&backup.id).await.unwrap();
    assert_eq!(repo.head(), old);
}

/// Without a commit there is nothing to save first, so nothing may be removed
/// from the list either when it does not work.
#[tokio::test]
async fn a_failed_restore_never_removes_a_backup_of_the_user() {
    let repo = TestRepo::diverged();
    let git = repo.engine();
    git.reset("HEAD~1", ResetMode::Hard).await.unwrap();
    let before = git.backups().await.unwrap();
    repo.git(&["update-ref", "-d", "refs/heads/topic"]);
    repo.write("other.txt", "in the way\n");
    let done = git.restore_backup(&before[0].id).await;
    assert_eq!(git.backups().await.unwrap(), before, "{done:?}");
}
