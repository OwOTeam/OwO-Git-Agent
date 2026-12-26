//! The entries of this program among the hooks of an agent: one short command
//! for the steps, the same for each event, and another one that holds commands
//! of Git. The file belongs to the user. Whatever else is in it stays letter by
//! letter, and a file that is not understood is not written.

pub(super) mod hold;

use std::path::{Path, PathBuf};

use owo_git_domain::board::Agent;
use serde::Serialize;
use serde_json::{Map, Value, json};
use toml_edit::DocumentMut;

use crate::error::{EngineError, Result};
use crate::skills::{patched, read, rewrite, unreadable};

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

/// What a hook is for. Each is switched on and off without the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    /// Says each step (ADR-0060).
    Step,
    /// Holds commands that change something with Git (ADR-0072).
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Hook {
    pub agent: Agent,
    pub purpose: Purpose,
}

impl Hook {
    pub fn new(agent: Agent, purpose: Purpose) -> Self {
        Hook { agent, purpose }
    }

    /// The word that is in all entries of this kind.
    fn verb(self) -> &'static str {
        match self.purpose {
            Purpose::Step => VERB,
            Purpose::Hold => hold::VERB,
        }
    }

    fn events(self) -> &'static [&'static str] {
        match (self.purpose, self.agent) {
            (Purpose::Hold, _) => hold::EVENTS,
            (Purpose::Step, Agent::Claude) => CLAUDE,
            (Purpose::Step, Agent::Codex) => CODEX,
        }
    }

    fn handler(self, event: &str, program: &Path) -> Value {
        match self.purpose {
            Purpose::Step => handler(self.agent, event, program),
            Purpose::Hold => hold::handler(self.agent, program),
        }
    }

    fn group(self, handler: Value) -> Value {
        match self.purpose {
            Purpose::Step => json!({ "hooks": [handler] }),
            Purpose::Hold => json!({ "matcher": hold::matcher(self.agent), "hooks": [handler] }),
        }
    }

    /// Whatever program it leads to: the user may have moved it.
    fn is_ours(self, handler: &Value) -> bool {
        match self.purpose {
            Purpose::Step => is_ours(handler),
            Purpose::Hold => hold::is_ours(handler),
        }
    }
}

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
pub(crate) fn look(hook: Hook, folder: &Path, program: &Path) -> Result<HookView> {
    let agent = hook.agent;
    let file = file_of(agent, folder);
    let content = parse(&file, &read(&file)?.unwrap_or_default())?;
    let hooks = content.get("hooks").unwrap_or(&Value::Null);
    let has = |event: &&&str| {
        let wanted = hook.handler(event, program);
        handlers(&hooks[**event]).any(|known| *known == wanted)
    };
    let groups = hooks.as_object().into_iter().flat_map(Map::values);
    let ours = groups
        .flat_map(handlers)
        .filter(|known| hook.is_ours(known));
    let events = hook.events();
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
pub(crate) fn entries(hook: Hook, program: &Path) -> String {
    let mut content = Map::new();
    let text = edit(&mut content, hook, Some(program)).and_then(|()| patched("", &content));
    text.unwrap_or_default().trim_end().to_owned()
}

/// Puts the entry in, brings an older one up to date, or takes it out.
pub(crate) fn set(hook: Hook, folder: &Path, program: Option<&Path>) -> Result<()> {
    if program.is_some() {
        refuse(hook.agent, folder)?;
    }
    let file = file_of(hook.agent, folder);
    rewrite(&file, |before| {
        // There is nothing to take out, even if the rest cannot be read.
        if program.is_none() && !before.contains(hook.verb()) {
            return Ok(None);
        }
        let mut content = parse(&file, before)?;
        let old = content.clone();
        edit(&mut content, hook, program).ok_or_else(|| unreadable(&file))?;
        if content == old {
            return Ok(None);
        }
        let after = patched(before, &content).ok_or_else(|| unreadable(&file))?;
        Ok(Some(after))
    })
}

pub(crate) fn file_of(agent: Agent, folder: &Path) -> PathBuf {
    folder.join(match agent {
        Agent::Claude => "settings.json",
        Agent::Codex => "hooks.json",
    })
}

/// Codex warns at each start if there are hooks in both of its files.
fn refuse_two_places(folder: &Path) -> Result<()> {
    let file = folder.join("config.toml");
    let content = read(&file)?.unwrap_or_default();
    let content: DocumentMut = content.parse().map_err(|_| unreadable(&file))?;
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
fn edit(content: &mut Map<String, Value>, hook: Hook, program: Option<&Path>) -> Option<()> {
    if program.is_none() && !content.contains_key("hooks") {
        return Some(());
    }
    let hooks = content.entry("hooks").or_insert_with(|| json!({}));
    let hooks = hooks.as_object_mut()?;
    let events = hook.events();
    let wanted = |event: &str| {
        let program = program.filter(|_| events.contains(&event));
        program.map(|program| hook.handler(event, program))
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
        if settle(groups, hook, wanted) && groups.is_empty() {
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
fn settle(groups: &mut Vec<Value>, hook: Hook, mut wanted: Option<Value>) -> bool {
    let empty = json!({ "hooks": [] });
    let mut has_removed = false;
    for index in (0..groups.len()).rev() {
        let list = groups[index].get_mut("hooks").and_then(Value::as_array_mut);
        let Some(list) = list.filter(|list| list.iter().any(|one| hook.is_ours(one))) else {
            continue;
        };
        list.retain_mut(|known| match hook.is_ours(known) {
            false => true,
            true => wanted.take().map(|wanted| *known = wanted).is_some(),
        });
        if list.is_empty() {
            has_removed = true;
            let is_last = index + 1 == groups.len();
            if is_last || hook.agent == Agent::Claude {
                groups.remove(index);
            } else if hook.purpose == Purpose::Hold {
                // Without its matcher, so that it is found again.
                groups[index].clone_from(&empty);
            }
        }
    }
    if let Some(wanted) = wanted {
        let group = hook.group(wanted);
        let gap = groups.iter().position(|group| *group == empty);
        match gap.filter(|_| hook.agent == Agent::Codex) {
            Some(gap) => groups[gap] = group,
            None => groups.push(group),
        }
    }
    has_removed
}

fn parse(path: &Path, text: &str) -> Result<Map<String, Value>> {
    if text.trim().is_empty() {
        return Ok(Map::new());
    }
    serde_json::from_str(text).map_err(|_| unreadable(path))
}

#[cfg(test)]
mod tests;
