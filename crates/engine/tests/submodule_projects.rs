//! A submodule on the list of projects: below the one it belongs to, and
//! otherwise a project of its own.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::submodules::{PLACE, World, declare, note, world};
use owo_git_domain::model::{AgentPolicy, AiPolicy, RepoEntry};
use owo_git_engine::workspace::Part;

async fn open(world: &World) -> RepoEntry {
    let opened = world.workspace.open_submodule(&world.id, PLACE).await;
    opened.unwrap()
}

fn part(project: &RepoEntry, parent: &str) -> Part {
    Part {
        project: project.id.clone(),
        parent: parent.to_owned(),
    }
}

#[tokio::test]
async fn an_opened_submodule_is_a_project_with_its_own_permission() {
    let world = world(1).await;
    let early = world.workspace.open_submodule(&world.id, PLACE).await;
    assert_eq!(early.unwrap_err().code, "folder_missing");
    let other = world.workspace.open_submodule(&world.id, "libs").await;
    assert_eq!(other.unwrap_err().code, "git_state_changed");
    assert_eq!(world.workspace.repos().len(), 1);

    world.update().await;
    assert_eq!(world.workspace.parts(), []);
    let mut parent = world.workspace.repo(&world.id).unwrap();
    parent.group = "Shop".to_owned();
    parent.ai_policy = AiPolicy::Allow;
    parent.agent_policy = AgentPolicy::Allow;
    world.workspace.update(parent).unwrap();

    let icons = open(&world).await;
    assert_eq!(icons.name, "图 标");
    assert_eq!(icons.group, "Shop");
    assert_eq!(icons.ai_policy, AiPolicy::Ask);
    assert_eq!(icons.agent_policy, AgentPolicy::Ask);
    assert_eq!(world.workspace.parts(), [part(&icons, &world.id)]);
    // Once more shows the same one.
    assert_eq!(open(&world).await.id, icons.id);
    assert_eq!(world.workspace.repos().len(), 2);

    // It has its own history, and the project does not read its files.
    let own = world.workspace.git(&icons.id).unwrap();
    assert_eq!(own.head().await.as_ref(), Some(&world.commits[1]));
    let git = world.workspace.git(&world.id).unwrap();
    let (files, _) = git.files("", 1000).await.unwrap();
    let inside = format!("{PLACE}/icon.txt");
    assert!(!files.contains(&inside));

    // Off the list, but still on the disk.
    world.workspace.remove(&icons.id).unwrap();
    assert_eq!(world.workspace.parts(), []);
    assert_eq!(world.repo.read(&inside), "version 2\n");
}

#[tokio::test]
async fn only_real_submodules_belong_to_a_project() {
    let world = world(1).await;
    world.update().await;
    // Somebody has just put another repository there.
    let folder = world.repo.path.join("tools");
    world
        .library
        .git(&["clone", "-q", ".", folder.to_str().unwrap()]);
    let tools = world.workspace.add(&folder).await.unwrap();
    assert_eq!(world.workspace.parts(), []);

    // One in a further folder of the project, and one inside of that one.
    let tree = world.repo.path.with_file_name("shop 副本");
    let place = tree.to_str().unwrap();
    world
        .repo
        .git(&["worktree", "add", "-q", "-b", "fix", place]);
    TestRepo::at(&tree).git(&["submodule", "update", "--init", "-q"]);
    let icons = world.workspace.add(&tree.join(PLACE)).await.unwrap();
    assert_eq!(world.workspace.parts(), [part(&icons, &world.id)]);

    let address = world.server.address("lib");
    let inner = TestRepo::at(tree.join(PLACE));
    inner.git(&["submodule", "add", "-q", &address, "deep"]);
    let deep = world.workspace.add(&inner.path.join("deep")).await;
    let deep = deep.unwrap();
    let mut parts = world.workspace.parts();
    parts.sort_by_key(|part| part.project != icons.id);
    assert_eq!(parts, [part(&icons, &world.id), part(&deep, &icons.id)]);
    // Without the one between them, the next one around it counts.
    world.workspace.remove(&icons.id).unwrap();
    assert_eq!(world.workspace.parts(), [part(&deep, &world.id)]);
    world.workspace.remove(&tools.id).unwrap();

    // The folder would take the listed one with it.
    let trees = world.workspace.trees(&world.id).await.unwrap();
    let further = trees.iter().find(|tree| !tree.main).unwrap();
    let refused = world
        .workspace
        .before_removing(&world.id, &further.id)
        .await;
    assert_eq!(refused.unwrap_err().code, "tree_listed");
}

#[tokio::test]
async fn a_submodule_on_the_list_is_not_deleted_from_its_project() {
    let world = world(1).await;
    world.update().await;
    let icons = open(&world).await;
    let look = world.workspace.before_dropping(&world.id, PLACE).await;
    assert_eq!(look.unwrap_err().code, "tree_listed");
    let done = world.workspace.drop_submodule(&world.id, PLACE, None).await;
    assert_eq!(done.unwrap_err().code, "tree_listed");
    assert!(world.repo.path.join(PLACE).join("icon.txt").exists());

    world.workspace.remove(&icons.id).unwrap();
    let look = world.workspace.before_dropping(&world.id, PLACE).await;
    let seen = look.unwrap().seen;
    let done = world
        .workspace
        .drop_submodule(&world.id, PLACE, Some(&seen));
    done.await.unwrap();
    assert!(!world.repo.path.join(PLACE).exists());
}

/// Whatever is committed there is what the project can note next.
#[tokio::test]
async fn work_in_an_opened_submodule_shows_up_in_its_project() {
    let world = world(1).await;
    world.update().await;
    let icons = open(&world).await;
    let own = TestRepo::at(world.repo.path.join(PLACE));
    own.git(&["config", "user.name", "Test"]);
    own.git(&["config", "user.email", "test@example.com"]);
    own.git(&["config", "commit.gpgsign", "false"]);
    own.git(&["switch", "-q", "-c", "mine"]);
    own.write("icon.txt", "mine\n");
    own.git(&["add", "icon.txt"]);
    let commit = world.workspace.commit(&icons.id, "mine", false, &[]).await;
    let commit = commit.unwrap();
    let look = world.look().await;
    assert_eq!(look.open, Some(commit));
    assert_eq!(look.branch.as_deref(), Some("mine"));

    // Two that Git does not know are no reason to fail.
    declare(&world.repo, "gone", "gone", "../gone.git");
    note(&world.repo, "gone", &world.commits[0]);
    assert_eq!(world.workspace.parts().len(), 1);
}

/// Git names the place of the history as its main folder.
#[tokio::test]
async fn new_folders_of_a_submodule_go_next_to_the_submodule() {
    let world = World::downloaded(1).await;
    let part = world.workspace.open_submodule(&world.id, PLACE).await;
    let part = part.unwrap();
    let trees = world.workspace.trees(&part.id).await.unwrap();
    assert_eq!(trees.len(), 1);
    let main = &trees[0];
    assert_eq!((&main.id, &main.path), (&part.id, &part.path));
    assert!(main.main && main.listed && !main.missing && !main.bare);
    let folder = world.workspace.suggest_tree(&part.id, "try").await;
    let folder = std::path::PathBuf::from(folder.unwrap());
    let beside = std::path::Path::new(&part.path).parent();
    assert_eq!(folder.parent(), beside);
    let refused = world.workspace.remove_tree(&part.id, &part.id, None).await;
    assert_eq!(refused.unwrap_err().code, "tree_main");
}
