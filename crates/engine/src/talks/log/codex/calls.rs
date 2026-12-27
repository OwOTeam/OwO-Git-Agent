//! What the model of Codex calls, and what it got back. Versions differ: a call
//! names one tool, or it is a script that calls several.

use std::path::Path;

use owo_git_domain::work::commits::{Made, made};
use owo_git_domain::work::{End, What};
use serde_json::Value;

use super::super::super::tasks::TaskList;
use super::super::tools::{CODEX_ASKS, questioned, server_tool};
use super::super::{is_full, texts};
use super::Reader;
use super::cells::{Over, answer};
use super::script::{Call, calls};

impl Reader {
    pub(super) fn call(&mut self, payload: &Value, at: &str) {
        let Some(id) = payload["call_id"].as_str().or(payload["id"].as_str()) else {
            return;
        };
        if self.acts.calls.contains_key(id) || self.cells.has_seen(id) {
            return;
        }
        self.cells.go_on(&mut self.acts, at);
        self.word.called(id, at);
        let name = payload["name"].as_str().unwrap_or_default();
        if name == "exec" && payload["type"].as_str() == Some("custom_tool_call") {
            return self.script(id, payload["input"].as_str().unwrap_or_default(), at);
        }
        let input = payload["arguments"].as_str().unwrap_or_default();
        if name == "update_plan" {
            self.tasks.replace(input);
            return self.acts.begin(id, at, self.tasks.planned());
        }
        let input: Value = serde_json::from_str(input).unwrap_or_default();
        if name == CODEX_ASKS {
            return self.acts.begin(id, at, questioned(&input));
        }
        match name {
            "wait" => {
                if let Some(cell) = number(&input["cell_id"]) {
                    self.cells.wait(id, cell);
                }
            }
            "write_stdin" => {
                if let Some(session) = number(&input["session_id"]) {
                    self.sessions.poll(id, session);
                }
            }
            _ => {}
        }
        let command = [
            &input["command"],
            &input["cmd"],
            &payload["action"]["command"],
        ]
        .into_iter()
        .find_map(words)
        .unwrap_or_default();
        let patch = payload["input"].as_str().unwrap_or(&command);
        let files = changed(patch, &self.folder);
        if !files.is_empty() {
            return self.edit(id, at, &files);
        }
        let server = payload["namespace"].as_str().unwrap_or_default();
        let what = if !command.is_empty() {
            let what = What::ran("", &command, false);
            self.commands.insert(id.to_owned(), command);
            what
        } else if let Some((server, tool)) =
            server_tool(name).or_else(|| server_tool(&format!("{server}__{name}")))
        {
            What::Called { server, tool }
        } else {
            let name = if name.is_empty() { "other" } else { name };
            What::Other {
                name: name.to_owned(),
            }
        };
        self.acts.begin(id, at, what);
    }

    /// The first file has the id of the call.
    pub(super) fn edit(&mut self, id: &str, at: &str, files: &[String]) {
        let edited = |path: &String| What::Edited {
            folder: None,
            path: path.clone(),
        };
        let Some((first, more)) = files.split_first() else {
            return;
        };
        self.acts.begin(id, at, edited(first));
        let more = more.iter().enumerate().map(|(index, path)| {
            let id = format!("{id}:{index}");
            self.acts.begin(&id, at, edited(path));
            id
        });
        let more: Vec<String> = more.collect();
        self.patches.insert(id.to_owned(), more);
    }

    fn script(&mut self, id: &str, source: &str, at: &str) {
        let calls = calls(source);
        let is_single = calls.len() == 1;
        // Nothing else will tell of the plan.
        let since = plan_in(&calls, &mut self.tasks).then(|| at.to_owned());
        if since.is_some() {
            let id = format!("{id}:plan");
            self.acts.note(id, at, self.tasks.planned());
        }
        let sure = calls.iter().filter(|call| call.sure);
        let meant = sure.filter_map(|call| self.meaning(call)).collect();
        self.cells.begin(id, at, meant, is_single, since);
    }

    /// `None` if the script does not say enough. Another line will.
    fn meaning(&self, call: &Call) -> Option<What> {
        match &call.tool[..] {
            "update_plan" => None,
            "exec_command" => {
                let command = words(&call.input["cmd"]).filter(|line| !line.is_empty());
                command.map(|line| What::ran("", &line, false))
            }
            "apply_patch" => {
                let files = changed(call.input.as_str()?, &self.folder);
                let path = files.into_iter().next()?;
                Some(What::Edited { folder: None, path })
            }
            CODEX_ASKS => Some(questioned(&call.input)),
            tool => Some(match server_tool(tool) {
                Some((server, tool)) => What::Called { server, tool },
                None => What::Other {
                    name: tool.to_owned(),
                },
            }),
        }
    }

