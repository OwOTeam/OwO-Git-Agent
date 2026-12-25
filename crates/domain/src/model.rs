//! Data that is saved to disk or shared by several features.

use serde::{Deserialize, Serialize};

use crate::agent_model::AgentModels;
use crate::board::Agent;
use crate::git_command::Rehearsing;
use crate::task::Check;

/// One project in the sidebar.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RepoEntry {
    pub id: String,
    pub path: String,
    pub name: String,
    /// Heading the project is listed under. Empty means "no group".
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
    /// Folder with the wiki. `None` means it is looked for.
    #[serde(default)]
    pub wiki: Option<String>,
    /// Answers questions about this project. `None` means the usual model.
    #[serde(default)]
    pub chat_model: Option<ModelChoice>,
    /// Runs after a task of an agent.
    #[serde(default)]
    pub check: Option<Check>,
    /// Models of the agents here. Without a decision, that of the settings
    /// counts. Kept in a second file, see ADR-0059.
    #[serde(default, skip_serializing_if = "AgentModels::is_empty")]
    pub agent_models: AgentModels,
    /// Whether the agents get the skill of this program here. `None` until the
    /// user decided. Without a yes, copies in the project are left alone.
    #[serde(default)]
    pub skill_pack: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ModelChoice {
    pub provider: String,
    pub model: String,
}

/// Which picture stands for a project.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum LogoChoice {
    /// Not decided: a single logo is used, and several lead to a question.
    #[default]
    Auto,
    /// No picture of the project; the icon of its language is shown.
    Language,
    /// Path inside the project.
    File { path: String },
}

/// Ollama runs these on its own servers, although the request goes to this
/// computer: `gemma4:cloud`, `gpt-oss:120b-cloud` (docs.ollama.com/cloud,
/// 2026-12-25).
pub fn is_passed_on(model: &str) -> bool {
    let name = model.trim().to_lowercase();
    name.ends_with(":cloud") || name.ends_with("-cloud")
}

/// Whether code of a project may be sent to a cloud model.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiPolicy {
    /// Not decided yet: the interface asks before the first request.
    #[default]
    Ask,
    /// Only models on this computer or a private network may see the code.
    LocalOnly,
    Allow,
}

/// Whether tasks may be given to an agent. Not the same as [`AiPolicy`]: an
/// agent opens files by itself, and nothing is left out or masked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AgentPolicy {
    /// Not decided yet, also in files from before there was this question.
    #[default]
    Ask,
    Allow,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

/// The two interfaces. They share every function and differ in looks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Interface {
    /// Apple style: floating controls over calm content.
    #[default]
    Glass,
    /// OwO style: flat, bordered surfaces.
    Classic,
}

/// Whether the interface moves. "Off" also removes see-through surfaces,
/// because people who choose it often have a slow computer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Motion {
    #[default]
    System,
    On,
    Off,
}

/// What happens when there is a new version of this program.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Updates {
    /// Tell the user, who decides.
    #[default]
    Ask,
    /// Install it while nobody uses the program.
    Auto,
    /// Do not even look.
    Never,
}

/// Interface languages. The names on the wire are BCP 47 tags.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum Language {
    #[default]
    #[serde(rename = "en")]
    English,
    #[serde(rename = "zh-CN")]
    Chinese,
    #[serde(rename = "de")]
    German,
}

impl Language {
    /// Name used when telling a model which language to answer in.
    pub fn english_name(self) -> &'static str {
        match self {
            Language::English => "English",
            Language::Chinese => "Simplified Chinese",
            Language::German => "German",
        }
    }
}

/// User preferences.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    pub interface: Interface,
    pub theme: Theme,
    pub motion: Motion,
    /// `None` follows the browser language.
    pub language: Option<Language>,
    /// Language of generated commit messages. Kept apart from the interface
    /// language because many projects commit in English.
    pub commit_language: Language,
    /// Minutes between background fetches. Zero turns them off.
    pub fetch_minutes: u32,
    /// Provider used for AI features, or `None` until one is set up.
    pub default_provider: Option<String>,
    /// Agent that is offered first for a task.
    pub default_agent: Option<Agent>,
    /// Models of the agents, where a project does not say anything else. Kept
    /// in a second file, see ADR-0059.
    #[serde(skip_serializing_if = "AgentModels::is_empty")]
    pub agent_models: AgentModels,
    /// Shows what an agent will do with Git, and asks before it happens.
    pub rehearse: Rehearsing,
    /// Asks before every action in the view of changes.
    pub confirm_changes: bool,
    /// The guide for the first start was finished or skipped.
    pub guide_done: bool,
    /// Whether conversations of an agent may be read. `None` until the user
    /// decided, and then nothing is read.
    pub read_claude: Option<bool>,
    pub read_codex: Option<bool>,
    /// Closing the desktop window only hides it. `None` until the user decided.
    pub keep_in_tray: Option<bool>,
    /// Messages of the system while nobody looks at the window.
    pub notify_commits: bool,
    pub notify_ci: bool,
    pub notify_done: bool,
    /// Secrets that were pushed, also while somebody looks at the window.
    pub notify_leaks: bool,
    /// Looks for secrets in what is already committed.
    pub check_history: bool,
    /// New versions of this program.
    pub updates: Updates,
    /// Asks in each project whether its agents should get the skill.
    pub offer_skill_pack: bool,
    /// Gets pictures from the internet that a document mentions.
    pub online_pictures: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            interface: Interface::default(),
            theme: Theme::System,
            motion: Motion::System,
            language: None,
            commit_language: Language::English,
            fetch_minutes: 15,
            default_provider: None,
            default_agent: None,
            agent_models: AgentModels::default(),
            rehearse: Rehearsing::default(),
            confirm_changes: true,
            guide_done: false,
            read_claude: None,
            read_codex: None,
            keep_in_tray: None,
            notify_commits: true,
            notify_ci: true,
            notify_done: true,
            notify_leaks: true,
            check_history: true,
            updates: Updates::Ask,
            offer_skill_pack: true,
            online_pictures: false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_the_models_that_ollama_passes_on() {
        for model in ["gemma4:cloud", "gpt-oss:120b-cloud", " GLM:Cloud "] {
            assert!(is_passed_on(model), "{model}");
        }
        for model in ["gemma4", "gpt-oss:20b", "cloud:7b", "icloud", ""] {
            assert!(!is_passed_on(model), "{model}");
        }
    }
}
