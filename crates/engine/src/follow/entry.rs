//! The entry of this program among the hooks of an agent: one short command,
//! the same for each event. The file belongs to the user. Whatever else is in
//! it stays as it is, and a file that is not understood is not written.

use std::path::{Path, PathBuf};

use owo_git_domain::board::Agent;
use serde::Serialize;
use serde_json::ser::{PrettyFormatter, Serializer};
use serde_json::{Map, Value, json};
use toml_edit::DocumentMut;

use crate::error::{EngineError, Result};
use crate::skills::replace;

/// `owo-git-agent agent-step claude`. It is in the settings of users, and Codex
/// asks again when a single letter is different. So this never changes, nor
/// does anything else in the entry without a good reason.
pub(super) const VERB: &str = "agent-step";
/// The way through a shell starts with this, and only ours does.
const WRAPPER: &str = "/bin/sh -c '{ test -x \"$0\" && \"$0\" agent-step ";
/// Seconds. The program itself gives up much earlier.
const LIMIT: u64 = 5;
/// The most Codex allows where it is about to end is 3 (2026-12-25).
const SHORT_LIMIT: u64 = 1;
/// Somebody else can write the file at the same moment.
const ATTEMPTS: usize = 3;

/// What begins or ends something. `SessionStart` is not among them: what a hook
/// writes there gets into the conversation, and nothing has begun yet.
const CLAUDE: &[&str] = &[
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PermissionDenied",
    "PostToolUse",
    "PostToolUseFailure",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "StopFailure",
    "Interrupt",
    "SessionEnd",
];
const CODEX: &[&str] = &[
    "UserPromptSubmit",
    "PreToolUse",
    "PermissionRequest",
    "PostToolUse",
    "SubagentStart",
    "SubagentStop",
    "Stop",
    "Interrupt",
    "SessionEnd",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum HookState {
    Off,
    On,
    /// It leads to a program that was moved, or part of it is missing.
    Outdated,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HookView {
    pub agent: Agent,
    pub state: HookState,
    pub file: PathBuf,
    /// The user has switched off all hooks, so this one does nothing either.
    pub silenced: bool,
}

/// `folder` is where the agent keeps its settings, `program` is this program.
pub(crate) fn look(agent: Agent, folder: &Path, program: &Path) -> Result<HookView> {
    let file = file_of(agent, folder);
    let content = parse(&file, &read(&file)?)?;
    let hooks = content.get("hooks").unwrap_or(&Value::Null);
    let has = |event: &&&str| {
        let wanted = handler(agent, event, program);
        handlers(&hooks[**event]).any(|known| *known == wanted)
    };
    let groups = hooks.as_object().into_iter().flat_map(Map::values);
    let ours = groups.flat_map(handlers).filter(|known| is_ours(known));
    let events = events(agent);
    let state = match (ours.count(), events.iter().filter(has).count()) {
        (0, _) => HookState::Off,
        (all, good) if all == good && good == events.len() => HookState::On,
        _ => HookState::Outdated,
    };
    Ok(HookView {
        agent,
        state,
        silenced: content.get("disableAllHooks") == Some(&Value::Bool(true)),
        file,
    })
}

/// An error if nothing may be written for this agent.
pub(crate) fn refuse(agent: Agent, folder: &Path) -> Result<()> {
    match agent {
        Agent::Claude => Ok(()),
        // How PowerShell hands the message on has to be tried there first.
        Agent::Codex if cfg!(windows) => Err(EngineError::new("hooks_not_here", "Codex")),
        Agent::Codex => refuse_two_places(folder),
    }
}

/// What `set` adds to the file, for the user to read before.
pub(crate) fn entries(agent: Agent, program: &Path) -> String {
    let mut content = Map::new();
    let text = edit(&mut content, agent, Some(program)).and_then(|()| written(&content, ""));
    text.unwrap_or_default().trim_end().to_owned()
}

/// Puts the entry in, brings an older one up to date, or takes it out.
pub(crate) fn set(agent: Agent, folder: &Path, program: Option<&Path>) -> Result<()> {
    if program.is_some() {
        refuse(agent, folder)?;
    }
    let file = file_of(agent, folder);
    for _ in 0..ATTEMPTS {
        let before = read(&file)?;
        let mut content = parse(&file, &before)?;
        let old = content.clone();
        edit(&mut content, agent, program).ok_or_else(|| unreadable(&file))?;
        if content == old {
            return Ok(());
        }
        let after = written(&content, &before).ok_or_else(|| unreadable(&file))?;
        // The agent writes this file, too.
        if read(&file)? == before {
            return replace(&file, &after);
        }
    }
    Err(unreadable(&file))
}

fn file_of(agent: Agent, folder: &Path) -> PathBuf {
    folder.join(match agent {
        Agent::Claude => "settings.json",
        Agent::Codex => "hooks.json",
    })
}

fn events(agent: Agent) -> &'static [&'static str] {
    match agent {
        Agent::Claude => CLAUDE,
        Agent::Codex => CODEX,
    }
}

/// Codex warns at each start if there are hooks in both of its files.
fn refuse_two_places(folder: &Path) -> Result<()> {
    let file = folder.join("config.toml");
    let content: DocumentMut = read(&file)?.parse().map_err(|_| unreadable(&file))?;
    let hooks = content.get("hooks").and_then(|hooks| hooks.as_table_like());
    // `state` is where Codex notes which hooks the user has agreed to.
    let is_there = hooks.is_some_and(|hooks| hooks.iter().any(|(name, _)| name != "state"));
    match is_there {
        true => Err(EngineError::new(
            "hooks_elsewhere",
            file.display().to_string(),
        )),
        false => Ok(()),
    }
}

fn handler(agent: Agent, event: &str, program: &Path) -> Value {
    if cfg!(windows) {
        return on_windows(agent, event, program);
    }
    let mut handler = json!({ "type": "command", "command": line(agent, program) });
    limit(&mut handler, agent, event);
    handler
}

/// Claude Code goes on without waiting. Codex does the same only since 0.148,
/// and older ones would leave the hook out, so it waits these few milliseconds.
fn limit(handler: &mut Value, agent: Agent, event: &str) {
    let is_end = matches!(event, "SessionEnd" | "Interrupt");
    match agent {
        // Nobody says what becomes of something in the background at the end,
        // and time is short enough there without a limit of ours.
        Agent::Claude if is_end => {}
        Agent::Claude => {
            handler["async"] = json!(true);
            handler["timeout"] = json!(LIMIT);
        }
        Agent::Codex => handler["timeout"] = json!(if is_end { SHORT_LIMIT } else { LIMIT }),
    }
}

/// One line for every shell a user can have. It says nothing and never fails,
/// even if the program is gone, is broken, or is killed. The message is read in
/// any case, so that the agent does not write into a closed pipe.
///
/// Not the form with `args`: an agent that does not know it yet would start
/// `/bin/sh` alone, which would run the message as a script.
fn line(agent: Agent, program: &Path) -> String {
    let program = program.to_string_lossy().replace('\'', r"'\''");
    let name = name_of(agent);
    format!("{WRAPPER}{name} || cat; }} >/dev/null 2>&1; exit 0' '{program}'")
}

/// There the shell can be any of three, and each writes a path in another way.
/// So Claude Code starts the program itself. It is the one without a console,
/// or a black window would flash up at each step.
fn on_windows(agent: Agent, event: &str, program: &Path) -> Value {
    let program = program.with_file_name("owo-git-agent-start.exe");
    let args = [VERB, name_of(agent)];
    let mut handler = json!({ "type": "command", "command": program.to_string_lossy() });
    handler["args"] = json!(args);
    limit(&mut handler, agent, event);
    handler
}

pub(super) fn name_of(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "claude",
        Agent::Codex => "codex",
    }
}

