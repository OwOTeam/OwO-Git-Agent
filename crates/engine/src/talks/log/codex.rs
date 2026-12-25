//! Codex: what a conversation did. Commands have no description there, and
//! nothing says that one goes on in the background.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use owo_git_domain::work::commits::{Made, made};
use owo_git_domain::work::links::{How, Parent};
use owo_git_domain::work::record::{Closing, Log};
use owo_git_domain::work::spent::Spent;
use owo_git_domain::work::{End, What};
use serde_json::Value;

use super::super::codex::{request, trouble};
use super::super::each_line_of;
use super::super::tasks::TaskList;
use super::tools::server_tool;
use super::{Acts, Course, is_full, texts};

pub fn read(path: &Path, actor: &str) -> io::Result<Log> {
    let mut reader = Reader {
        actor: actor.to_owned(),
        ..Reader::default()
    };
    each_line_of(path, |line| {
        if is_useful(line)
            && let Ok(event) = serde_json::from_str::<Value>(line)
        {
            reader.take(&event);
        }
        true
    })?;
    Ok(reader.finish())
}

fn is_useful(line: &str) -> bool {
    let signs = [
        "\"session_meta\"",
        "\"turn_context\"",
        "\"token_count\"",
        "\"type\":\"message\"",
        "_call\"",
        "_call_output\"",
        "\"task_complete\"",
        "\"type\":\"turn_aborted\"",
        "\"type\":\"error\"",
    ];
    signs.iter().any(|sign| line.contains(sign))
}

#[derive(Default)]
struct Reader {
    actor: String,
    folder: PathBuf,
    log: Log,
    acts: Acts,
    course: Course,
    /// The latest words, in case the turn ends without them.
    latest: String,
    tasks: TaskList,
    commands: HashMap<String, String>,
    /// The files of a patch, by the call that applies it.
    patches: HashMap<String, Vec<String>>,
    /// The sum of all tokens so far. The same sum is told again and again.
    total: Value,
}

impl Reader {
    fn take(&mut self, event: &Value) {
        let at = event["timestamp"].as_str().unwrap_or_default();
        let payload = &event["payload"];
        if at.is_empty() {
            return;
        }
        if self.log.began_at.is_empty() {
            self.log.began_at = at.to_owned();
        }
        if *at > *self.log.active_at {
            self.log.active_at = at.to_owned();
        }
        match event["type"].as_str().unwrap_or_default() {
            "session_meta" => return self.begin(payload),
            "turn_context" => {
                let model = payload["model"].as_str().unwrap_or_default();
                self.log.model = model.to_owned();
                if let Some(folder) = payload["cwd"].as_str() {
                    self.folder = PathBuf::from(folder);
                }
                return;
            }
            _ => {}
        }
        let kind = payload["type"].as_str().unwrap_or_default();
        match kind {
            "token_count" => self.count(&payload["info"], at),
            "message" if payload["role"].as_str() == Some("user") => {
                let text = texts(&payload["content"]);
                if let Some(own) = request(&text) {
                    if self.log.opening.is_empty() {
                        self.log.opening = text;
                    }
                    let id = format!("{at}:asked");
                    self.course.attach(&id, &own);
                    self.acts.note(id, at, What::Asked { by: None });
                }
            }
            "message" if payload["role"].as_str() == Some("assistant") => {
                self.latest = texts(&payload["content"]);
                self.course.say(at, &self.latest);
            }
            "task_complete" => {
                let latest = std::mem::take(&mut self.latest);
                let last = payload["last_agent_message"].as_str().unwrap_or(&latest);
                self.course.close(at, last);
            }
            "turn_aborted" => self.course.end(at, Closing::Stopped),
            "error" => {
                let cause = trouble(&payload["codex_error_info"]);
                self.course.end(at, Closing::Broke(cause));
            }
            _ if kind.ends_with("_call") => self.call(payload, at),
            _ if kind.ends_with("_call_output") => self.result(payload, at),
            _ => {}
        }
    }

    /// A copy repeats the beginning of what it was copied from.
    fn begin(&mut self, meta: &Value) {
        if !self.folder.as_os_str().is_empty() {
            return;
        }
        let text = |value: &Value| value.as_str().map(str::to_owned);
        self.folder = text(&meta["cwd"]).unwrap_or_default().into();
        self.log.branch = text(&meta["git"]["branch"]).unwrap_or_default();
        let spawned = &meta["source"]["subagent"]["thread_spawn"]["parent_thread_id"];
        let helps = text(&meta["parent_thread_id"]).or(text(spawned));
        let parent = |how| move |actor| Parent { actor, how };
        let copied = text(&meta["forked_from_id"]).map(parent(How::Copy));
        let parent = helps.map(parent(How::Helper)).or(copied);
        self.log.parent = parent.filter(|parent| parent.actor != self.actor);
    }

