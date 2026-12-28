//! Which model a task gets, and what happens if the agent does not have it.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::agent_model::{AgentModel, AgentModels};
use owo_git_domain::board::Agent;
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::task::{Permission, State, Step};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTask, Task, Workspace};

struct Fixture {
    workspace: Arc<Workspace>,
    id: String,
    _repo: TestRepo,
    _home: tempfile::TempDir,
}

async fn fixture() -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = workspace.with_agents(&agents.join("claude"), &agents.join("codex"));
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    Fixture {
        workspace: Arc::new(workspace),
        id,
        _repo: repo,
        _home: home,
    }
}

fn chosen(model: &str, effort: &str) -> AgentModel {
    let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
    AgentModel {
        model: some(model),
        effort: some(effort),
    }
}

fn new(agent: Agent, model: Option<AgentModel>, text: &str) -> NewTask {
    NewTask {
        agent,
        permission: Permission::Full,
        tree: false,
        push: false,
        model,
        seen_model: None,
        text: text.to_owned(),
        check: None,
        card: None,
        route: None,
        seen_route: None,
        seen_board: None,
    }
}

impl Fixture {
    async fn done(&self, agent: Agent, model: Option<AgentModel>, text: &str) -> Task {
        let new = new(agent, model, text);
        let task = self.workspace.begin_task(&self.id, new).await.unwrap();
        self.rests(&task.id).await
    }

    /// Changes the model, says something, and waits for the end.
    async fn goes_on_with(&self, task: &str, model: AgentModel) -> Task {
        let changed = self.workspace.change_task_model(&self.id, task, model);
        changed.await.unwrap();
        let said = self.workspace.say_to_task(&self.id, task, "which model");
        said.await.unwrap();
        self.rests(task).await
    }

