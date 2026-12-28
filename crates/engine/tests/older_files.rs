//! Version 0.1.0 still reads its files after a newer version has written them.
//! Without that, nobody could go back: the program would not even start. The
//! same for boards is in `board_files.rs`.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

#[path = "older_files/chats.rs"]
mod chats;
mod common;
use owo_git_engine::workspace::SharingLevel::{Ask, First};

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::agent_model::{AgentModel, AgentModels};
use owo_git_domain::board::Agent;
use owo_git_domain::model::{AgentPolicy, Theme};
use owo_git_domain::task::Permission;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Agreed, NewTask, PlanChange, Program, Workspace};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// Version 1.0.0 reads this alongside its settings and also rejects unknown fields here.
#[derive(serde::Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct SettingsMoreV1 {
    agent_models: serde_json::Value,
}

/// The types of version 0.1.0, which refuses what it does not know. They must
/// never follow the current ones. What has a value is only named here if this
/// test needs it: `Value` takes everything.
mod version_0_1_0 {
    use std::path::PathBuf;

    use serde::{Deserialize, Serialize};
    use serde_json::Value;

    macro_rules! words {
        ($name:ident: $($word:ident)*) => {
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
            #[serde(rename_all = "snake_case")]
            pub enum $name { $($word),* }
        };
    }
    words!(Agent: Claude Codex);
    words!(Interface: Glass Classic);
    words!(Theme: System Light Dark);
    words!(Motion: System On Off);
    words!(Updates: Ask Auto Never);
    words!(AiPolicy: Ask LocalOnly Allow);
    words!(AgentPolicy: Ask Allow);
    words!(Permission: Plan Manual Auto Full);
    words!(State: Working Asking Ready Stopped Failed Accepted Discarded);

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct File<T> {
        pub schema_version: u32,
        pub content: T,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Settings {
        pub interface: Interface,
        pub theme: Theme,
        pub motion: Motion,
        pub language: Option<String>,
        pub commit_language: String,
        pub fetch_minutes: u32,
        pub default_provider: Option<String>,
        pub default_agent: Option<Agent>,
        pub rehearse: Value,
        pub confirm_changes: bool,
        pub guide_done: bool,
        pub read_claude: Option<bool>,
        pub read_codex: Option<bool>,
        pub keep_in_tray: Option<bool>,
        pub notify_commits: bool,
        pub notify_ci: bool,
        pub notify_done: bool,
        pub notify_leaks: bool,
        pub check_history: bool,
        pub updates: Updates,
        pub offer_skill_pack: bool,
        pub online_pictures: bool,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Projects {
        pub repos: Vec<RepoEntry>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct RepoEntry {
        pub id: String,
        pub path: String,
        pub name: String,
        pub group: String,
        pub pinned: bool,
        pub ai_policy: AiPolicy,
        pub agent_policy: AgentPolicy,
        pub logo: Value,
        pub wiki: Option<String>,
        pub chat_model: Value,
        pub check: Value,
        pub skill_pack: Option<bool>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Window {
        pub minutes: Option<i64>,
        pub scope: Option<String>,
        pub used: u8,
        pub resets_at: Option<i64>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Plan {
        pub off: bool,
        pub threshold: Option<u8>,
        pub windows: Vec<Window>,
        pub checked_at: i64,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Task {
        pub id: String,
        pub title: String,
        pub agent: Agent,
        pub permission: Permission,
        pub push: bool,
        pub model: Option<String>,
        pub state: State,
        pub created_at: String,
        pub updated_at: String,
        pub tree: Option<Tree>,
        pub beginning: Value,
        pub conversation: Option<String>,
        pub steps: Vec<Value>,
        pub tokens: Value,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pub counted: Option<Value>,
        pub check: Value,
        pub tries: u32,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Tree {
        pub folder: PathBuf,
        pub branch: String,
    }
}
use version_0_1_0 as old;

fn read<T: DeserializeOwned>(file: &Path) -> T {
    let text = std::fs::read_to_string(file).unwrap();
    let read: Result<old::File<T>, _> = serde_json::from_str(&text);
    let file = read.unwrap_or_else(|error| panic!("{}: {error}\n{text}", file.display()));
    assert_eq!(file.schema_version, 1);
    file.content
}

/// As the old version would save it.
fn change<T: DeserializeOwned + Serialize>(file: &Path, change: impl FnOnce(&mut T)) {
    let mut content = read::<T>(file);
    change(&mut content);
    let file_content = old::File {
        schema_version: 1,
        content,
    };
    std::fs::write(file, serde_json::to_vec(&file_content).unwrap()).unwrap();
}

fn chosen(model: &str) -> AgentModel {
    AgentModel {
        model: Some(model.to_owned()),
        effort: Some("high".to_owned()),
    }
}

fn open(home: &Path) -> Arc<Workspace> {
    let agents = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents");
    let usage = r#"{"status":"SUCCESS","command":{"name":"usage","data":{"groups":[{"name":"Gemini Models","buckets":[{"id":"gemini-5h","window":"5h","remaining_fraction":0.9,"reset_time":"2100-01-01T00:00:00Z"}]}]}}}"#;
    std::fs::write(home.join("usage-antigravity"), usage).unwrap();
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    Arc::new(
        workspace
            .with_agents(&agents.join("claude"), &agents.join("codex"))
            .with_antigravity(&agents.join("antigravity")),
    )
}

/// The files of the tasks of a project, all of which the old version reads.
fn tasks(home: &Path, project: &str) -> Vec<PathBuf> {
    let folder = std::fs::read_dir(home.join("tasks").join(project)).unwrap();
    folder.map(|entry| entry.unwrap().path()).collect()
}

#[tokio::test]
async fn somebody_can_go_back_to_the_old_version_and_forth_again() {
    let folder = tempfile::tempdir().unwrap();
    let home = folder.path();
    let workspace = open(home);
    // Everything that is new: models, levels, credits and the Antigravity tier.
    let (repo, other) = (TestRepo::new(), TestRepo::new());
    let mut ids = Vec::new();
    for (repo, model) in [(&repo, "gpt-5.5-mini"), (&other, "gpt-5.5")] {
        let mut entry = workspace.add(&repo.path).await.unwrap();
        entry.agent_policy = AgentPolicy::Allow;
        entry.agent_models.codex = Some(chosen(model));
        ids.push(workspace.update(entry).unwrap().id);
    }
    let mut settings = workspace.settings();
    assert!(workspace.sharing().all == First && workspace.sharing().projects.is_empty());
    workspace.set_sharing(Some(&ids[0]), Some(Ask)).unwrap();
    workspace.set_sharing(None, Some(Ask)).unwrap();
    let sharing: SharingV1 = read(&home.join("settings.sharing.json"));
    assert!(sharing.all && sharing.projects.contains(&ids[0]));
    let shell = workspace.terminal_shells().unwrap().available[0].id;
    workspace.save_terminal_shell(Some(shell)).unwrap();
    settings.agent_models = AgentModels {
        claude: Some(chosen("opus")),
        codex: None,
    };
    workspace.save_settings(settings).unwrap();
    std::fs::write(home.join("credits-codex"), "85").unwrap();
    workspace.plans(true).await.unwrap();
    let keep = PlanChange {
        keep_session: Some(20),
        keep_week: Some(12),
        stop_at_reserve: Some(false),
        ..PlanChange::default()
    };
    workspace.change_plan(Program::Codex, &keep).await.unwrap();
    let agy_keep = PlanChange {
        keep_session: Some(15),
        keep_week: Some(8),
        ..PlanChange::default()
    };
    workspace
        .change_plan(Program::Antigravity, &agy_keep)
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let plans = workspace.plans(false).await.unwrap();
            if plans
                .iter()
                .any(|plan| plan.kind.as_deref() == Some("Google AI Pro"))
            {
                break;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap();
    let new = NewTask {
        agent: Agent::Codex,
        permission: Permission::Full,
        tree: false,
        push: false,
        model: None,
        seen_model: None,
        text: "make it".to_owned(),
        check: None,
        card: None,
        seen_board: None,
    };
    let task = workspace.begin_task(&ids[0], new).await.unwrap().id;
    for _ in 0..1500 {
        if !workspace.task(&ids[0], &task).unwrap().state.is_active() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let done = workspace.task(&ids[0], &task).unwrap();
    assert_eq!(done.effort.as_deref(), Some("high"));
    drop(workspace);

    // The old version reads everything, changes something, and drops a project.
    change(&home.join("settings.json"), |all: &mut old::Settings| {
        all.theme = old::Theme::Dark;
    });
    change(
        &home.join("settings.more.json"),
        |_: &mut SettingsMoreV1| {},
    );
    change(&home.join("projects.json"), |all: &mut old::Projects| {
        all.repos.retain(|repo| repo.id == ids[0]);
        all.repos[0].name = "Renamed".to_owned();
    });
    let plans = home.join("plans.json");
    change(&plans, |all: &mut BTreeMap<String, old::Plan>| {
        assert!(all.contains_key("antigravity"));
        all.get_mut("codex").unwrap().threshold = Some(50);
    });
    let files = tasks(home, &ids[0]);
    assert_eq!(files.len(), 1, "{files:?}");
    change(&files[0], |task: &mut old::Task| {
        assert_eq!(task.model.as_deref(), Some("gpt-5.5-mini"));
        task.title = "Renamed".to_owned();
    });

    // Afterwards, both what it did and what it did not know are there.
    let workspace = open(home);
    let settings = workspace.settings();
    assert_eq!(workspace.sharing().all, Ask);
    assert!(workspace.sharing().projects.contains_key(&ids[0]));
    assert_eq!(settings.theme, Theme::Dark);
    assert_eq!(settings.agent_models.claude, Some(chosen("opus")));
    assert_eq!(workspace.terminal_shells().unwrap().preferred, Some(shell));
    let repos = workspace.repos();
    assert_eq!(repos.len(), 1);
    assert_eq!(repos[0].name, "Renamed");
    assert_eq!(repos[0].agent_models.codex, Some(chosen("gpt-5.5-mini")));
    let views = workspace.plans(false).await.unwrap();
    let codex = views.iter().find(|plan| plan.agent == Program::Codex);
    let codex = codex.unwrap();
    assert_eq!(codex.threshold, 50);
    assert!(!codex.guard.stop_at_reserve);
    assert_eq!((codex.keep_session, codex.keep_week), (20, 12));
    assert_eq!(
        codex.credits.as_ref().unwrap().left.as_deref(),
        Some("1240")
    );
    let agy = views
        .iter()
        .find(|plan| plan.agent == Program::Antigravity)
        .unwrap();
    assert_eq!((agy.keep_session, agy.keep_week), (15, 8));
    assert_eq!(agy.kind.as_deref(), Some("Google AI Pro"));
    assert_eq!(agy.windows.len(), 1);
    assert_eq!(agy.windows[0].scope.as_deref(), Some("Gemini Models"));
    let again = workspace.task(&ids[0], &task).unwrap();
    assert_eq!(again.title, "Renamed");
    assert_eq!((again.effort, again.works), (done.effort, done.works));
    // The project that is gone is forgotten with the next change.
    workspace.update(repos[0].clone()).unwrap();
    let second = std::fs::read_to_string(home.join("projects.more.json")).unwrap();
    assert!(second.contains(&ids[0]) && !second.contains(&ids[1]));
}

#[tokio::test]
async fn a_task_that_is_removed_leaves_nothing_behind() {
    let folder = tempfile::tempdir().unwrap();
    let workspace = open(folder.path());
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    let new = NewTask {
        agent: Agent::Codex,
        permission: Permission::Plan,
        tree: false,
        push: false,
        model: Some(chosen("no-such-model")),
        seen_model: None,
        text: "make it".to_owned(),
        check: None,
        card: None,
        seen_board: None,
    };
    let task = workspace.begin_task(&id, new).await.unwrap().id;
    let second = folder.path().join("tasks.more").join(&id);
    let second = second.join(format!("{task}.json"));
    assert!(second.exists());
    for _ in 0..1500 {
        if !workspace.task(&id, &task).unwrap().state.is_active() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let agreed = Agreed::default();
    let taken_back = workspace.discard_task(&id, &task, &agreed);
    taken_back.await.unwrap();
    workspace.remove_task(&id, &task).unwrap();
    assert!(!second.exists());
}

#[derive(serde::Deserialize)]
#[serde(deny_unknown_fields)]
struct SharingV1 {
    all: bool,
    projects: Vec<String>,
}
