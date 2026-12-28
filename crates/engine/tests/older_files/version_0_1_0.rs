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