    pub(super) fn result(&mut self, payload: &Value, at: &str) {
        let id = payload["call_id"].as_str().unwrap_or_default();
        let output = &payload["output"];
        let content = match output["content"].is_null() {
            true => output,
            false => &output["content"],
        };
        let text = texts(content);
        if self.cells.knows(id) {
            let Some(answer) = answer(&text) else {
                // Such as a word in between.
                return self.cells.spoke(id);
            };
            let output = content;
            let over = Over { at, output };
            self.cells.answered(&mut self.acts, id, answer, &over);
            self.word.answered(id, at);
            if exit_code(&text).is_some_and(|code| code != 0) && is_full(&text) {
                self.log.full.insert(id.to_owned());
            }
            // Only a call that waits is still open there.
            return self.acts.end(id, at, End::Done);
        }
        self.word.answered(id, at);
        let command = self.commands.remove(id);
        if let Some(session) = session(&text).filter(|_| command.is_some()) {
            self.acts.go_on(id);
            return self.sessions.begin(session, id);
        }
        let code = exit_code(&text);
        let failed = match code {
            Some(code) => code != 0,
            None => output["success"].as_bool() == Some(false),
        };
        let end = if failed { End::Failed } else { End::Done };
        // Older versions pack the output into another text.
        let packed: Value = serde_json::from_str(&text).unwrap_or_default();
        let said = packed["output"].as_str().unwrap_or(&text);
        if let Some(session) = self.sessions.polled(id).filter(|_| code.is_some()) {
            // This is about the command in the background, not about the call.
            if let Some(act) = self.sessions.end(session) {
                self.over(&act, end, said, at);
            }
            return self.acts.end(id, at, End::Done);
        }
        if failed && is_full(&text) {
            self.log.full.insert(id.to_owned());
        }
        self.acts.end(id, at, end);
        for part in self.patches.remove(id).unwrap_or_default() {
            self.acts.end(&part, at, end);
        }
        self.commits(id, &command.unwrap_or_default(), said, at);
    }

    /// The end of a command that went on in the background.
    fn over(&mut self, act: &str, end: End, said: &str, at: &str) {
        self.acts.end(act, at, end);
        if end == End::Failed && is_full(said) {
            self.log.full.insert(act.to_owned());
        }
        if let Some(What::Ran { command, .. }) = self.acts.look(act).map(|act| &act.what) {
            let command = command.clone();
            self.commits(act, &command, said, at);
        }
    }

    pub(super) fn commits(&mut self, act: &str, command: &str, said: &str, at: &str) {
        for Made { commit, branch } in made(command, said) {
            let id = format!("{act}:{commit}");
            self.acts.note(id, at, What::Committed { commit, branch });
        }
    }
}

/// Takes over the plan that a script writes down, if there is one.
pub fn follow_plan(tasks: &mut TaskList, source: &str) -> bool {
    source.contains("update_plan") && plan_in(&calls(source), tasks)
}

fn plan_in(calls: &[Call], tasks: &mut TaskList) -> bool {
    let plans = calls.iter().filter(|call| call.tool == "update_plan");
    let plans = plans.filter(|call| call.sure && call.input["plan"].is_array());
    for call in plans.clone() {
        tasks.replace(&call.input.to_string());
    }
    plans.count() > 0
}

/// Codex writes these as a number or as a text.
fn number(value: &Value) -> Option<String> {
    let number = value.as_i64().map(|number| number.to_string());
    number.or_else(|| value.as_str().map(str::to_owned))
}

/// A command is a text or a list of words.
fn words(command: &Value) -> Option<String> {
    if let Some(list) = command.as_array() {
        let words: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
        return line_of(&words);
    }
    command.as_str().map(str::to_owned)
}

pub fn line_of(words: &[&str]) -> Option<String> {
    match words {
        [] => None,
        // `bash -lc` with the whole line in one word, and the same in PowerShell,
        // which can have more options.
        [_, option, line] if option.starts_with('-') && option.ends_with('c') => {
            Some((*line).to_owned())
        }
        [_, .., "-Command", line] => Some((*line).to_owned()),
        _ => Some(words.join(" ")),
    }
}

/// The files a patch changes, wherever they lie.
pub(crate) fn changed(patch: &str, folder: &Path) -> Vec<String> {
    // MATCHED: the format of patches. Never translate these.
    const SIGNS: &[&str] = &[
        "*** Add File: ",
        "*** Update File: ",
        "*** Delete File: ",
        "*** Move to: ",
    ];
    if !patch.contains("*** Begin Patch") {
        return Vec::new();
    }
    let paths = patch
        .lines()
        .filter_map(|line| SIGNS.iter().find_map(|sign| line.strip_prefix(sign)));
    let mut files: Vec<String> = paths
        .map(|path| folder.join(path.trim()).to_string_lossy().into_owned())
        .collect();
    files.dedup();
    files
}

/// How a command ended, as the different versions write it.
fn exit_code(output: &str) -> Option<i64> {
    // MATCHED: what Codex itself writes. Never translate these.
    let signs = ["Process exited with code ", "Exit code: ", "\"exit_code\":"];
    let rest = signs
        .iter()
        .find_map(|sign| output.split_once(sign).map(|(_, rest)| rest))?;
    let digits = rest.trim_start();
    let end = digits.find(|c: char| !(c.is_ascii_digit() || c == '-'));
    digits[..end.unwrap_or(digits.len())].parse().ok()
}

/// The number of a command that still runs. Behind `Output:`, the command has
/// the word, and it can say anything.
fn session(answer: &str) -> Option<String> {
    // MATCHED: what Codex itself writes. Never translate these.
    let own = answer.lines().take_while(|line| *line != "Output:");
    let mut numbers = own.filter_map(|line| line.strip_prefix("Process running with session ID "));
    numbers.next().map(|number| number.trim().to_owned())
}
