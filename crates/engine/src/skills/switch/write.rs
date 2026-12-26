//! Turns skills on and off in the settings files of the agents.
//!
//! These files belong to the user. Only the one entry is changed, everything
//! else stays letter by letter, and a file that is not understood is not
//! written.

use std::path::Path;

use serde_json::{Map, Value, json};
use toml_edit::{Array, ArrayOfTables, DocumentMut, Item, RawString, Table, value};

use super::super::agents::{Agent, Switch};
use super::super::patch::{patched, patched_toml};
use super::super::settings_file::{rewrite, unreadable};
use super::{OFF, ON, OVERRIDES, json_in, read_json, same_skill};
use crate::error::{EngineError, Result};

pub(in crate::skills) fn write(
    agent: &Agent,
    home: &Path,
    project: Option<&Path>,
    name: &str,
    folder: &Path,
    enabled: bool,
) -> Result<()> {
    match (agent.switch, project) {
        (Switch::Overrides { user, .. }, None) => {
            set_override(&home.join(user), name, (!enabled).then_some(OFF))
        }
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
                let mode = content.get(OVERRIDES).and_then(|map| map.get(name));
                inherited = inherited.or(mode.and_then(Value::as_str).map(str::to_owned));
            }
            let off_elsewhere = inherited.as_deref() == Some(OFF);
            let mode = match (enabled, off_elsewhere) {
                (true, false) => None,
                (true, true) => Some(ON),
                (false, _) => Some(OFF),
            };
            set_override(&project.join(files[0]), name, mode)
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
            set_listed(&file, keys, name, !enabled)
        }
        (Switch::CodexConfig { user }, None) => change(&home.join(user), |text| {
            patched_toml(text, |content| set_codex(content, name, folder, enabled))
        }),
        (Switch::TomlList { user }, None) => set_grok(&home.join(user), name, enabled),
        (Switch::CodexConfig { .. } | Switch::TomlList { .. } | Switch::None, _) => {
            Err(EngineError::new("skill_no_switch", agent.name))
        }
    }
}

/// `edit` returns `None` if the file has another shape than expected. Then it
/// is not written.
fn change(file: &Path, edit: impl Fn(&str) -> Option<String>) -> Result<()> {
    rewrite(file, |before| {
        let after = edit(before).ok_or_else(|| unreadable(file))?;
        Ok((after != before).then_some(after))
    })
}

/// The text without an entry. `take` can also remove the list around it if that
/// is empty then. It should do so only if it came with the entry, and that is
/// so if `put` would write the same text again. Otherwise the list was there
/// before, and stays.
fn without(
    text: &str,
    take: impl Fn(&str, bool) -> Option<String>,
    put: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let tidy = take(text, true).filter(|after| put(after).as_deref() == Some(text));
    tidy.or_else(|| take(text, false))
}

/// Without a mode, the entry goes.
fn set_override(file: &Path, name: &str, mode: Option<&str>) -> Result<()> {
    let put = |text: &str, mode: &Value| {
        json_with(text, |content| {
            let modes = content.entry(OVERRIDES).or_insert_with(|| json!({}));
            modes.as_object_mut()?.insert(name.to_owned(), mode.clone());
            Some(())
        })
    };
    let take = |text: &str, tidies| {
        json_with(text, |content| {
            take_out(content, &[OVERRIDES], tidies, &|modes| {
                let modes = modes.as_object_mut()?;
                modes.shift_remove(name);
                Some(modes.is_empty())
            })
        })
    };
    change(file, |text| match mode {
        Some(mode) => put(text, &json!(mode)),
        None => {
            let content = json_in(text)?;
            let known = content.get(OVERRIDES).and_then(|modes| modes.get(name));
            match known {
                Some(known) => without(text, take, |text| put(text, known)),
                None => take(text, false),
            }
        }
    })
}

fn set_listed(file: &Path, keys: &[&str], name: &str, listed: bool) -> Result<()> {
    let is_it = |known: &Value| known.as_str() == Some(name);
    let put = |text: &str| {
        json_with(text, |content| {
            let (last, parents) = keys.split_last()?;
            let mut place = content;
            for key in parents {
                let next = place.entry(*key).or_insert_with(|| json!({}));
                place = next.as_object_mut()?;
            }
            let list = place.entry(*last).or_insert_with(|| json!([]));
            let list = list.as_array_mut()?;
            if !list.iter().any(is_it) {
                list.push(json!(name));
            }
            Some(())
        })
    };
    let take = |text: &str, tidies| {
        json_with(text, |content| {
            take_out(content, keys, tidies, &|list| {
                let list = list.as_array_mut()?;
                list.retain(|known| !is_it(known));
                Some(list.is_empty())
            })
        })
    };
    change(file, |text| match listed {
        true => put(text),
        false => without(text, take, put),
    })
}

/// Follows the keys. `take` changes the value at the end and says whether it is
/// empty now. With `tidies`, everything that is empty then goes. `None` if a
/// value has another shape than expected.
fn take_out(
    place: &mut Map<String, Value>,
    keys: &[&str],
    tidies: bool,
    take: &dyn Fn(&mut Value) -> Option<bool>,
) -> Option<()> {
    let (key, deeper) = keys.split_first()?;
    let Some(value) = place.get_mut(*key) else {
        return Some(());
    };
    let is_empty = if deeper.is_empty() {
        take(value)?
    } else {
        let inner = value.as_object_mut()?;
        take_out(inner, deeper, tidies, take)?;
        inner.is_empty()
    };
    if is_empty && tidies {
        place.shift_remove(*key);
    }
    Some(())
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

fn set_grok(file: &Path, name: &str, enabled: bool) -> Result<()> {
    let put = |text: &str| {
        patched_toml(text, |content| {
            let list = content
                .entry("skills")
                .or_insert_with(|| Item::Table(Table::new()))
                .as_table_mut()?
                .entry("disabled")
                .or_insert_with(|| value(Array::new()))
                .as_array_mut()?;
            if !list.iter().any(|known| known.as_str() == Some(name)) {
                list.push(name);
            }
            Some(())
        })
    };
    let take = |text: &str, tidies: bool| {
        patched_toml(text, |content| {
            let Some(skills) = content.get_mut("skills") else {
                return Some(());
            };
            let skills = skills.as_table_mut()?;
            let Some(list) = skills.get_mut("disabled") else {
                return Some(());
            };
            let list = list.as_array_mut()?;
            // The first one stands right behind the bracket, the others behind
            // a space. Whoever is the first now stands where that one stood.
            let place = list
                .get(0)
                .and_then(|first| first.decor().prefix().cloned());
            list.retain(|known| known.as_str() != Some(name));
            if let Some(first) = list.get_mut(0) {
                let own = first.decor().prefix().and_then(RawString::as_str);
                if own.is_none_or(|own| own.trim().is_empty()) {
                    first.decor_mut().set_prefix(place.unwrap_or_default());
                }
            }
            if list.is_empty() && tidies {
                skills.remove("disabled");
                if skills.is_empty() {
                    content.remove("skills");
                }
            }
            Some(())
        })
    };
    change(file, |text| match enabled {
        true => without(text, take, put),
        false => put(text),
    })
}

/// The text with a change. Everything else stays letter by letter.
fn json_with(text: &str, edit: impl Fn(&mut Map<String, Value>) -> Option<()>) -> Option<String> {
    let before = json_in(text)?;
    let mut content = before.clone();
    edit(&mut content)?;
    if content == before {
        return Some(text.to_owned());
    }
    patched(text, &content)
}

#[cfg(test)]
mod tests;