    async fn rests(&self, task: &str) -> Task {
        for _ in 0..1500 {
            let now = self.workspace.task(&self.id, task).unwrap();
            if !now.state.is_active() {
                return now;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:?}", self.workspace.task(&self.id, task));
    }

    fn set(&self, project: Option<AgentModel>, settings: Option<AgentModel>) {
        let codex = |codex| AgentModels {
            codex,
            claude: None,
        };
        let mut entry = self.workspace.repo(&self.id).unwrap();
        entry.agent_models = codex(project);
        self.workspace.update(entry).unwrap();
        let mut all = self.workspace.settings();
        all.agent_models = codex(settings);
        self.workspace.save_settings(all).unwrap();
    }
}

fn problem(task: &Task) -> Option<(&str, &str)> {
    task.steps.iter().rev().find_map(|step| match step {
        Step::Problem { code, detail } => Some((code.as_str(), detail.as_str())),
        _ => None,
    })
}

#[tokio::test]
async fn the_nearest_level_decides_and_the_task_keeps_it() {
    let all = fixture().await;
    let codex = async |model| all.done(Agent::Codex, model, "make it").await;
    let own = codex(None).await;
    assert_eq!((own.model, own.effort), (None, None));
    // The agent says what it works with.
    assert_eq!(own.works, Some(chosen("test", "")));

    all.set(None, Some(chosen("gpt-5.5", "high")));
    let task = codex(None).await;
    assert_eq!(task.works, Some(chosen("gpt-5.5", "high")));
    // The project comes first, also about the level.
    all.set(
        Some(chosen("gpt-5.5-mini", "")),
        Some(chosen("gpt-5.5", "high")),
    );
    assert_eq!(codex(None).await.works, Some(chosen("gpt-5.5-mini", "")));
    // And this one task before both, even if it leaves it to the agent.
    let asked = codex(Some(AgentModel::default())).await;
    assert_eq!(asked.works, Some(chosen("test", "")));

    // Settings that change later do not change a task.
    all.set(None, None);
    let said = all.workspace.say_to_task(&all.id, &task.id, "again").await;
    said.unwrap();
    let later = all.rests(&task.id).await;
    assert_eq!(later.works, Some(chosen("gpt-5.5", "high")));
    // Only the user does.
    let later = all
        .goes_on_with(&task.id, chosen("gpt-5.5-mini", "low"))
        .await;
    assert_eq!(later.works, Some(chosen("gpt-5.5-mini", "low")));
}

#[tokio::test]
async fn going_back_to_what_the_agent_takes_really_changes_the_model() {
    let all = fixture().await;
    let dear = Some(chosen("gpt-5.5-mini", "high"));
    let task = all.done(Agent::Codex, dear, "make it").await;
    // Without a word, Codex would keep both of the conversation.
    let own = all.goes_on_with(&task.id, AgentModel::default()).await;
    assert_eq!(own.works, Some(chosen("gpt-5.5", "medium")));
    assert_eq!(
        (own.model, own.effort),
        (Some("gpt-5.5".into()), Some("medium".into()))
    );
    // The same for the level alone.
    all.goes_on_with(&task.id, chosen("gpt-5.5", "high")).await;
    let usual = all.goes_on_with(&task.id, chosen("gpt-5.5", "")).await;
    assert_eq!(usual.works, Some(chosen("gpt-5.5", "medium")));
    // Nobody knows the usual level of a name that is not in the list.
    let typed = chosen("typed", "");
    let refused = all.workspace.change_task_model(&all.id, &task.id, typed);
    assert_eq!(refused.await.unwrap_err().code, "agent_default_unknown");
    let same = all.workspace.task(&all.id, &task.id).unwrap();
    assert_eq!(same.model.as_deref(), Some("gpt-5.5"));

    let dear = Some(chosen("haiku", "max"));
    let task = all.done(Agent::Claude, dear, "which model").await;
    assert_eq!(task.works, Some(chosen("claude-haiku-5-5", "")));
    let own = all.goes_on_with(&task.id, AgentModel::default()).await;
    // The computer that runs this can have settings of its own.
    let offers = all.workspace.agent_offers(Agent::Claude, &all.id, false);
    let usual = offers.await.unwrap().own.model.unwrap();
    assert_eq!(own.model.as_ref(), Some(&usual));
    let is_kept = own.works == Some(chosen("claude-haiku-5-5", ""));
    assert_eq!(is_kept, usual.contains("haiku"));
}

#[tokio::test]
async fn a_task_does_not_begin_with_another_model_than_the_one_on_screen() {
    let all = fixture().await;
    all.set(None, Some(chosen("gpt-5.5-mini", "")));
    let begin = async |model, seen_model| {
        let new = NewTask {
            seen_model,
            ..new(Agent::Codex, model, "make it")
        };
        all.workspace.begin_task(&all.id, new).await
    };
    let seen = Some(chosen("gpt-5.5-mini", ""));
    let task = begin(None, seen.clone()).await.unwrap();
    all.rests(&task.id).await;
    // Another window decides something else.
    all.set(None, Some(chosen("gpt-5.5", "high")));
    let refused = begin(None, seen.clone()).await.unwrap_err();
    assert_eq!(refused.code, "agent_model_changed");
    assert_eq!(refused.detail, "gpt-5.5 · high");
    assert_eq!(all.workspace.tasks(&all.id).unwrap().len(), 1);
    // What was chosen for this task is what the user wants.
    let task = begin(Some(chosen("gpt-5.5-mini", "")), seen).await.unwrap();
    all.rests(&task.id).await;
    // Nothing was decided any more, so the agent takes its own.
    all.set(None, None);
    let refused = begin(None, Some(chosen("gpt-5.5", "high"))).await;
    assert_eq!(refused.unwrap_err().detail, "");
    let task = begin(None, Some(AgentModel::default())).await.unwrap();
    all.rests(&task.id).await;
}

#[tokio::test]
async fn claude_code_gets_both() {
    let all = fixture().await;
    let model = Some(chosen(" haiku ", "xhigh"));
    let task = all.done(Agent::Claude, model, "which model").await;
    let said = task.steps.last();
    assert!(
        matches!(said, Some(Step::Agent { text }) if text == "haiku xhigh"),
        "{said:?}"
    );
    assert_eq!(task.works, Some(chosen("claude-haiku-5-5", "")));
}

#[tokio::test]
async fn stops_if_the_agent_does_not_have_the_model() {
    let all = fixture().await;
    for agent in [Agent::Claude, Agent::Codex] {
        let model = Some(chosen("no-such-model", ""));
        let task = all.done(agent, model, "make it").await;
        assert_eq!(task.state, State::Failed, "{agent:?}");
        assert_eq!(problem(&task).unwrap().0, "agent_model_refused");
    }
    // Claude Code would go on with another one, and only warn.
    let task = all
        .done(Agent::Claude, Some(chosen("fable", "")), "only talk")
        .await;
    assert_eq!(
        problem(&task),
        Some(("agent_model_refused", "fable → claude-sonnet-5-6"))
    );
    let talked = |step: &Step| matches!(step, Step::Agent { .. });
    assert!(!task.steps.iter().any(talked), "{:?}", task.steps);
}

#[tokio::test]
async fn a_name_that_would_be_an_option_goes_nowhere() {
    let all = fixture().await;
    let bad = chosen("--dangerously-skip-permissions", "");
    let begin = async |model: &AgentModel| {
        let new = new(Agent::Claude, Some(model.clone()), "only talk");
        let begun = all.workspace.begin_task(&all.id, new).await;
        begun.unwrap_err().code
    };
    assert_eq!(begin(&bad).await, "agent_model_invalid");
    // Nothing was typed. That is not a wish for the usual one.
    let empty = AgentModel {
        model: Some(String::new()),
        effort: None,
    };
    assert_eq!(begin(&empty).await, "agent_model_invalid");
    let models = AgentModels {
        claude: Some(bad),
        codex: None,
    };
    let mut settings = all.workspace.settings();
    settings.agent_models = models.clone();
    let saved = all.workspace.save_settings(settings);
    assert_eq!(saved.unwrap_err().code, "agent_model_invalid");
    let mut entry = all.workspace.repo(&all.id).unwrap();
    entry.agent_models = models;
    let saved = all.workspace.update(entry);
    assert_eq!(saved.unwrap_err().code, "agent_model_invalid");
}

#[tokio::test]
async fn the_agents_say_what_they_offer() {
    let all = fixture().await;
    let ask = async |agent| all.workspace.agent_offers(agent, &all.id, false).await;
    let codex = ask(Agent::Codex).await.unwrap();
    let names: Vec<_> = codex.models.iter().map(|offer| &offer.model).collect();
    assert_eq!(names, ["gpt-5.5", "gpt-5.5-mini"]);
    assert_eq!(codex.own, chosen("gpt-5.5", "medium"));
    let claude = ask(Agent::Claude).await.unwrap();
    // The computer that runs this can have settings of its own.
    assert!(claude.own.model.is_some());
    assert_eq!(claude.models[0].model, "opus");
    assert_eq!(claude.models[0].means.as_deref(), Some("claude-opus-5-6"));
    assert_eq!(claude.models[0].efforts.len(), 5);

    let home = tempfile::tempdir().unwrap();
    let none = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let none = none.with_agents(Path::new("/no/claude"), Path::new("/no/codex"));
    let missing = none.agent_offers(Agent::Codex, "", false).await.unwrap();
    assert!(!missing.installed && missing.models.is_empty());
    assert_eq!(missing.error, None);
}

#[tokio::test]
async fn the_level_in_the_settings_of_codex_counts_for_every_model() {
    let all = fixture().await;
    let data = all.workspace.home().data.clone();
    let ask = async || {
        let offers = all.workspace.agent_offers(Agent::Codex, "", false).await;
        offers.unwrap()
    };
    assert_eq!(ask().await.effort, None);
    std::fs::write(data.join("level-codex"), "xhigh").unwrap();
    // The answer is remembered, until somebody asks for everything again.
    assert_eq!(ask().await.effort, None);
    all.workspace.plans(true).await.unwrap();
    let offers = ask().await;
    assert_eq!(offers.effort.as_deref(), Some("xhigh"));
    assert_eq!(offers.own, chosen("gpt-5.5", "xhigh"));
}

#[tokio::test]
async fn a_failure_is_not_remembered() {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    // It cannot work, for example because nobody has signed in.
    let program = home.path().join("codex");
    std::os::unix::fs::symlink("/usr/bin/false", &program).unwrap();
    let workspace = workspace.with_agents(Path::new("/no/claude"), &program);
    let ask = async || workspace.agent_offers(Agent::Codex, "", false).await;
    let failed = ask().await.unwrap();
    assert!(failed.installed && failed.models.is_empty());
    assert!(failed.error.is_some());
    // The next moment, it can.
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    std::fs::remove_file(&program).unwrap();
    std::os::unix::fs::symlink(agents.join("codex"), &program).unwrap();
    assert_eq!(ask().await.unwrap().models.len(), 2);
}

#[tokio::test]
async fn no_agent_is_started_in_a_project_that_does_not_allow_it() {
    let all = fixture().await;
    let mut entry = all.workspace.repo(&all.id).unwrap();
    entry.agent_policy = AgentPolicy::Ask;
    all.workspace.update(entry).unwrap();
    let asked = all.workspace.agent_offers(Agent::Codex, &all.id, false);
    assert_eq!(asked.await.unwrap_err().code, "agent_consent_needed");
}
