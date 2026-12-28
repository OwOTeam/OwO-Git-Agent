//! Agents open files by themselves, so a project allows them separately.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::board::Agent;
use owo_git_domain::model::{AgentPolicy, AiPolicy, RepoEntry};
use owo_git_domain::task::{Permission, State};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, Workspace};
use serde_json::{Value, json};

fn open(home: &Path) -> Arc<Workspace> {
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    Arc::new(workspace.with_agents(Path::new("/no/claude"), &codex))
}

fn new(agent: Agent) -> NewTask {
    NewTask {
        agent,
        permission: Permission::Auto,
        tree: false,
        push: false,
        model: None,
        seen_model: None,
        text: "make it".to_owned(),
        check: None,
        card: None,
        route: None,
        seen_route: None,
        seen_board: None,
    }
}

fn allow(workspace: &Workspace, id: &str, ai: AiPolicy, agents: AgentPolicy) {
    let mut entry = workspace.repo(id).unwrap();
    (entry.ai_policy, entry.agent_policy) = (ai, agents);
    workspace.update(entry).unwrap();
}

#[tokio::test]
async fn a_yes_for_cloud_models_is_none_for_agents() {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path());
    let repo = TestRepo::new();
    let id = workspace.add(&repo.path).await.unwrap().id;
    let refused = async |agent| {
        let error = workspace.begin_task(&id, new(agent)).await.unwrap_err();
        (error.code, error.detail)
    };
    allow(&workspace, &id, AiPolicy::Allow, AgentPolicy::Ask);
    let asks = "agent_consent_needed";
    assert_eq!(refused(Agent::Codex).await, (asks, "Codex".to_owned()));
    let claude = refused(Agent::Claude).await;
    assert_eq!(claude, (asks, "Claude Code".to_owned()));
    assert!(workspace.tasks(&id).unwrap().is_empty());

    // The other way round, the other features go on asking.
    allow(&workspace, &id, AiPolicy::Ask, AgentPolicy::Allow);
    let task = workspace.begin_task(&id, new(Agent::Codex)).await.unwrap();
    while workspace.task(&id, &task.id).unwrap().state != State::Ready {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    // A task that is there already asks as well.
    let say = async || {
        let answer = workspace.say_to_task(&id, &task.id, "go on").await;
        answer.unwrap_err().code
    };
    allow(&workspace, &id, AiPolicy::Allow, AgentPolicy::Ask);
    assert_eq!(say().await, asks);
    allow(&workspace, &id, AiPolicy::LocalOnly, AgentPolicy::Allow);
    assert_eq!(say().await, "ai_local_only");
    assert_eq!(refused(Agent::Codex).await.0, "ai_local_only");
}

/// Files of a version that had one permission for both.
#[tokio::test]
async fn an_older_list_of_projects_has_not_answered_for_agents() {
    let home = tempfile::tempdir().unwrap();
    let repo = TestRepo::new();
    let id = open(home.path()).add(&repo.path).await.unwrap().id;
    allow(&open(home.path()), &id, AiPolicy::Allow, AgentPolicy::Allow);

    let file = find(home.path(), "projects.json").unwrap();
    let mut saved: Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    let entry = saved["content"]["repos"][0].as_object_mut().unwrap();
    assert_eq!(entry.remove("agent_policy"), Some(json!("allow")));
    std::fs::write(&file, saved.to_string()).unwrap();

    let entry: RepoEntry = open(home.path()).repo(&id).unwrap();
    assert_eq!(entry.ai_policy, AiPolicy::Allow);
    assert_eq!(entry.agent_policy, AgentPolicy::Ask);
}

fn find(folder: &Path, name: &str) -> Option<std::path::PathBuf> {
    let entries = std::fs::read_dir(folder).ok()?.flatten();
    entries.map(|entry| entry.path()).find_map(|path| {
        if path.is_dir() {
            find(&path, name)
        } else {
            path.ends_with(name).then_some(path)
        }
    })
}
