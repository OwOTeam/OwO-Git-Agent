//! Version 0.1.0 refuses a file with anything it does not know, and somebody
//! can go back to it. So its files stay as they were, and what is new goes into
//! second files, which it never opens. See ADR-0033 and ADR-0059.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use owo_git_domain::agent_model::{AgentModel, AgentModels};
use owo_git_domain::model::{RepoEntry, Settings};
use owo_git_domain::plan::{Credits, Plan};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

use super::files::{read_json, write_json};
use crate::error::Result;

/// `settings.json` goes with `settings.more.json`.
pub fn second(first: &Path) -> PathBuf {
    first.with_extension("more.json")
}

/// Writes a second file only if it says something new. It comes before the
/// first one: if the computer goes off in between, nothing is missing.
pub fn write_second<T>(file: &Path, more: &T) -> Result<()>
where
    T: Default + PartialEq + Serialize + DeserializeOwned,
{
    let before: T = read_json(file)?.unwrap_or_default();
    if before == *more {
        return Ok(());
    }
    write_json(file, more)
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct MoreSettings {
    agent_models: AgentModels,
}

pub fn read_settings(file: &Path) -> Result<Settings> {
    let mut settings: Settings = read_json(file)?.unwrap_or_default();
    if let Some(more) = read_json::<MoreSettings>(&second(file))? {
        settings.agent_models = more.agent_models;
    }
    Ok(settings)
}

pub fn write_settings(file: &Path, settings: &Settings) -> Result<()> {
    let mut first = settings.clone();
    let agent_models = std::mem::take(&mut first.agent_models);
    write_second(&second(file), &MoreSettings { agent_models })?;
    write_json(file, &first)
}

// Version 1.0.0 also rejects unknown fields in settings.more.json.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct TerminalSettings {
    shell: Option<u64>,
}

pub(crate) fn read_terminal_shell(file: &Path) -> Result<Option<u64>> {
    let terminal: TerminalSettings =
        read_json(&file.with_extension("terminal.json"))?.unwrap_or_default();
    Ok(terminal.shell)
}

pub(crate) fn write_terminal_shell(file: &Path, shell: Option<u64>) -> Result<()> {
    write_second(
        &file.with_extension("terminal.json"),
        &TerminalSettings { shell },
    )
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct MoreOfProject {
    agent_models: AgentModels,
}

/// Puts back what the second file has about these projects. Those that the old
/// version took off the list are not in `repos`, and are forgotten.
pub fn read_more_of_projects(file: &Path, repos: &mut [RepoEntry]) -> Result<()> {
    let more: BTreeMap<String, MoreOfProject> = read_json(&second(file))?.unwrap_or_default();
    for repo in repos {
        if let Some(own) = more.get(&repo.id) {
            repo.agent_models = own.agent_models.clone();
        }
    }
    Ok(())
}

/// Writes the second file, and returns what belongs into the first one.
pub fn split_projects(file: &Path, repos: &[RepoEntry]) -> Result<Vec<RepoEntry>> {
    let mut first = repos.to_vec();
    let mut more = BTreeMap::new();
    for repo in &mut first {
        let agent_models = std::mem::take(&mut repo.agent_models);
        if !agent_models.is_empty() {
            more.insert(repo.id.clone(), MoreOfProject { agent_models });
        }
    }
    write_second(&second(file), &more)?;
    Ok(first)
}

#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct MoreOfPlan {
    #[serde(skip_serializing_if = "Option::is_none")]
    credits: Option<Credits>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep_session: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    keep_week: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    tier: Option<PlanTier>,
}

const ANTIGRAVITY: &str = "antigravity";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct PlanTier {
    pub asked_at: i64,
    pub name: Option<String>,
    pub session_id: Option<String>,
}

pub(crate) fn read_plans(file: &Path) -> Result<(BTreeMap<String, Plan>, Option<PlanTier>)> {
    let mut plans: BTreeMap<String, Plan> = read_json(file)?.unwrap_or_default();
    let more = read_plan_more(&second(file))?;
    let mut tier = None;
    for (id, own) in more {
        if id == ANTIGRAVITY {
            tier = own.tier;
        }
        let plan = plans.entry(id).or_default();
        plan.credits = own.credits;
        plan.keep_session = own.keep_session;
        plan.keep_week = own.keep_week;
    }
    Ok((plans, tier))
}

