//! Turns skills on and off in the settings files of the agents.
//!
//! These files belong to the user. Only the one entry is changed, everything
//! else keeps its order, and a file that cannot be read is left alone.

use std::io::Write;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{Map, Value, json};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, Table, value};

use super::SkillPlace;
use super::agents::{Agent, Switch};
use crate::error::{EngineError, Result};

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
                    let overrides = content.get("skillOverrides").and_then(Value::as_object);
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
    let real = |path: &Path| path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    setting == folder || real(setting) == real(folder)
}

pub(super) fn write(
    agent: &Agent,
    home: &Path,
    project: Option<&Path>,
    name: &str,
    folder: &Path,
    enabled: bool,
) -> Result<()> {
    match (agent.switch, project) {
        (Switch::Overrides { user, .. }, None) => edit_json(&home.join(user), |content| {
            set_override(content, name, (!enabled).then_some(OFF))
        }),
        (
            Switch::Overrides {
                user,
                project: files,
            },
            Some(project),
        ) => {
            // Without an own entry, the other files decide. Only if they turn
            // the skill off does the personal file have to say "on".
            let mut others = vec![project.join(files[1]), home.join(user)];
            let mut inherited = None;
            for file in others.drain(..) {
                let content = read_json(&file)?;
                let mode = content.get("skillOverrides").and_then(|map| map.get(name));
                inherited = inherited.or(mode.and_then(Value::as_str).map(str::to_owned));
            }
            let off_elsewhere = inherited.as_deref() == Some(OFF);
            let mode = match (enabled, off_elsewhere) {
                (true, false) => None,
                (true, true) => Some(ON),
                (false, _) => Some(OFF),
            };
            edit_json(&project.join(files[0]), |content| {
                set_override(content, name, mode)
            })
        }
        (
            Switch::JsonList {
                keys,
                user,
                project: own,
            },
            _,
        ) => {
            let file = match project {
                Some(project) => project.join(own),
                None => home.join(user),
            };
            edit_json(&file, |content| set_listed(content, keys, name, !enabled))
        }
        (Switch::CodexConfig { user }, None) => edit_toml(&home.join(user), |content| {
            set_codex(content, name, folder, enabled)
        }),
        (Switch::TomlList { user }, None) => {
            edit_toml(&home.join(user), |content| set_grok(content, name, enabled))
        }
        (Switch::CodexConfig { .. } | Switch::TomlList { .. } | Switch::None, _) => {
            Err(EngineError::new("skill_no_switch", agent.name))
        }
    }
}

/// `None` if the value has another shape than expected.
fn set_override(content: &mut Map<String, Value>, name: &str, mode: Option<&str>) -> Option<()> {
    let overrides = content
        .entry("skillOverrides")
        .or_insert_with(|| json!({}))
        .as_object_mut()?;
    match mode {
        Some(mode) => overrides.insert(name.to_owned(), json!(mode)),
        None => overrides.shift_remove(name),
    };
    if overrides.is_empty() {
        content.shift_remove("skillOverrides");
    }
    Some(())
}

fn set_listed(
    content: &mut Map<String, Value>,
    keys: &[&str],
    name: &str,
    listed: bool,
) -> Option<()> {
    let (last, parents) = keys.split_last()?;
    let mut place = content;
    for key in parents {
        let next = place.entry(*key).or_insert_with(|| json!({}));
        place = next.as_object_mut()?;
    }
    let list = place.entry(*last).or_insert_with(|| json!([]));
    let list = list.as_array_mut()?;
    list.retain(|known| known.as_str() != Some(name));
    if listed {
        list.push(json!(name));
    }
    Some(())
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

fn set_codex(content: &mut DocumentMut, name: &str, folder: &Path, enabled: bool) -> Option<()> {
    let skills = content.entry("skills").or_insert_with(|| {
        let mut table = Table::new();
        // Otherwise an empty `[skills]` would be written above the list.
        table.set_implicit(true);
        Item::Table(table)
    });
    let config = skills
        .as_table_mut()?
        .entry("config")
        .or_insert_with(|| Item::ArrayOfTables(ArrayOfTables::new()))
        .as_array_of_tables_mut()?;
    config.retain(|table| {
        let text = |key| table.get(key).and_then(Item::as_str);
        let named = text("name") == Some(name);
        let placed = text("path").is_some_and(|path| same_skill(Path::new(path), folder));
        !named && !placed
    });
    if !enabled {
        let mut table = Table::new();
        table.insert("name", value(name));
        table.insert("enabled", value(false));
        config.push(table);
    }
    Some(())
}

fn set_grok(content: &mut DocumentMut, name: &str, enabled: bool) -> Option<()> {
    let list = content
        .entry("skills")
        .or_insert_with(|| Item::Table(Table::new()))
        .as_table_mut()?
        .entry("disabled")
        .or_insert_with(|| value(Array::new()))
        .as_array_mut()?;
    list.retain(|known| known.as_str() != Some(name));
    if !enabled {
        list.push(name);
    }
    Some(())
}

fn unreadable(path: &Path) -> EngineError {
    EngineError::new("skill_settings_unreadable", path.display().to_string())
}

/// `None` if there is no such file.
fn read(path: &Path) -> Result<Option<String>> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(_) => Err(unreadable(path)),
    }
}

fn read_json(path: &Path) -> Result<Map<String, Value>> {
    let text = read(path)?.unwrap_or_default();
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    serde_json::from_str(&text).map_err(|_| unreadable(path))
}

fn read_toml(path: &Path) -> Result<DocumentMut> {
    let text = read(path)?.unwrap_or_default();
    text.parse().map_err(|_| unreadable(path))
}

fn edit_json(path: &Path, edit: impl FnOnce(&mut Map<String, Value>) -> Option<()>) -> Result<()> {
    let mut content = read_json(path)?;
    let before = content.clone();
    edit(&mut content).ok_or_else(|| unreadable(path))?;
    if content == before {
        return Ok(());
    }
    let text = serde_json::to_string_pretty(&content).map_err(|_| unreadable(path))?;
    replace(path, &(text + "\n"))
}

fn edit_toml(path: &Path, edit: impl FnOnce(&mut DocumentMut) -> Option<()>) -> Result<()> {
    let mut content = read_toml(path)?;
    let before = content.to_string();
    edit(&mut content).ok_or_else(|| unreadable(path))?;
    let text = content.to_string();
    if text == before {
        return Ok(());
    }
    replace(path, &text)
}

/// Writes next to the file and renames, so that a crash leaves either version.
/// A link stays a link, and the permissions stay as they were.
pub(crate) fn replace(path: &Path, text: &str) -> Result<()> {
    let target = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    let folder = target
        .parent()
        .ok_or_else(|| EngineError::code("bad_path"))?;
    std::fs::create_dir_all(folder)?;
    let mut file = tempfile::NamedTempFile::new_in(folder)?;
    file.write_all(text.as_bytes())?;
    file.as_file().sync_all()?;
    if let Ok(info) = std::fs::metadata(&target) {
        file.as_file().set_permissions(info.permissions())?;
    }
    file.persist(&target).map_err(|error| error.error)?;
    Ok(())
}
