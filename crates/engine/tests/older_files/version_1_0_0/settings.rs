//! `settings.json`, `projects.json` and the files beside them.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::work::{Agent, Check, Operation};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub interface: Interface,
    pub theme: Theme,
    pub motion: Motion,
    pub language: Option<Language>,
    pub commit_language: Language,
    pub fetch_minutes: u32,
    pub default_provider: Option<String>,
    pub default_agent: Option<Agent>,
    pub agent_models: AgentModels,
    pub rehearse: Rehearsing,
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

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interface {
    #[default]
    Glass,
    Classic,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    System,
    On,
    Off,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "zh-CN")]
    Chinese,
    #[serde(rename = "de")]
    German,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Updates {
    #[default]
    Ask,
    Auto,
    Never,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepoEntry {
    pub id: String,
    pub path: String,
    pub name: String,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub pinned: bool,
    #[serde(default)]
    pub ai_policy: AiPolicy,
    #[serde(default)]
    pub agent_policy: AgentPolicy,
    #[serde(default)]
    pub logo: LogoChoice,
    #[serde(default)]
    pub wiki: Option<String>,
    #[serde(default)]
    pub chat_model: Option<ModelChoice>,
    #[serde(default)]
    pub check: Option<Check>,
    #[serde(default)]
    pub agent_models: AgentModels,
    #[serde(default)]
    pub skill_pack: Option<bool>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LogoChoice {
    #[default]
    Auto,
    Language,
    File {
        path: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelChoice {
    pub provider: String,
    pub model: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiPolicy {
    #[default]
    Ask,
    LocalOnly,
    Allow,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentPolicy {
    #[default]
    Ask,
    Allow,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rehearsing {
    pub on: bool,
    pub without: Vec<Operation>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentModels {
    pub claude: Option<AgentModel>,
    pub codex: Option<AgentModel>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentModel {
    pub model: Option<String>,
    pub effort: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Projects {
    pub repos: Vec<RepoEntry>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MoreSettings {
    pub agent_models: AgentModels,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TerminalSettings {
    pub shell: Option<u64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MoreOfProject {
    pub agent_models: AgentModels,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Sharing {
    pub all: bool,
    pub projects: BTreeSet<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Levels {
    pub all: SharingLevel,
    pub projects: BTreeMap<String, SharingLevel>,
    #[serde(default)]
    pub inherited: BTreeSet<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SharingLevel {
    Each,
    #[default]
    First,
    Read,
    Ask,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Consents {
    pub projects: BTreeSet<String>,
    pub hooks: BTreeSet<PathBuf>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Visits {
    pub paused: bool,
    pub shown: bool,
    pub stopped: Vec<Stopped>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stopped {
    pub project: String,
    pub name: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Star {
    pub has_star: bool,
    pub thanked: bool,
    pub put_away: bool,
}
