//! Lines of agents about which something is not certain. The program is there, so
//! a doubt means that the user is asked, and never that the line runs.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::held::{COMMIT, World, verdict, world, world_with};
use owo_git_domain::board::Agent;
use owo_git_domain::follow::Who;
use owo_git_domain::git_command::{Operation, Shell};
use owo_git_domain::hold::{Held, Verdict};
use owo_git_domain::requests::{Ending, Warning};
use owo_git_engine::workspace::Decided;

/// The reason, if the line does not run.
async fn refused(told: common::held::Told) -> String {
    match verdict(told).await {
        Verdict::No { reason } => reason,
        other => panic!("{other:?}"),
    }
}

async fn another_held(world: &World) -> (TestRepo, String) {
    let other = TestRepo::new();
    other.write("file.txt", "changed there\n");
    let id = world.workspace.add(&other.path).await.unwrap().id;
    world.workspace.hold(&id, true).unwrap();
    (other, id)
}

#[tokio::test]
async fn asks_if_only_the_shell_knows_the_place() {
    let world = world().await;
    for line in [
        "git -C \"$ROOT\" push",
        "cd \"$ROOT\" && git commit -am x",
        "export GIT_DIR=$X; git commit -am x",
        "for d in a b; do git -C $d push; done",
        // It is not there yet.
        "mkdir new && cd new && git init",
        "cat <<EOF\ngit push",
    ] {
        let request = world.question(line).await;
        assert!(request.lost && request.others, "{line}");
        let shown = request.rehearsal.as_ref().unwrap();
        assert_eq!(shown.unknown.as_deref(), Some("line"), "{line}");
    }
    // The agent still has to ask by its own rules.
    let told = world.runs("git -C \"$ROOT\" commit -am x");
    world.decide(&world.shown(1).await, Decided::Agree, "");
    assert_eq!(verdict(told).await, Verdict::Partly);
    assert!(!world.question(COMMIT).await.lost);
    assert!(world.workspace.missed_lines().is_empty());
}

#[tokio::test]
async fn a_place_unknown_to_everybody_is_written_down_elsewhere() {
    let world = world().await;
    let other = TestRepo::new();
    for line in [
        "git -C ./new-folder commit -am x",
        "cd new && git commit -m x",
        "git push",
        "git -C \"$ROOT\" status",
    ] {
        let told = verdict(world.runs_in(&other.path, line)).await;
        assert_eq!(told, Verdict::Free, "{line}");
    }
    assert!(world.workspace.missed_lines().is_empty());
    let line = "git -C \"$ROOT\" commit -am x && git -C \"$ROOT\" push";
    let told = verdict(world.runs_in(&other.path, line)).await;
    assert_eq!(told, Verdict::Free);
    let missed = world.workspace.missed_lines();
    assert_eq!(missed.len(), 1);
    assert!(missed[0].project.is_none() && missed[0].project_name.is_none());
    let expected = [Operation::Commit, Operation::Push];
    assert_eq!(missed[0].operations, expected);
}

#[tokio::test]
async fn a_message_that_nobody_can_read_is_asked_about() {
    let world = world().await;
    let who = Who {
        agent: Agent::Codex,
        talk: String::new(),
        helper: None,
    };
    let folder = world.repo.path.to_string_lossy().into_owned();
    let held = Held::unread(who, folder, "{\"tool_input\": git");
    assert_eq!(held.shell, Shell::Unknown);
    let (workspace, key) = (world.workspace.clone(), world.gate().unwrap().key);
    let told = tokio::spawn(async move { workspace.hold_line(&key, held).await });
    let request = world.shown(1).await;
    assert_eq!(request.command, "{\"tool_input\": git");
    assert!(request.lost && request.operation == Operation::Other);
    world.decide(&request, Decided::No, "");
    refused(told).await;
}

