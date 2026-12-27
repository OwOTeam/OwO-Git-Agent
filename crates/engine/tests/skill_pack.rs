//! The skill that comes with the program, in a temporary home folder.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::pack::*;
use owo_git_domain::skill_pack::CopyState;

#[tokio::test]
async fn agents_that_read_the_same_folder_share_one_link() {
    let world = World::new(&[".claude", ".codex", ".cursor", ".gemini/settings.json"]).await;
    let places = world.places(true).await;
    let found: Vec<_> = places
        .iter()
        .map(|place| (place.folder, place.agents.clone(), place.state))
        .collect();
    let others = vec!["Codex", "Gemini CLI", "Cursor"];
    assert_eq!(
        found,
        [
            (CLAUDE, vec!["Claude Code"], CopyState::Missing),
            (COMMON, others, CopyState::Missing)
        ]
    );

    world.install(true, &[CLAUDE, COMMON]).await;
    for folder in [CLAUDE, COMMON] {
        assert_eq!(world.state(folder).await, CopyState::Current);
        assert!(world.here(folder).join("references/board.md").is_file());
        assert!(world.here(folder).join("references/quota.md").is_file());
        assert!(!main_file(&world.here(folder)).contains("checksum: none"));
    }
    // The page with all skills shows it like any other.
    let list = world.workspace.skills(Some(&world.project)).await.unwrap();
    let mut skills = list.skills.iter();
    let skill = skills.find(|skill| skill.folder == NAME).unwrap();
    assert_eq!(skill.info.author.as_deref(), Some("OwOTeam"));
    assert_eq!(
        skill.info.version.as_deref(),
        Some(env!("CARGO_PKG_VERSION"))
    );
}

#[tokio::test]
async fn antigravity_shares_the_common_pack_link_only_globally() {
    let world = World::new(&[".gemini/config"]).await;
    assert!(world.places(true).await.is_empty());
    let places = world.places(false).await;
    let found: Vec<_> = places
        .iter()
        .map(|place| (place.folder, place.agents.clone(), place.state))
        .collect();
    assert_eq!(found, [(COMMON, vec!["Antigravity"], CopyState::Missing)]);
}

#[tokio::test]
async fn project_pack_and_outside_links_skip_antigravity() {
    let world = World::new(&[".codex", ".gemini/config"]).await;
    let project: Vec<_> = world
        .places(true)
        .await
        .into_iter()
        .map(|place| (place.folder, place.agents))
        .collect();
    assert_eq!(project, [(COMMON, vec!["Codex"])]);
    let global: Vec<_> = world
        .places(false)
        .await
        .into_iter()
        .map(|place| (place.folder, place.agents))
        .collect();
    assert_eq!(global, [(COMMON, vec!["Codex", "Antigravity"])]);

    world.install(true, &[COMMON]).await;
    let local = world.repo.path.join(COMMON).join("local-note");
    std::fs::create_dir_all(&local).unwrap();
    std::fs::write(
        local.join("SKILL.md"),
        "---\nname: local-note\ndescription: In project.\n---\n",
    )
    .unwrap();

    let list = world.workspace.skills(Some(&world.project)).await.unwrap();
    let seen = |agent: &str, folder: &str| {
        list.skills
            .iter()
            .any(|skill| skill.agent == agent && skill.folder == folder)
    };
    assert!(seen("codex", NAME));
    assert!(!seen("antigravity", NAME));
    assert!(seen("codex", "local-note"));
    assert!(seen("antigravity", "local-note"));
}

#[tokio::test]
async fn asks_once_for_each_project() {
    let world = World::new(&[".claude"]).await;
    assert!(world.asks().await);
    // Closing the question is no answer.
    assert!(world.asks().await);

    let mut entry = world.workspace.repo(&world.project).unwrap();
    entry.skill_pack = Some(false);
    world.workspace.update(entry.clone()).unwrap();
    assert!(!world.asks().await);

    entry.skill_pack = None;
    world.workspace.update(entry).unwrap();
    world.install(false, &[CLAUDE]).await;
    assert!(!world.asks().await, "it is there for all projects");
    let folders = vec![CLAUDE.to_owned()];
    world
        .workspace
        .remove_skill_pack(None, folders)
        .await
        .unwrap();
    assert!(world.asks().await);

    let mut settings = world.workspace.settings();
    settings.offer_skill_pack = false;
    world.workspace.save_settings(settings).unwrap();
    assert!(!world.asks().await);

    // Without an agent there is nobody to ask for.
    assert!(!World::new(&[]).await.asks().await);
}

