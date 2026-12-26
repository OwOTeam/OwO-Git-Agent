//! Following agents outside of the program: whose steps are kept, and what the
//! page gets to see of them. No agent is started, and the settings files lie in
//! a temporary folder.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::TestRepo;
use common::follow::{now, world};
use owo_git_domain::board::Agent;
use owo_git_domain::follow::{File, Now};
use owo_git_domain::time::rfc3339;
use owo_git_engine::follow::{Ear, step};
use owo_git_engine::store::Home;
use owo_git_engine::true_path::true_path;
use owo_git_engine::workspace::{Heard, Workspace};
use serde_json::json;

#[tokio::test]
async fn a_step_becomes_a_state_of_the_project() {
    let world = world().await;
    let folder = &world.repo.path;
    assert_eq!(world.asks(Agent::Claude, folder).await, Heard::Kept);
    let seen = world.seen();
    assert_eq!(seen.len(), 1);
    assert_eq!((&seen[0].who.talk[..], &seen[0].now), ("a", &Now::Thinks));
    assert_eq!(
        world
            .tell(Agent::Claude, folder, "SessionEnd", json!({}))
            .await,
        Heard::Kept
    );
    assert!(world.seen().is_empty());
}

#[tokio::test]
async fn only_what_the_user_wants_is_kept() {
    let world = world().await;
    let folder = &world.repo.path;
    // Its conversations may not be read.
    assert_eq!(world.asks(Agent::Codex, folder).await, Heard::Dropped);
    // Another project, and a folder that is none.
    let other = TestRepo::new();
    world.workspace.add(&other.path).await.unwrap();
    assert_eq!(world.asks(Agent::Claude, &other.path).await, Heard::Dropped);
    assert_eq!(
        world.asks(Agent::Claude, world.home.path()).await,
        Heard::Dropped
    );
    // A project inside of the followed one has a consent of its own, from the
    // moment it is one.
    let inner = TestRepo::at(folder.join("inner"));
    std::fs::create_dir(&inner.path).unwrap();
    inner.git(&["init", "-q"]);
    assert_eq!(world.asks(Agent::Claude, &inner.path).await, Heard::Kept);
    world
        .tell(Agent::Claude, &inner.path, "SessionEnd", json!({}))
        .await;
    let id = world.workspace.add(&inner.path).await.unwrap().id;
    assert_ne!(id, world.id);
    assert_eq!(world.asks(Agent::Claude, &inner.path).await, Heard::Dropped);
    world.workspace.follow(&id, true).await.unwrap();
    assert_eq!(world.asks(Agent::Claude, &inner.path).await, Heard::Kept);
    assert!(world.seen().is_empty());
}

#[tokio::test]
async fn a_stranger_is_not_heard() {
    let world = world().await;
    let message = json!({ "hook_event_name": "Stop", "session_id": "a", "cwd": world.repo.path });
    let step = step(Agent::Claude, message.to_string().as_bytes(), now()).unwrap();
    let heard = async |key: &str| world.workspace.hear_step(key, step.clone()).await;
    assert_eq!(heard("").await, Heard::Stranger);
    assert_eq!(heard(&"0".repeat(64)).await, Heard::Stranger);
    let key = world.ear().unwrap().key;
    assert_eq!(heard(&key).await, Heard::Kept);
    world.workspace.stop_listening();
    assert!(world.ear().is_none());
    assert_eq!(heard(&key).await, Heard::Stranger);
}

#[tokio::test]
async fn nobody_listens_before_the_user_wants_it() {
    let home = tempfile::tempdir().unwrap();
    let place = Home::isolated_in(home.path());
    let open = || Workspace::open(place.clone()).unwrap();
    let workspace = open();
    let repo = TestRepo::new();
    let id = workspace.add(&repo.path).await.unwrap().id;
    workspace.listen(7).unwrap();
    assert!(!workspace.is_followed(&id));
    assert!(Ear::find(&place).is_none());
    workspace.follow(&id, true).await.unwrap();
    let key = Ear::find(&place).unwrap().key;
    // It is kept, and the key is not.
    let again = open();
    again.listen(8).unwrap();
    assert!(again.is_followed(&id));
    let ear = Ear::find(&place).unwrap();
    assert!(ear.port == 8 && ear.key != key);
    // Taking the project off the list ends it as well.
    again.remove(&id).unwrap();
    assert!(Ear::find(&place).is_none());
    again.add(&repo.path).await.unwrap();
    assert!(!again.is_followed(&id));
}

