//! The hook in the settings of an agent: what is written, when it is not, and
//! that all of it goes again. The agents are stand-ins.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;

use common::follow::{World, world};
use owo_git_domain::board::Agent;
use owo_git_engine::follow::HookState;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{AgentHook, Workspace, remove_hooks};

const PROGRAM: &str = "/opt/owo-git-agent";

async fn world_with_agents() -> World {
    let mut world = world().await;
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    let home = Home::isolated_in(world.home.path());
    let workspace = Workspace::open(home).unwrap();
    let workspace = workspace.with_agents(&agents.join("claude"), &agents.join("codex"));
    world.workspace = Arc::new(workspace);
    world
}

impl World {
    async fn hook(&self, agent: Agent) -> AgentHook {
        let agents = self.workspace.hook_setup(Path::new(PROGRAM)).await;
        let mut agents = agents.unwrap().into_iter();
        agents.find(|one| one.hook.agent == agent).unwrap()
    }

    async fn connect(&self, agent: Agent) -> Result<(), &'static str> {
        let program = Some(Path::new(PROGRAM));
        let done = self.workspace.set_agent_hook(agent, program).await;
        done.map_err(|error| error.code)
    }

    /// What is kept about the hooks and the projects.
    fn remembered(&self) -> String {
        let home = Home::isolated_in(self.home.path());
        std::fs::read_to_string(home.config.join("followed.json")).unwrap()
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
        assert_eq!(
            (before.hook.state, &before.hook.file),
            (HookState::Off, &file)
        );
        assert!(before.installed && before.version.is_some() && before.obstacle.is_none());
        world.connect(agent).await.unwrap();
        assert_eq!(world.hook(agent).await.hook.state, HookState::On);
        assert!(world.remembered().contains(file.to_str().unwrap()));
        // The user has seen exactly this. Neither the key nor the port is in it.
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.trim_end(), before.entries);
        assert!(!text.contains(&world.ear().unwrap().key) && !text.contains("127.0.0.1"));
        world.asks(agent, &world.repo.path).await;
        world.workspace.set_agent_hook(agent, None).await.unwrap();
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "{}\n");
        assert!(world.seen().iter().all(|seen| seen.who.agent != agent));
        assert!(!world.remembered().contains(file.to_str().unwrap()));
    }
    let view = world.workspace.agent_hooks(Path::new(PROGRAM)).unwrap();
    let followed: Vec<&str> = view
        .projects
        .iter()
        .map(|project| &project.id[..])
        .collect();
    assert_eq!(followed, [world.id]);
}

#[tokio::test]
async fn the_hook_that_holds_commands_has_a_switch_of_its_own() {
    let world = world_with_agents().await;
    let program = Some(Path::new(PROGRAM));
    let home = Home::isolated_in(world.home.path());
    for (agent, file) in [
        (Agent::Claude, "agents/claude/settings.json"),
        (Agent::Codex, "agents/codex/hooks.json"),
    ] {
        let file = world.home.path().join(file);
        let before = world.hook(agent).await.hold;
        assert_eq!(before.state, HookState::Off);
        world.workspace.set_hold_hook(agent, program).await.unwrap();
        // The user has seen exactly this.
        let alone = std::fs::read_to_string(&file).unwrap();
        assert_eq!(alone.trim_end(), before.entries);
        assert!(alone.contains("agent-hold") && !alone.contains("agent-step"));
        let kept = || std::fs::read_to_string(home.config.join("held.json")).unwrap();
        assert!(kept().contains(file.to_str().unwrap()));
        assert!(!world.remembered().contains(file.to_str().unwrap()));
        let states = async || {
            let hook = world.hook(agent).await;
            (hook.hook.state, hook.hold.state)
        };
        assert_eq!(states().await, (HookState::Off, HookState::On));
        // Neither takes the other one with it.
        world.connect(agent).await.unwrap();
        assert_eq!(states().await, (HookState::On, HookState::On));
        world.workspace.set_agent_hook(agent, None).await.unwrap();
        assert_eq!(states().await, (HookState::Off, HookState::On));
        world.connect(agent).await.unwrap();
        world.workspace.set_hold_hook(agent, None).await.unwrap();
        assert_eq!(states().await, (HookState::On, HookState::Off));
        assert!(!kept().contains(file.to_str().unwrap()));
        world.workspace.set_hold_hook(agent, program).await.unwrap();
    }
    world.workspace.hold(&world.id, true).unwrap();
    let view = world.workspace.agent_hooks(Path::new(PROGRAM)).unwrap();
    assert!(view.holds.iter().all(|hook| hook.state == HookState::On));
    assert_eq!(view.held[0].id, world.id);
    // Both go with the program.
    assert!(remove_hooks(&home).is_empty());
    for file in ["agents/claude/settings.json", "agents/codex/hooks.json"] {
        let text = std::fs::read_to_string(world.home.path().join(file)).unwrap();
        assert!(!text.contains("owo-git-agent"), "{text}");
    }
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
    let hold = world
        .workspace
        .set_hold_hook(Agent::Claude, Some(Path::new(PROGRAM)));
    assert_eq!(hold.await.unwrap_err().code, "hook_agent_too_old");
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
    assert!(hook.hook.file.ends_with("claude/settings.json"));
}

#[tokio::test]
async fn an_agent_is_not_started_again_and_again_for_its_version() {
    let world = world_with_agents().await;
    assert!(world.hook(Agent::Claude).await.obstacle.is_none());
    world.write("version-claude", "2.1.334");
    assert!(world.hook(Agent::Claude).await.obstacle.is_none());
    // Before anything is written, it is asked in any case.
    assert_eq!(
        world.connect(Agent::Claude).await,
        Err("hook_agent_too_old")
    );
    let hook = world.hook(Agent::Claude).await;
    assert_eq!(hook.version.as_deref(), Some("2.1.334"));
}

#[tokio::test]
async fn the_hook_is_found_where_the_settings_were_before() {
    let world = world_with_agents().await;
    world.connect(Agent::Claude).await.unwrap();
    world.connect(Agent::Codex).await.unwrap();
    // The variable that moves the settings is another one by now.
    let place = |folder: &str| world.home.path().join(folder).join("claude");
    std::fs::create_dir(world.home.path().join("former")).unwrap();
    std::fs::rename(place("agents"), place("former")).unwrap();
    let (old, new) = (place("agents"), place("former"));
    let moved = world
        .remembered()
        .replace(old.to_str().unwrap(), new.to_str().unwrap());
    let home = Home::isolated_in(world.home.path());
    std::fs::write(home.config.join("followed.json"), moved).unwrap();
    assert!(remove_hooks(&home).is_empty());
    let read = |file| std::fs::read_to_string(world.home.path().join(file)).unwrap();
    assert_eq!(read("former/claude/settings.json"), "{}\n");
    assert_eq!(read("agents/codex/hooks.json"), "{}\n");
    assert!(!place("agents").exists());
}

#[tokio::test]
async fn an_agent_that_is_not_here_cannot_be_connected() {
    let mut world = world_with_agents().await;
    let nowhere = Path::new("/no/agent");
    let workspace = Arc::into_inner(world.workspace).unwrap();
    world.workspace = Arc::new(workspace.with_agents(nowhere, nowhere));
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
    // Nothing of this program is in there.
    world.write("agents/codex/hooks.json", "{ // broken");
    assert!(remove_hooks(&home).is_empty());
    world.write("agents/codex/hooks.json", "{ // agent-step");
    let left = remove_hooks(&home);
    assert_eq!(left, [world.home.path().join("agents/codex")]);
}
