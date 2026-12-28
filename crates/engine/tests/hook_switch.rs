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

#[tokio::test]
async fn one_hook_checks_the_reserve_even_when_no_project_holds_git() {
    use owo_git_engine::hold::Gate;
    use owo_git_engine::store::read_json;
    use owo_git_engine::workspace::{PlanChange, Program};
    use serde_json::Value;

    let world = world_with_agents().await;
    let service = &world.workspace;
    let home = service.home();
    let file = home.data.join("reserve-gate.json");
    let program = std::env::current_exe().unwrap();
    let connect = async |agent| service.set_hold_hook(agent, Some(&program)).await.unwrap();
    let signs = || read_json::<Value>(&file).unwrap().unwrap();
    let change = async |agent, change| service.change_plan(agent, &change).await.unwrap();
    let keep = |percent| PlanChange {
        keep_week: Some(percent),
        ..PlanChange::default()
    };
    service.open_gate(7).unwrap();
    service.plans(true).await.unwrap();
    connect(Agent::Codex).await;
    connect(Agent::Claude).await;
    assert!(!file.exists() && Gate::find(home).is_none());
    // The stand-in for Codex has 15% left this week.
    change(Program::Codex, keep(20)).await;
    let codex = signs();
    assert!(codex.get("claude").is_none());
    let gate: Gate = serde_json::from_value(codex["codex"]["gate"].clone()).unwrap();
    assert!(Gate::find(home).is_none());
    let proof = service.prove(&gate.key).unwrap();
    assert!(proof.proof == gate.answer);
    let reason = proof.reason.unwrap();
    for word in [
        "Codex",
        "week",
        "20%",
        "15%",
        "2100-01-01",
        "save",
        "commit",
        "subagents",
    ] {
        assert!(reason.contains(word), "{reason}");
    }
    assert!(service.prove(&gate.answer).is_err());
    // A project switch changes only the Git gate.
    service.hold(&world.id, true).unwrap();
    let git = Gate::find(home).unwrap();
    assert!(service.prove(&git.key).unwrap().reason.is_none());
    assert!(signs() == codex);
    let stop = |on| PlanChange {
        stop_at_reserve: Some(on),
        ..PlanChange::default()
    };
    change(Program::Codex, stop(false)).await;
    assert!(!file.exists() && service.prove(&gate.key).is_err());
    assert!(Gate::find(home).is_some());
    change(Program::Codex, stop(true)).await;
    let again = signs();
    service.hold(&world.id, false).unwrap();
    assert!(Gate::find(home).is_none() && signs() == again);
    // Two agents can reach the line together and leave it separately.
    change(Program::Claude, keep(13)).await;
    let both = signs();
    assert!(both["codex"] == again["codex"] && both["claude"].is_object());
    let entry = home.data.join("agents/claude/settings.json");
    let text = std::fs::read_to_string(&entry).unwrap();
    connect(Agent::Claude).await;
    assert_eq!(std::fs::read_to_string(&entry).unwrap(), text);
    assert!(signs() == both);
    service.set_hold_hook(Agent::Claude, None).await.unwrap();
    // Codex can still run Claude Code from its command line.
    assert!(signs() == both);
    change(Program::Codex, keep(0)).await;
    let claude = signs();
    assert!(claude.get("codex").is_none() && claude["claude"] == both["claude"]);
    let key = claude["claude"]["gate"]["key"].as_str().unwrap();
    assert!(
        service
            .prove(key)
            .unwrap()
            .reason
            .unwrap()
            .contains("Claude Code")
    );
    service.set_hold_hook(Agent::Codex, None).await.unwrap();
    assert!(!file.exists() && service.prove(key).is_err());
    connect(Agent::Claude).await;
    assert!(file.exists() && Gate::find(home).is_none());
    service.close_gate();
    assert!(!file.exists());
    assert!(remove_hooks(home).is_empty());
    assert!(
        !std::fs::read_to_string(entry)
            .unwrap()
            .contains("agent-hold")
    );
}