/// Whatever program it leads to: the user may have moved it.
fn is_ours(handler: &Value) -> bool {
    let command = handler["command"].as_str().unwrap_or_default();
    command.starts_with(WRAPPER)
        || (handler["args"][0] == VERB && command.contains("owo-git-agent"))
}

fn handlers(groups: &Value) -> impl Iterator<Item = &Value> {
    let groups = groups.as_array().into_iter().flatten();
    groups
        .filter_map(|group| group.get("hooks")?.as_array())
        .flatten()
}

/// `None` if something has another shape than expected.
fn edit(content: &mut Map<String, Value>, agent: Agent, program: Option<&Path>) -> Option<()> {
    if program.is_none() && !content.contains_key("hooks") {
        return Some(());
    }
    let hooks = content.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut()?;
    let events = events(agent);
    let wanted = |event: &str| {
        let program = program.filter(|_| events.contains(&event));
        program.map(|program| handler(agent, event, program))
    };
    if program.is_some() {
        for event in events {
            hooks.entry(*event).or_insert_with(|| json!([]));
        }
    }
    let mut emptied = Vec::new();
    for (event, groups) in hooks.iter_mut() {
        let wanted = wanted(event);
        let Some(groups) = groups.as_array_mut() else {
            // Not ours to judge, unless we have to write there.
            wanted.is_none().then_some(())?;
            continue;
        };
        if settle(groups, agent, wanted) && groups.is_empty() {
            emptied.push(event.clone());
        }
    }
    for event in &emptied {
        hooks.shift_remove(event);
    }
    if !emptied.is_empty() && hooks.is_empty() {
        content.shift_remove("hooks");
    }
    Some(())
}

