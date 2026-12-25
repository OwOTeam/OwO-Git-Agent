//! Following agents outside of the program: whose steps are kept, and what the
//! page gets to see of them. No agent is started, and the settings files lie in
//! a temporary folder.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::follow::{Deed, File, Now, Seen, Step};
use owo_git_engine::follow::{Ear, step};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Heard, Workspace};
use serde_json::{Value, json};

struct World {
    home: tempfile::TempDir,
    repo: TestRepo,
    workspace: Workspace,
    id: String,
}

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    i64::try_from(since.unwrap().as_millis()).unwrap()
}

/// The conversations may be read, and one project is followed.
async fn world() -> World {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let mut settings = workspace.settings();
    settings.read_claude = Some(true);
    workspace.save_settings(settings).unwrap();
    let repo = TestRepo::new();
    let id = workspace.add(&repo.path).await.unwrap().id;
    workspace.listen(7).unwrap();
    workspace.follow(&id, true).await.unwrap();
    World {
        home,
        repo,
        workspace,
        id,
    }
}

impl World {
    fn ear(&self) -> Option<Ear> {
        Ear::find(&Home::isolated_in(self.home.path()))
    }

    /// As the program of the hook does it.
    async fn tell(&self, agent: Agent, folder: &Path, event: &str, more: Value) -> Heard {
        let mut message = json!({ "hook_event_name": event, "session_id": "a", "cwd": folder });
        let fields = more.as_object().unwrap().clone();
        message.as_object_mut().unwrap().extend(fields);
        let step = step(agent, message.to_string().as_bytes(), now()).unwrap();
        // On its way it is a text.
        let step: Step = serde_json::from_value(json!(step)).unwrap();
        let key = self.ear().map(|ear| ear.key).unwrap_or_default();
        self.workspace.hear_step(&key, step).await
    }

    async fn asks(&self, agent: Agent, folder: &Path) -> Heard {
        self.tell(agent, folder, "UserPromptSubmit", json!({}))
            .await
    }

    async fn edits(&self, folder: &Path, file: &Path) -> Vec<File> {
        let input = json!({ "file_path": file });
        let more = json!({ "tool_name": "Edit", "tool_use_id": "1", "tool_input": input });
        let heard = self.tell(Agent::Claude, folder, "PreToolUse", more).await;
        assert_eq!(heard, Heard::Kept);
        let done = json!({ "tool_name": "Edit", "tool_use_id": "1" });
        let seen = self.seen();
        self.tell(Agent::Claude, folder, "PostToolUse", done).await;
        match &seen[0].now {
            Now::Does {
                deed: Deed::Edits { files },
            } => files.clone(),
            other => panic!("{other:?}"),
        }
    }

