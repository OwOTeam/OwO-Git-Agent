//! A commit must not take a submodule back by accident, and the commands of the
//! program leave submodules alone.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::submodules::{PLACE, World, note, world};
use owo_git_domain::submodule::Standing;
use owo_git_engine::git::ResetMode;

async fn commit(world: &World, accepted: &[String]) -> Result<String, &'static str> {
    let done = world.workspace.commit(&world.id, "change", false, accepted);
    done.await.map_err(|error| error.code)
}

#[tokio::test]
async fn a_step_back_needs_a_yes() {
    let world = World::downloaded(1).await;
    // After a pull: the folder is still at the old commit.
    note(&world.repo, PLACE, &world.commits[2]);
    world.repo.git(&["commit", "-q", "-m", "newer icons"]);
    world.repo.git(&["add", "--all"]);
    let turns = world.workspace.turns(&world.id).await.unwrap();
    assert_eq!(turns.len(), 1);
    assert_eq!(turns[0].path, PLACE);
    assert_eq!(turns[0].standing, Standing::Older { by: 1 });
    let before = world.repo.head();
    assert_eq!(commit(&world, &[]).await, Err("submodule_goes_back"));
    let other = [format!("{} {PLACE}", world.commits[0])];
    assert_eq!(commit(&world, &other).await, Err("submodule_goes_back"));
    assert_eq!(world.repo.head(), before);
    assert!(commit(&world, &[turns[0].id.clone()]).await.is_ok());

    // Forward is what everybody wants.
    note(&world.repo, PLACE, &world.commits[2]);
    assert!(commit(&world, &[]).await.is_ok());
}

#[tokio::test]
async fn tells_apart_what_it_can_and_says_so_otherwise() {
    let there = World::downloaded(1).await;
    let inside = there.inside();
    inside.git(&["switch", "-q", "-c", "mine", &there.commits[0]]);
    inside.write("mine.txt", "x");
    inside.commit("mine");
    there.repo.git(&["add", "--all"]);
    let turns = there.workspace.turns(&there.id).await.unwrap();
    let apart = Standing::Apart {
        missing: 1,
        extra: 1,
    };
    assert_eq!(turns[0].standing, apart);

    let empty = world(1).await;
    note(&empty.repo, PLACE, &empty.commits[2]);
    let turns = empty.workspace.turns(&empty.id).await.unwrap();
    assert_eq!(turns[0].standing, Standing::Unknown);
    assert_eq!(empty.server.contacts(), 0);
}

/// The project could hide the change from the user with its own file.
#[tokio::test]
async fn a_hidden_submodule_is_found_too() {
    let world = World::downloaded(2).await;
    let key = "submodule.icons.ignore";
    let hide = ["config", "--file", ".gitmodules", key, "all"];
    world.repo.git(&hide);
    world.repo.git(&["commit", "-qam", "hide"]);
    note(&world.repo, PLACE, &world.commits[0]);
    assert_eq!(commit(&world, &[]).await, Err("submodule_goes_back"));
}

#[tokio::test]
async fn a_merge_may_bring_what_the_other_branch_says() {
    let world = World::downloaded(2).await;
    let git = |args: &[&str]| world.repo.git(args);
    git(&["switch", "-q", "-c", "back"]);
    note(&world.repo, PLACE, &world.commits[0]);
    git(&["commit", "-q", "-m", "the old icons were better"]);
    git(&["switch", "-q", "main"]);
    git(&["merge", "-q", "--no-ff", "--no-commit", "back"]);
    let turns = world.workspace.turns(&world.id).await.unwrap();
    assert!(turns.is_empty());
    assert!(commit(&world, &[]).await.is_ok());
}

/// With this setting, Git throws away changes in submodules. No preview says it.
#[tokio::test]
async fn own_commands_do_not_reach_into_submodules() {
    let world = World::downloaded(0).await;
    let git = world.repo.engine();
    world.repo.git(&["config", "submodule.recurse", "true"]);
    world.repo.git(&["branch", "other"]);
    world.repo.write("file.txt", "changed\n");
    world.repo.git(&["add", "file.txt"]);
    note(&world.repo, PLACE, &world.commits[1]);
    world.repo.git(&["commit", "-q", "-m", "next"]);
    let inside = world.inside();
    inside.write("icon.txt", "mine\n");
    let is_mine = || inside.read("icon.txt") == "mine\n" && inside.head() == world.commits[0];

    git.discard(&[PLACE.to_owned()], &[]).await.unwrap();
    assert!(is_mine());
    git.switch("other", false).await.unwrap();
    assert!(is_mine());
    git.switch("main", false).await.unwrap();
    assert!(is_mine());
    git.reset("other", ResetMode::Hard).await.unwrap();
    assert!(is_mine());
}

#[tokio::test]
async fn every_way_of_showing_changes_can_be_read() {
    let world = World::downloaded(0).await;
    note(&world.repo, PLACE, &world.commits[2]);
    let git = world.repo.engine();
    for style in ["short", "log", "diff"] {
        world.repo.git(&["config", "diff.submodule", style]);
        let diff = git.file_diff(PLACE, true, false).await.unwrap();
        assert_eq!(diff.hunks.len(), 1, "{style}");
    }
}
