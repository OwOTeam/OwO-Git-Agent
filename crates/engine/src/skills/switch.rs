//! What the settings files of the agents say about skills: on or off.

mod write;

use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value};
use toml_edit::{DocumentMut, Item, Table};

use super::SkillPlace;
use super::agents::{Agent, Switch};
use super::settings_file::{read, unreadable};
use crate::error::Result;
use crate::true_path::real;
pub(super) use write::write;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SkillState {
    pub enabled: bool,
    /// The value in the settings, such as `off` or `user-invocable-only`.
    pub mode: Option<String>,
    /// Where it was turned off: `user` or `project`.
    pub decided_by: Option<SkillPlace>,
    /// Can be changed for all projects, and for this one.
    pub user_switch: bool,
    pub project_switch: bool,
}

/// What the settings of one agent say about all skills.
pub(super) struct Settings {
    switch: Switch,
    readable: bool,
    /// Skill, mode, place. The first match counts.
    entries: Vec<(Target, String, SkillPlace)>,
}

enum Target {
    Name(String),
    Path(PathBuf),
}

/// Where Claude Code keeps the modes.
const OVERRIDES: &str = "skillOverrides";
const OFF: &str = "off";
const ON: &str = "on";

impl Settings {
    pub(super) fn unreadable(agent: &Agent) -> Self {
        Settings {
            switch: agent.switch,
            readable: false,
            entries: Vec::new(),
        }
    }

    pub(super) fn read(agent: &Agent, home: &Path, project: Option<&Path>) -> Result<Self> {
        let mut entries = Vec::new();
        let mut add = |name: &str, mode: &str, place| {
            entries.push((Target::Name(name.to_owned()), mode.to_owned(), place));
        };
        match agent.switch {
            Switch::Overrides {
                user,
                project: shared,
            } => {
                let mut files: Vec<(PathBuf, SkillPlace)> = Vec::new();
                if let Some(project) = project {
                    let own = shared.iter().map(|file| project.join(file));
                    files.extend(own.map(|file| (file, SkillPlace::Project)));
                }
                files.push((home.join(user), SkillPlace::User));
                for (file, place) in files {
                    let content = read_json(&file)?;
                    let overrides = content.get(OVERRIDES).and_then(Value::as_object);
                    for (name, mode) in overrides.into_iter().flatten() {
                        add(name, mode.as_str().unwrap_or_default(), place);
                    }
                }
            }
            Switch::JsonList {
                keys,
                user,
                project: own,
            } => {
                // Both lists count together, so the order does not matter.
                let mut files = vec![(home.join(user), SkillPlace::User)];
                files.extend(project.map(|folder| (folder.join(own), SkillPlace::Project)));
                for (file, place) in files {
                    let content = read_json(&file)?;
                    let list = keys
                        .iter()
                        .try_fold(&Value::Object(content), |value, key| value.get(key))
                        .and_then(Value::as_array)
                        .cloned();
                    for name in list.iter().flatten().filter_map(Value::as_str) {
                        add(name, OFF, place);
                    }
                }
            }
            Switch::CodexConfig { user } => {
                let content = read_toml(&home.join(user))?;
                // The last match counts for Codex, so read from the end.
                for table in codex_tables(&content).into_iter().rev() {
                    let enabled = table.get("enabled").and_then(Item::as_bool);
                    let mode = if enabled == Some(false) { OFF } else { ON };
                    let text = |key| table.get(key).and_then(Item::as_str);
                    let target = match (text("name"), text("path")) {
                        (Some(name), _) => Target::Name(name.to_owned()),
                        (None, Some(path)) => Target::Path(PathBuf::from(path)),
                        _ => continue,
                    };
                    entries.push((target, mode.to_owned(), SkillPlace::User));
                }
            }
            Switch::TomlList { user } => {
                let content = read_toml(&home.join(user))?;
                let list = content
                    .get("skills")
                    .and_then(|table| table.get("disabled"));
                for name in list.and_then(Item::as_array).into_iter().flatten() {
                    add(name.as_str().unwrap_or_default(), OFF, SkillPlace::User);
                }
            }
            Switch::None => {}
        }
        Ok(Settings {
            switch: agent.switch,
            readable: true,
            entries,
        })
    }

    pub(super) fn state(&self, name: &str, path: &Path, place: SkillPlace) -> SkillState {
        let found = self.entries.iter().find(|(target, _, _)| match target {
            Target::Name(known) => known == name,
            Target::Path(known) => same_skill(known, path),
        });
        let off_for_user = self.entries.iter().any(|(target, mode, place)| {
            matches!(target, Target::Name(known) if known == name)
                && mode == OFF
                && *place == SkillPlace::User
        });
        let project_switch = match self.switch {
            Switch::Overrides { .. } => true,
            // The lists add up: a project cannot turn on what the user has
            // turned off everywhere.
            Switch::JsonList { .. } => !off_for_user,
            _ => false,
        };
        SkillState {
            enabled: found.is_none_or(|(_, mode, _)| mode != OFF),
            mode: found.map(|(_, mode, _)| mode.clone()),
            decided_by: found.map(|(_, _, place)| *place),
            // A skill of one project has nothing to turn off elsewhere.
            user_switch: self.readable
                && self.switch != Switch::None
                && (place != SkillPlace::Project || !project_switch),
            project_switch: self.readable && project_switch,
        }
    }
}

/// Codex accepts the folder and the file in it.
fn same_skill(setting: &Path, folder: &Path) -> bool {
    let setting = match setting.file_name() {
        Some(name) if name == "SKILL.md" => setting.parent().unwrap_or(setting),
        _ => setting,
    };
    setting == folder || real(setting) == real(folder)
}

fn codex_tables(content: &DocumentMut) -> Vec<&Table> {
    let config = content
        .get("skills")
        .and_then(|skills| skills.get("config"));
    let tables = config.and_then(Item::as_array_of_tables);
    tables
        .map(|tables| tables.iter().collect())
        .unwrap_or_default()
}

fn read_json(path: &Path) -> Result<Map<String, Value>> {
    json_in(&read(path)?.unwrap_or_default()).ok_or_else(|| unreadable(path))
}

fn json_in(text: &str) -> Option<Map<String, Value>> {
    if text.trim().is_empty() {
        return Some(Map::new());
    }
    serde_json::from_str(text).ok()
}

fn read_toml(path: &Path) -> Result<DocumentMut> {
    let text = read(path)?.unwrap_or_default();
    text.parse().map_err(|_| unreadable(path))
}