#[tokio::test]
async fn copies_follow_the_version_of_the_program() {
    let world = World::new(&[".claude"]).await;
    world.install_copy(CLAUDE).await;
    let places = world.places(true).await;
    assert_eq!(
        (places[0].state, places[0].linked),
        (CopyState::Current, false)
    );
    age(&world.here(CLAUDE));
    assert_eq!(world.state(CLAUDE).await, CopyState::Older);
    assert!(world.updated().await);
    assert_eq!(world.state(CLAUDE).await, CopyState::Current);
    assert!(!main_file(&world.here(CLAUDE)).contains("An old line."));
    // Somebody committed it as files, so it does not become a link.
    assert!(!world.here(CLAUDE).is_symlink());
    assert!(!world.updated().await);
}

#[tokio::test]
async fn a_copy_of_somebody_else_is_left_alone() {
    let world = World::new(&[".claude"]).await;
    world.install_copy(CLAUDE).await;
    age(&world.here(CLAUDE));
    // As if the project had been cloned with it.
    let mut entry = world.workspace.repo(&world.project).unwrap();
    entry.skill_pack = None;
    world.workspace.update(entry).unwrap();
    let check = world.workspace.check_skill_pack(&world.project);
    let check = check.await.unwrap();
    assert!(!check.ask && !check.updated);
    assert_eq!(world.state(CLAUDE).await, CopyState::Older);
    // Whoever asks for it gets the new one.
    world.install(true, &[CLAUDE]).await;
    assert_eq!(world.state(CLAUDE).await, CopyState::Current);
}

#[tokio::test]
async fn waits_until_a_merge_is_finished() {
    let world = World::new(&[".claude"]).await;
    world.install_copy(CLAUDE).await;
    age(&world.here(CLAUDE));
    let head = world.repo.git(&["rev-parse", "HEAD"]);
    let mark = world.repo.path.join(".git/MERGE_HEAD");
    std::fs::write(&mark, format!("{}\n", head.trim())).unwrap();
    assert!(!world.updated().await);
    std::fs::remove_file(mark).unwrap();
    assert!(world.updated().await);
}

#[tokio::test]
async fn what_the_user_wrote_is_never_lost() {
    let world = World::new(&[".claude"]).await;
    world.install_copy(CLAUDE).await;
    age(&world.here(CLAUDE));
    let own = main_file(&world.here(CLAUDE)) + "My own rule.\n";
    std::fs::write(world.here(CLAUDE).join("SKILL.md"), &own).unwrap();
    assert_eq!(world.state(CLAUDE).await, CopyState::Edited);

    assert!(!world.updated().await);
    let project = Some(world.project.as_str());
    let refused = world
        .workspace
        .install_skill_pack(project, order(&[CLAUDE], false));
    assert_eq!(refused.await.unwrap_err().code, "skill_exists");
    assert_eq!(main_file(&world.here(CLAUDE)), own);

    let done = world
        .workspace
        .install_skill_pack(project, order(&[CLAUDE], true));
    let kept = done.await.unwrap().kept;
    assert_eq!(main_file(Path::new(&kept[0])), own);
    assert_eq!(world.state(CLAUDE).await, CopyState::Current);

    // As a link, the files would be missing in the next commit.
    assert!(!world.here(CLAUDE).is_symlink());

    std::fs::write(world.here(CLAUDE).join("SKILL.md"), &own).unwrap();
    let removed = world
        .workspace
        .remove_skill_pack(project, vec![CLAUDE.to_owned()]);
    let kept = removed.await.unwrap().kept;
    assert_eq!(main_file(Path::new(&kept[0])), own);
    assert_eq!(world.state(CLAUDE).await, CopyState::Missing);
}

#[tokio::test]
async fn taking_it_away_leaves_no_trace_and_everything_else() {
    let world = World::new(&[".claude", ".codex"]).await;
    let other = world.repo.path.join(CLAUDE).join("mine/SKILL.md");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::write(&other, "mine").unwrap();
    world.install(true, &[CLAUDE, COMMON]).await;
    let folders = vec![CLAUDE.to_owned(), COMMON.to_owned()];
    let done = world
        .workspace
        .remove_skill_pack(Some(&world.project), folders);
    assert!(done.await.unwrap().kept.is_empty());
    assert!(other.is_file());
    assert!(!world.here(CLAUDE).exists());
    assert!(!world.repo.path.join(".agents").exists());
    let entry = world.workspace.repo(&world.project).unwrap();
    assert_eq!(entry.skill_pack, Some(false));
}

#[tokio::test]
async fn only_folders_that_were_offered() {
    let world = World::new(&[".claude"]).await;
    for folder in ["../outside", ".git/hooks", COMMON, ""] {
        let done = world
            .workspace
            .install_skill_pack(Some(&world.project), order(&[folder], false));
        assert_eq!(done.await.unwrap_err().code, "bad_request", "{folder}");
    }
}