    fn seen(&self) -> Vec<Seen> {
        self.workspace.followed_now(&self.id)
    }
}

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
async fn files_are_named_from_their_work_tree() {
    let world = world().await;
    let main = world.repo.path.canonicalize().unwrap();
    let beside = world.home.path().join("tree");
    world
        .repo
        .git(&["worktree", "add", "-q", "-b", "x", beside.to_str().unwrap()]);
    world.workspace.follow(&world.id, true).await.unwrap();
    let beside = beside.canonicalize().unwrap();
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

#[cfg(unix)]
mod switch {
    use owo_git_engine::follow::HookState;
    use owo_git_engine::workspace::{AgentHook, remove_hooks};

    use super::*;

    const PROGRAM: &str = "/opt/owo-git-agent";

    async fn world_with_agents() -> World {
        let mut world = world().await;
        let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
        let home = Home::isolated_in(world.home.path());
        let workspace = Workspace::open(home).unwrap();
        world.workspace = workspace.with_agents(&agents.join("claude"), &agents.join("codex"));
        world
    }

    impl World {
        async fn hook(&self, agent: Agent) -> AgentHook {
            let view = self.workspace.agent_hooks(Path::new(PROGRAM)).await;
            let mut agents = view.unwrap().agents.into_iter();
            agents.find(|hook| hook.agent == agent).unwrap()
        }

        async fn connect(&self, agent: Agent) -> Result<(), &'static str> {
            let program = Some(Path::new(PROGRAM));
            let done = self.workspace.set_agent_hook(agent, program).await;
            done.map_err(|error| error.code)
        }

        fn write(&self, file: &str, text: &str) {
            let file = self.home.path().join(file);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
    }

    #[tokio::test]
    async fn the_hook_goes_into_the_settings_of_the_agent_and_out_again() {
        let world = world_with_agents().await;
        world.workspace.listen(7).unwrap();
        for (agent, file) in [
            (Agent::Claude, "agents/claude/settings.json"),
            (Agent::Codex, "agents/codex/hooks.json"),
        ] {
            let file = world.home.path().join(file);
            let before = world.hook(agent).await;
            assert_eq!((before.state, &before.file), (HookState::Off, &file));
            assert!(before.installed && before.version.is_some() && before.obstacle.is_none());
            world.connect(agent).await.unwrap();
            assert_eq!(world.hook(agent).await.state, HookState::On);
            // The user has seen exactly this. Neither the key nor the port is in it.
            let text = std::fs::read_to_string(&file).unwrap();
            assert_eq!(text.trim_end(), before.entries);
            assert!(!text.contains(&world.ear().unwrap().key) && !text.contains("127.0.0.1"));
            world.asks(agent, &world.repo.path).await;
            world.workspace.set_agent_hook(agent, None).await.unwrap();
            assert_eq!(std::fs::read_to_string(&file).unwrap(), "{}\n");
            assert!(world.seen().iter().all(|seen| seen.who.agent != agent));
        }
        let view = world
            .workspace
            .agent_hooks(Path::new(PROGRAM))
            .await
            .unwrap();
        let followed: Vec<&str> = view
            .projects
            .iter()
            .map(|project| &project.id[..])
            .collect();
        assert_eq!(followed, [world.id]);
    }

    #[tokio::test]
    async fn nothing_is_written_if_it_cannot_work() {
        let world = world_with_agents().await;
        world.write("version-claude", "2.1.334 (Claude Code)");
        let hook = world.hook(Agent::Claude).await;
        assert_eq!(hook.obstacle, Some("hook_agent_too_old"));
        assert_eq!(
            (hook.version.as_deref(), &hook.oldest[..]),
            (Some("2.1.334"), "2.1.335")
        );
        assert_eq!(
            world.connect(Agent::Claude).await,
            Err("hook_agent_too_old")
        );
        world.write("version-claude", "something else");
        assert_eq!(
            world.connect(Agent::Claude).await,
            Err("hook_agent_too_old")
        );

        let own = "[[hooks.Stop]]\nhooks = []\n";
        world.write("agents/codex/config.toml", own);
        assert_eq!(
            world.hook(Agent::Codex).await.obstacle,
            Some("hooks_elsewhere")
        );
        assert_eq!(world.connect(Agent::Codex).await, Err("hooks_elsewhere"));
        let folder = world.home.path().join("agents");
        assert!(!folder.join("claude/settings.json").exists());
        assert!(!folder.join("codex/hooks.json").exists());

        world.write("agents/claude/settings.json", "{ broken");
        world.write("version-claude", "2.1.335");
        let hook = world.hook(Agent::Claude).await;
        assert_eq!(hook.obstacle, Some("skill_settings_unreadable"));
        assert!(hook.file.ends_with("claude/settings.json"));
    }

    #[tokio::test]
    async fn an_agent_that_is_not_here_cannot_be_connected() {
        let mut world = world_with_agents().await;
        let nowhere = Path::new("/no/agent");
        world.workspace = world.workspace.with_agents(nowhere, nowhere);
        let hook = world.hook(Agent::Claude).await;
        assert_eq!(
            (hook.installed, hook.obstacle),
            (false, Some("agent_not_found"))
        );
        assert_eq!(world.connect(Agent::Claude).await, Err("agent_not_found"));
    }

    #[tokio::test]
    async fn the_removal_of_the_program_takes_both_entries_out() {
        let world = world_with_agents().await;
        let own = "{\n  \"model\": \"opus\"\n}\n";
        world.write("agents/claude/settings.json", own);
        world.connect(Agent::Claude).await.unwrap();
        world.connect(Agent::Codex).await.unwrap();
        let home = Home::isolated_in(world.home.path());
        assert!(remove_hooks(&home).is_empty());
        let read = |file| std::fs::read_to_string(world.home.path().join(file)).unwrap();
        assert_eq!(read("agents/claude/settings.json"), own);
        assert_eq!(read("agents/codex/hooks.json"), "{}\n");
        world.write("agents/codex/hooks.json", "{ broken");
        let left = remove_hooks(&home);
        assert_eq!(left, [world.home.path().join("agents/codex")]);
    }
}