    fn count(&mut self, info: &Value, at: &str) {
        let (total, last) = (&info["total_token_usage"], &info["last_token_usage"]);
        if !total.is_object() || *total == self.total {
            return;
        }
        self.total = total.clone();
        let count = |name: &str| last[name].as_u64().unwrap_or(0);
        let sum = |name: &str| total[name].as_u64().unwrap_or(0);
        let model = self.log.model.clone();
        let id = format!("tokens:{}:{}", sum("input_tokens"), sum("output_tokens"));
        self.acts.note(id, at, What::Answered { model });
        if let Some(act) = self.acts.all.last_mut() {
            // The input includes what came from the cache.
            let cached = count("cached_input_tokens");
            act.spent = Some(Spent {
                input: count("input_tokens").saturating_sub(cached),
                cache_read: cached,
                output: count("output_tokens"),
                ..Spent::default()
            });
        }
    }

    fn call(&mut self, payload: &Value, at: &str) {
        let Some(id) = payload["call_id"].as_str().or(payload["id"].as_str()) else {
            return;
        };
        if self.acts.calls.contains_key(id) {
            return;
        }
        let name = payload["name"].as_str().unwrap_or_default();
        let input = payload["arguments"].as_str().unwrap_or_default();
        let input: Value = serde_json::from_str(input).unwrap_or_default();
        if name == "update_plan" {
            let items = serde_json::json!({ "items": input["plan"] });
            self.tasks.follow(name, &items);
            let steps = self.tasks.steps(false);
            let done = steps.iter().filter(|step| step.done).count();
            let (all, step) = (steps.len(), self.tasks.running().map(str::to_owned));
            return self.acts.begin(id, at, What::Planned { done, all, step });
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
        if let Some((first, more)) = files.split_first() {
            let edited = |path: &String| What::Edited {
                folder: None,
                path: path.clone(),
            };
            self.acts.begin(id, at, edited(first));
            let more: Vec<String> = more
                .iter()
                .enumerate()
                .map(|(index, path)| {
                    let id = format!("{id}:{index}");
                    self.acts.begin(&id, at, edited(path));
                    id
                })
                .collect();
            self.patches.insert(id.to_owned(), more);
            return;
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

    fn result(&mut self, payload: &Value, at: &str) {
        let id = payload["call_id"].as_str().unwrap_or_default();
        let output = &payload["output"];
        let text = match output["content"].is_null() {
            true => texts(output),
            false => texts(&output["content"]),
        };
        let failed = match exit_code(&text) {
            Some(code) => code != 0,
            None => output["success"].as_bool() == Some(false),
        };
        let end = if failed { End::Failed } else { End::Done };
        if failed && is_full(&text) {
            self.log.full.insert(id.to_owned());
        }
        self.acts.end(id, at, end);
        for part in self.patches.remove(id).unwrap_or_default() {
            self.acts.end(&part, at, end);
        }
        let command = self.commands.remove(id).unwrap_or_default();
        // Older versions pack the output into another text.
        let packed: Value = serde_json::from_str(&text).unwrap_or_default();
        let text = packed["output"].as_str().unwrap_or(&text);
        for Made { commit, branch } in made(&command, text) {
            let id = format!("{id}:{commit}");
            self.acts.note(id, at, What::Committed { commit, branch });
        }
    }

    fn finish(mut self) -> Log {
        self.log.step = self.tasks.running().map(str::to_owned);
        self.log.acts = self.acts.all;
        self.course.write(&mut self.log);
        self.log
    }
}

/// A command is a text or a list of words.
fn words(command: &Value) -> Option<String> {
    if let Some(list) = command.as_array() {
        let words: Vec<&str> = list.iter().filter_map(Value::as_str).collect();
        // `bash -lc` with the whole line in one word.
        return match words[..] {
            [] => None,
            [_, option, line] if option.starts_with('-') && option.ends_with('c') => {
                Some(line.to_owned())
            }
            _ => Some(words.join(" ")),
        };
    }
    command.as_str().map(str::to_owned)
}

/// The files a patch changes, wherever they lie.
fn changed(patch: &str, folder: &Path) -> Vec<String> {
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

#[cfg(test)]
mod tests;