pub(crate) fn write_plans(
    file: &Path,
    plans: &BTreeMap<String, Plan>,
    tier: Option<&PlanTier>,
) -> Result<()> {
    let mut first = plans.clone();
    let mut more = BTreeMap::new();
    for (id, plan) in &mut first {
        let own = MoreOfPlan {
            credits: plan.credits.take(),
            keep_session: plan.keep_session.take(),
            keep_week: plan.keep_week.take(),
            tier: None,
        };
        if own != MoreOfPlan::default() {
            more.insert(id.clone(), own);
        }
    }
    if let Some(tier) = tier {
        more.entry(ANTIGRAVITY.to_owned()).or_default().tier = Some(tier.clone());
    }
    write_plan_more(&second(file), &more)?;
    write_json(file, &first)
}

/// Changes only the tier. Quota readings and their reserve settings are
/// independent of this background query.
pub(crate) fn write_plan_tier(file: &Path, tier: Option<&PlanTier>) -> Result<()> {
    let file = second(file);
    let mut more = read_plan_more(&file)?;
    let own = more.entry(ANTIGRAVITY.to_owned()).or_default();
    own.tier = tier.cloned();
    if *own == MoreOfPlan::default() {
        more.remove(ANTIGRAVITY);
    }
    write_plan_more(&file, &more)
}

fn read_plan_more(file: &Path) -> Result<BTreeMap<String, MoreOfPlan>> {
    let more = read_json(file).map_err(|error| crate::EngineError::code(error.code))?;
    Ok(more.unwrap_or_default())
}

fn write_plan_more(file: &Path, more: &BTreeMap<String, MoreOfPlan>) -> Result<()> {
    write_second(file, more).map_err(|error| crate::EngineError::code(error.code))
}

/// What is new about a task. Its file is not beside the first one: the old
/// version takes every file there for a task, and would complain about it each
/// time it looks.
#[derive(Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MoreOfTask {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub effort: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub works: Option<AgentModel>,
}

/// `tasks/<project>/<id>.json` goes with `tasks.more/<project>/<id>.json`.
/// The same layout for chats keeps explanations out of the conversation list.
pub fn second_of_record(first: &Path) -> PathBuf {
    let name = first.file_name().unwrap_or_default();
    let folder = first.parent().unwrap_or(first);
    let project = folder.file_name().unwrap_or_default();
    let all = folder.parent().unwrap_or(folder);
    all.with_extension("more").join(project).join(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_has_its_second_file_elsewhere() {
        let first = Path::new("/data/tasks/project/abc.json");
        let wanted = Path::new("/data/tasks.more/project/abc.json");
        assert_eq!(second_of_record(first), wanted);
        let settings = second(Path::new("/config/settings.json"));
        assert_eq!(settings, Path::new("/config/settings.more.json"));
    }

    #[test]
    fn a_second_file_is_only_written_if_it_says_something_new() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("settings.more.json");
        write_second(&file, &MoreSettings::default()).unwrap();
        assert!(!file.exists());
        let more = MoreSettings {
            agent_models: AgentModels {
                claude: Some(AgentModel::default()),
                codex: None,
            },
        };
        write_second(&file, &more).unwrap();
        let read: Option<MoreSettings> = read_json(&file).unwrap();
        assert_eq!(read, Some(more));
        // Back to nothing is something new.
        write_second(&file, &MoreSettings::default()).unwrap();
        let read: Option<MoreSettings> = read_json(&file).unwrap();
        assert_eq!(read, Some(MoreSettings::default()));
    }

    #[test]
    fn keeps_plan_reserves_only_in_the_second_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("plans.json");
        let mut plans = BTreeMap::new();
        plans.insert("claude".to_owned(), Plan::default());
        write_plans(&file, &plans, None).unwrap();
        assert!(!second(&file).exists());
        let first = std::fs::read_to_string(&file).unwrap();
        assert!(!first.contains("keep_session") && !first.contains("keep_week"));

        let claude = plans.get_mut("claude").unwrap();
        claude.keep_session = Some(0);
        claude.keep_week = Some(15);
        write_plans(&file, &plans, None).unwrap();
        let first = std::fs::read_to_string(&file).unwrap();
        assert!(!first.contains("keep_session") && !first.contains("keep_week"));
        let (read, tier) = read_plans(&file).unwrap();
        assert!(tier.is_none());
        assert_eq!(read["claude"].keep_session, Some(0));
        assert_eq!(read["claude"].keep_week, Some(15));
    }
}