#[tokio::test]
async fn a_preview_that_fails_is_a_question_and_a_failed_backup_is_a_no() {
    let world = world().await;
    let told = world.runs("git reset --hard");
    let first = world.shown(1).await;
    assert!(first.trouble.is_none());
    // From now on, Git cannot read what is staged.
    let index = world.repo.path.join(".git/index");
    let good = std::fs::read(&index).unwrap();
    std::fs::write(&index, "broken").unwrap();
    world.decide(&first, Decided::Agree, "");
    // It cannot be seen any more, and the user hears that.
    let second = world.shown(2).await;
    assert!(second.changed && !told.is_finished());
    let trouble = second.trouble.as_ref().unwrap();
    assert!(trouble.detail.contains("index"), "{trouble:?}");
    let shown = second.rehearsal.as_ref().unwrap();
    assert_eq!(shown.unknown.as_deref(), Some("failed"));
    assert_eq!(second.warnings, [Warning::Discards]);
    world.decide(&second, Decided::Agree, "");
    let reason = refused(told).await;
    assert!(reason.starts_with("Nothing was done. The user agreed, but"));
    assert!(reason.contains("backup"), "{reason}");
    assert_eq!(world.ended(), Some(Ending::Unsaved));
    let why = world.workspace.visits().visits[0].why.clone().unwrap();
    assert!(why.contains("index"), "{why}");

    // As soon as it can be shown again, the yes was about something else.
    let told = world.runs("git reset --hard");
    let first = world.shown(1).await;
    assert!(first.trouble.is_some());
    std::fs::write(&index, good).unwrap();
    world.decide(&first, Decided::Agree, "");
    let second = world.shown(2).await;
    assert!(second.trouble.is_none());
    world.decide(&second, Decided::Agree, "");
    assert_eq!(verdict(told).await, Verdict::Go);
}

#[tokio::test]
async fn one_question_shows_every_project_of_a_line() {
    let world = world().await;
    let (other, id) = another_held(&world).await;
    let there = other.path.display();
    let line = format!("{COMMIT} && git -C '{there}' commit -am 'feat: there'");
    let told = world.runs(&line);
    let request = world.shown(1).await;
    assert_eq!((&request.project, &request.command), (&world.id, &line));
    assert!(!request.others && !request.lost && request.unseen.is_empty());
    let subject = |shown: &Option<Box<owo_git_domain::rehearsal::Rehearsal>>| {
        shown.as_ref().unwrap().after.dots[0].subject.clone()
    };
    assert_eq!(subject(&request.rehearsal), "fix: x");
    let [part] = &request.also[..] else {
        panic!("{:?}", request.also);
    };
    assert_eq!((&part.project, &part.operation), (&id, &Operation::Commit));
    assert_eq!(subject(&part.rehearsal), "feat: there");
    assert!(part.command.ends_with("commit -am 'feat: there'"));
    // What changes there makes it another question, too.
    other.write("file.txt", "and again\n");
    world.decide(&request, Decided::Agree, "");
    let request = world.shown(2).await;
    assert!(request.changed);
    world.decide(&request, Decided::Agree, "");
    assert_eq!(verdict(told).await, Verdict::Go);

    // Both are saved, and the push names the question.
    let count = async |repo: &TestRepo| repo.engine().backups().await.unwrap().len();
    world.repo.with_remote();
    let before = (count(&world.repo).await, count(&other).await);
    let line = format!("git reset --hard; git -C '{there}' reset --hard && git push");
    let told = world.runs(&line);
    let request = world.shown(1).await;
    assert_eq!(request.operation, Operation::Push);
    assert_eq!(request.warnings, [Warning::Discards, Warning::Published]);
    world.decide(&request, Decided::Agree, "");
    assert_eq!(verdict(told).await, Verdict::Go);
    let after = (count(&world.repo).await, count(&other).await);
    assert!(after.0 > before.0 && after.1 > before.1);

    // Nothing of this one was shown.
    world.workspace.hold(&id, false).unwrap();
    let told = world.runs(&format!("{COMMIT} && git -C '{there}' reset --hard"));
    let request = world.shown(1).await;
    assert!(request.others && request.also.is_empty());
    world.decide(&request, Decided::Agree, "");
    assert_eq!(verdict(told).await, Verdict::Partly);
}

#[tokio::test]
async fn work_trees_of_one_project_are_shown_together() {
    let world = world().await;
    let folder = ".trees/topic";
    world
        .repo
        .git(&["worktree", "add", "-q", "-b", "topic", folder]);
    let tree = world.repo.path.join(folder);
    std::fs::write(tree.join("file.txt"), "in the tree\n").unwrap();
    let line = "git commit -am 'fix: a'; (cd .trees/topic && git commit -am 'fix: b')";
    let request = world.question(line).await;
    assert!(request.tree.is_none());
    assert_eq!(request.also[0].tree.as_deref(), Some("topic"));
    // A shell takes the link back by its name, and not by where it leads.
    let link = world.repo.path.join("link");
    std::os::unix::fs::symlink("/usr/share", link).unwrap();
    let request = world.question("cd link && cd .. && git commit -am x").await;
    assert_eq!(request.project, world.id);
}

#[tokio::test]
async fn the_end_of_the_program_does_not_wait_for_a_preview() {
    let world = world_with(|workspace| workspace.with_hold_limit(600)).await;
    let told = world.runs(COMMIT);
    // Whether it is shown already or not.
    while !world.workspace.holds_a_line() {
        tokio::task::yield_now().await;
    }
    world.workspace.close_requests();
    assert!(refused(told).await.contains("is being closed"));
}