/// Leaves exactly the wanted handler of ours, or none. Returns whether one was
/// taken out.
///
/// Codex remembers what the user has agreed to by its place in the list. So
/// ours comes last, is changed in its place, and leaves an empty group behind
/// if others follow.
fn settle(groups: &mut Vec<Value>, agent: Agent, mut wanted: Option<Value>) -> bool {
    let mut has_removed = false;
    for index in (0..groups.len()).rev() {
        let list = groups[index].get_mut("hooks").and_then(Value::as_array_mut);
        let Some(list) = list.filter(|list| list.iter().any(is_ours)) else {
            continue;
        };
        list.retain_mut(|known| match is_ours(known) {
            false => true,
            true => wanted.take().map(|wanted| *known = wanted).is_some(),
        });
        if list.is_empty() {
            has_removed = true;
            let is_last = index + 1 == groups.len();
            if is_last || agent == Agent::Claude {
                groups.remove(index);
            }
        }
    }
    if let Some(wanted) = wanted {
        let group = json!({ "hooks": [wanted] });
        let empty = json!({ "hooks": [] });
        let gap = groups.iter().position(|group| *group == empty);
        match gap.filter(|_| agent == Agent::Codex) {
            Some(gap) => groups[gap] = group,
            None => groups.push(group),
        }
    }
    has_removed
}

fn unreadable(path: &Path) -> EngineError {
    EngineError::new("skill_settings_unreadable", path.display().to_string())
}

/// Empty if there is no such file.
fn read(path: &Path) -> Result<String> {
    match std::fs::read_to_string(path) {
        Ok(text) => Ok(text),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(String::new()),
        Err(_) => Err(unreadable(path)),
    }
}

fn parse(path: &Path, text: &str) -> Result<Map<String, Value>> {
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    serde_json::from_str(text).map_err(|_| unreadable(path))
}

/// Set in by as much as before, and with the same ends of lines.
fn written(content: &Map<String, Value>, before: &str) -> Option<String> {
    let first = before.lines().find(|line| line.starts_with([' ', '\t']));
    let depth = |line: &str| line.len() - line.trim_start().len();
    let indent = first.map_or("  ", |line| &line[..depth(line)]);
    let mut bytes = Vec::new();
    let format = PrettyFormatter::with_indent(indent.as_bytes());
    let mut writer = Serializer::with_formatter(&mut bytes, format);
    content.serialize(&mut writer).ok()?;
    let mut text = String::from_utf8(bytes).ok()?;
    if before.is_empty() || before.ends_with('\n') {
        text.push('\n');
    }
    match before.contains("\r\n") {
        true => Some(text.replace('\n', "\r\n")),
        false => Some(text),
    }
}

#[cfg(test)]
mod tests;
