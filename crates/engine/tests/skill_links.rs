//! The skill that comes with the program is linked, not copied.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::pack::*;
use owo_git_domain::board::Agent;
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::skill_pack::CopyState;
use owo_git_domain::task::{Permission, State};
use owo_git_engine::workspace::NewTask;

#[tokio::test]
async fn one_real_copy_and_links_to_it() {
    let world = World::new(&[".claude", ".codex"]).await;
    world.install(true, &[CLAUDE, COMMON]).await;
    world.install(false, &[CLAUDE]).await;
    for link in [world.here(CLAUDE), world.here(COMMON), world.user(CLAUDE)] {
        assert_eq!(std::fs::read_link(&link).unwrap(), world.source());
    }
    // It leads to a folder of this computer, so nobody may commit it.
    assert_eq!(world.repo.git(&["status", "--porcelain"]), "");
    let rules = world.repo.path.join(".git/info/exclude");
    let rules = || std::fs::read_to_string(&rules).unwrap();
    assert!(rules().contains(&format!("/{CLAUDE}/{NAME}\n")));

    // One file changes with a new version, and every project has it.
    age(&world.source());
    assert_eq!(world.state(CLAUDE).await, CopyState::Older);
    assert!(world.updated().await);
    assert!(!main_file(&world.here(CLAUDE)).contains("An old line."));
    assert!(world.here(COMMON).join("references/git.md").is_file());
    assert!(!world.updated().await);

    // The data folder was emptied.
    std::fs::remove_dir_all(world.source()).unwrap();
    assert!(world.updated().await);
    assert_eq!(world.state(CLAUDE).await, CopyState::Current);

    // The others still need it.
    let folders = vec![CLAUDE.to_owned()];
    let removed = world
        .workspace
        .remove_skill_pack(Some(&world.project), folders);
    assert!(removed.await.unwrap().kept.is_empty());
    assert!(!rules().contains(&format!("/{CLAUDE}/{NAME}\n")));
    assert_eq!(world.state(COMMON).await, CopyState::Current);
    assert!(main_file(&world.user(CLAUDE)).contains("name:"));
}

#[tokio::test]
async fn changes_behind_a_link_are_kept() {
    let world = World::new(&[".claude"]).await;
    world.install(true, &[CLAUDE]).await;
    let own = main_file(&world.source()) + "My own rule.\n";
    std::fs::write(world.here(CLAUDE).join("SKILL.md"), &own).unwrap();
    let places = world.places(true).await;
    assert_eq!(
        (places[0].state, places[0].linked),
        (CopyState::Edited, true)
    );
    assert!(!world.updated().await);
    // Another link does not touch it either.
    world.install(false, &[CLAUDE]).await;
    assert_eq!(main_file(&world.source()), own);

    let project = Some(world.project.as_str());
    let replaced = world
        .workspace
        .install_skill_pack(project, order(&[CLAUDE], true));
    let kept = replaced.await.unwrap().kept;
    assert_eq!(main_file(Path::new(&kept[0])), own);
    assert_eq!(world.state(CLAUDE).await, CopyState::Current);
    assert!(world.places(true).await[0].linked);
}

#[tokio::test]
async fn a_link_does_not_lead_out_of_the_project() {
    use std::os::unix::fs::symlink;
    let world = World::new(&[".claude", ".codex"]).await;
    let outside = world.folder.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    symlink(&outside, world.repo.path.join(".claude")).unwrap();
    let project = Some(world.project.as_str());
    let both = order(&[COMMON, CLAUDE], false);
    let refused = world.workspace.install_skill_pack(project, both);
    assert_eq!(refused.await.unwrap_err().code, "bad_path");
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
    assert!(!world.here(COMMON).exists(), "either all or none");

    // A link to another folder of the project is fine, and is one copy.
    std::fs::remove_file(world.repo.path.join(".claude")).unwrap();
    symlink(".agents", world.repo.path.join(".claude")).unwrap();
    std::fs::create_dir(world.repo.path.join(".agents")).unwrap();
    world.install(true, &[CLAUDE]).await;
    assert_eq!(world.state(COMMON).await, CopyState::Current);
    // Git knows the real place, and only that one.
    let status = world.repo.git(&["status", "--porcelain"]);
    assert_eq!(status.trim(), "?? .claude");

    // Somebody works on the skill itself and linked it. Only the link goes.
    std::fs::remove_file(world.here(COMMON)).unwrap();
    world.install_copy(COMMON).await;
    let linked = world.user(CLAUDE);
    std::fs::create_dir_all(linked.parent().unwrap()).unwrap();
    symlink(world.here(COMMON), &linked).unwrap();
    age(&world.here(COMMON));
    let places = world.places(false).await;
    assert_eq!(places[0].state, CopyState::Edited);
    let removed = world
        .workspace
        .remove_skill_pack(None, vec![CLAUDE.to_owned()]);
    removed.await.unwrap();
    assert!(!linked.exists() && world.here(COMMON).join("SKILL.md").is_file());
}

/// Files that Git does not see are missing in a new worktree.
#[tokio::test]
async fn a_task_with_its_own_folder_has_it_too() {
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let mut world = World::new(&[".codex"]).await;
    world.workspace = world.workspace.with_agents(Path::new("/no"), &codex);
    let mut entry = world.workspace.repo(&world.project).unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    world.workspace.update(entry).unwrap();
    world.install(true, &[COMMON]).await;
    let copy = world.source();
    let (workspace, id) = (Arc::new(world.workspace), &world.project);
    let new = NewTask {
        card: None,
        route: None,
        seen_route: None,
        seen_board: None,
        agent: Agent::Codex,
        permission: Permission::Auto,
        tree: true,
        push: false,
        model: None,
        seen_model: None,
        text: "make it".to_owned(),
        check: None,
    };
    let task = workspace.begin_task(id, new).await.unwrap();
    while workspace.task(id, &task.id).unwrap().state != State::Ready {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let tree = task.tree.unwrap().folder;
    let skill = tree.join(COMMON).join(NAME);
    assert!(skill.is_symlink() && skill.join("SKILL.md").is_file());
    let changes = workspace.task_changes(id, &task.id).await.unwrap();
    assert!(!format!("{changes:?}").contains(NAME));
    // The link is not in the way when the folder goes, and leads to a copy
    // that others still need.
    workspace
        .discard_task(id, &task.id, &Default::default())
        .await
        .unwrap();
    assert!(!tree.exists() && copy.join("SKILL.md").is_file());
}