#[tokio::test]
async fn a_work_tree_has_no_consent_of_its_own() {
    let world = world().await;
    let own = &world.workspace;
    own.follow(&world.id, false).await.unwrap();
    let tree = world.home.path().join("tree");
    let place = tree.to_str().unwrap();
    world.repo.git(&["worktree", "add", "-q", "-b", "x", place]);
    let trees = own.trees(&world.id).await.unwrap();
    let there = trees.iter().find(|tree| !tree.main).unwrap().id.clone();
    assert_ne!(there, world.id);

    own.follow(&there, true).await.unwrap();
    assert!(own.is_followed(&world.id) && !own.is_followed(&there));
    let view = own.desks(&there, &rfc3339(0)).await.unwrap();
    assert_eq!((view.followed, &view.project), (true, &world.id));
    let hooks = own.agent_hooks(Path::new("/x")).unwrap();
    assert_eq!(hooks.projects.len(), 1);
    // A question is answered from there as well.
    let plan = json!({ "tool_name": "ExitPlanMode", "tool_use_id": "1", "tool_input": {} });
    world.tell(Agent::Claude, &tree, "PreToolUse", plan).await;
    let since = world.seen()[0].since;
    assert!(own.was_answered(&there, Agent::Claude, "a", since).unwrap());

    own.follow(&there, false).await.unwrap();
    assert!(!own.is_followed(&world.id) && world.ear().is_none());
}

#[tokio::test]
async fn a_consent_that_nobody_can_see_goes() {
    let world = world().await;
    let home = Home::isolated_in(world.home.path());
    let file = home.config.join("followed.json");
    let with = |projects: &[&str]| {
        let rules = json!({ "schema_version": 1, "content": { "projects": projects } });
        std::fs::write(&file, rules.to_string()).unwrap();
        let workspace = Workspace::open(home.clone()).unwrap();
        workspace.listen(8).unwrap();
        workspace
    };
    world.workspace.stop_listening();
    assert!(!with(&["gone"]).is_followed("gone"));
    assert!(world.ear().is_none());
    assert!(with(&["gone", &world.id]).is_followed(&world.id));
    assert!(world.ear().is_some());
    assert!(!std::fs::read_to_string(&file).unwrap().contains("gone"));
}

#[tokio::test]
async fn a_work_tree_inside_of_another_project_belongs_to_its_own() {
    let world = world().await;
    let other = TestRepo::new();
    other.write("a.txt", "a");
    other.commit("feat: start");
    let id = world.workspace.add(&other.path).await.unwrap().id;
    let nested = world.repo.path.join("nested");
    other.git(&["worktree", "add", "-q", nested.to_str().unwrap()]);
    // Nobody follows the other one.
    assert_eq!(world.asks(Agent::Claude, &nested).await, Heard::Dropped);
    assert!(world.seen().is_empty());
    world.workspace.follow(&id, true).await.unwrap();
    assert_eq!(world.asks(Agent::Claude, &nested).await, Heard::Kept);
    assert!(world.seen().is_empty());
    assert_eq!(world.workspace.followed_now(&id).len(), 1);
}

#[tokio::test]
async fn files_are_named_from_their_work_tree() {
    let world = world().await;
    let main = true_path(&world.repo.path).unwrap();
    let beside = world.home.path().join("tree");
    world
        .repo
        .git(&["worktree", "add", "-q", "-b", "x", beside.to_str().unwrap()]);
    world.workspace.follow(&world.id, true).await.unwrap();
    let beside = true_path(&beside).unwrap();
    let named = |folder: &Path, path: &str| {
        vec![File {
            folder: Some(folder.to_string_lossy().into_owned()),
            path: path.to_owned(),
        }]
    };
    // The file and its folder need not be there yet.
    let edits = async |file: &Path| world.edits(&beside, file).await;
    assert_eq!(
        edits(&beside.join("new.rs")).await,
        named(&beside, "new.rs")
    );
    assert_eq!(
        edits(&main.join("src/a.rs")).await,
        named(&main, "src/a.rs")
    );
    let seen = world.seen();
    assert_eq!(seen[0].folder, beside.to_string_lossy());
    // Where another file lies stays unknown.
    let name = File {
        folder: None,
        path: "notes.txt".to_owned(),
    };
    assert_eq!(edits(Path::new("/private/diary/notes.txt")).await, [name]);
}

#[tokio::test]
async fn ending_it_forgets_what_was_heard() {
    let world = world().await;
    assert_eq!(
        world.asks(Agent::Claude, &world.repo.path).await,
        Heard::Kept
    );
    world.workspace.follow(&world.id, false).await.unwrap();
    assert!(world.seen().is_empty());
    assert!(world.ear().is_none());
    assert_eq!(
        world.asks(Agent::Claude, &world.repo.path).await,
        Heard::Stranger
    );
}
