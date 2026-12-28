//! Codex: what a conversation did. Commands have no description there. What is
//! over has a line of its own in newer versions ([`items`]), and the call only
//! says what was meant to run ([`calls`], [`cells`]). Whether a command goes on
//! in the background follows from numbers and times ([`sessions`], [`when`]).

pub(crate) mod calls;
mod cells;
pub(in crate::talks) mod items;
pub(in crate::talks) mod script;
mod sessions;
mod when;

use std::collections::HashMap;
use std::path::PathBuf;

use owo_git_domain::follow::records_commands;
use owo_git_domain::work::What;
use owo_git_domain::work::links::{How, Parent};
use owo_git_domain::work::record::{Closing, Log};
use serde_json::Value;

use super::super::codex::{request, trouble};
use super::super::tasks::TaskList;
use super::super::thread::Thread;
use super::{Acts, Course, texts};
use cells::Cells;
use sessions::Sessions;
use when::Word;

impl Reader {
    pub fn new(actor: &str) -> Self {
        Reader {
            actor: actor.to_owned(),
            acts: Acts::of_actor(actor),
            ..Reader::default()
        }
    }

    pub fn line(&mut self, line: &str) {
        if items::is_one(line) {
            if let Some(one) = items::read(line) {
                self.finished(one);
            }
        } else if is_useful(line)
            && let Ok(event) = serde_json::from_str::<Value>(line)
        {
            self.take(&event);
        }
    }
}

fn is_useful(line: &str) -> bool {
    // It is long, and most of it is about something else.
    if line.contains("\"type\":\"world_state\"") {
        return line.contains("\"command_sessions\"") || line.contains("\"full\":true");
    }
    let signs = [
        "\"session_meta\"",
        "\"turn_context\"",
        "\"token_count\"",
        "\"thread_settings_applied\"",
        "\"type\":\"message\"",
        "_call\"",
        "_call_output\"",
        "\"task_complete\"",
        "\"type\":\"turn_aborted\"",
        "\"type\":\"error\"",
        "\"compacted\"",
        "\"context_compacted\"",
        "\"ContextCompaction\"",
    ];
    signs.iter().any(|sign| line.contains(sign))
}

#[derive(Default, Clone)]
pub struct Reader {
    actor: String,
    folder: PathBuf,
    log: Log,
    acts: Acts,
    course: Course,
    /// The latest words, in case the turn ends without them.
    latest: String,
    tasks: TaskList,
    /// Commands without an answer, by their call.
    commands: HashMap<String, String>,
    /// The files of a patch, by the call that applies it.
    patches: HashMap<String, Vec<String>>,
    thread: Thread,
    /// The sum of all tokens so far. The same sum is told again and again.
    total: Value,
    cells: Cells,
    sessions: Sessions,
    word: Word,
}

impl Reader {
    fn heard(&mut self, at: &str) {
        if self.log.began_at.is_empty() {
            self.log.began_at = at.to_owned();
        }
        if *at > *self.log.active_at {
            self.log.active_at = at.to_owned();
        }
    }

    fn take(&mut self, event: &Value) {
        let at = event["timestamp"].as_str().unwrap_or_default();
        let payload = &event["payload"];
        if event["type"] == "compacted"
            || payload["type"] == "context_compacted"
            || payload["type"] == "compacted"
            || payload["item"]["type"] == "ContextCompaction"
        {
            self.log.context_tokens = None;
            return;
        }
        if at.is_empty() {
            return;
        }
        self.heard(at);
        match event["type"].as_str().unwrap_or_default() {
            "session_meta" => {
                self.thread.begins(payload);
                return self.begin(payload);
            }
            "turn_context" => {
                let model = payload["model"].as_str().unwrap_or_default();
                self.log.model = model.to_owned();
                if let Some(folder) = payload["cwd"].as_str() {
                    self.folder = PathBuf::from(folder);
                }
                return;
            }
            "world_state" => return self.state(payload, at),
            _ => {}
        }
        let kind = payload["type"].as_str().unwrap_or_default();
        match kind {
            "token_count" => self.count(&payload["info"], at),
            "thread_settings_applied" => self.thread.settles(payload),
            "message" if payload["role"].as_str() == Some("user") => {
                let text = texts(&payload["content"]);
                if let Some(own) = request(&text) {
                    if self.log.opening.is_empty() {
                        self.course.open(&text);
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
                self.tasks.end();
                self.rest(at);
            }
            "turn_aborted" => {
                self.course.end(at, Closing::Stopped);
                self.cells.stop(&mut self.acts, at);
                self.rest(at);
            }
            "error" => {
                let cause = trouble(&payload["codex_error_info"]);
                self.course.end(at, Closing::Broke(cause));
                self.rest(at);
            }
            _ if kind.ends_with("_call") => self.call(payload, at),
            _ if kind.ends_with("_call_output") => self.result(payload, at),
            _ => {}
        }
    }

    /// The turn is over. Commands in the background can go on.
    fn rest(&mut self, at: &str) {
        self.cells.go_on(&mut self.acts, at);
        self.word.rest(at);
    }

    fn state(&mut self, payload: &Value, at: &str) {
        let since = match self.word.since() {
            "" => at,
            since => since,
        };
        let left = &mut self.cells.left;
        self.sessions
            .state(&mut self.acts, payload, left, since, at);
    }

    /// A copy repeats the beginning of what it was copied from.
    fn begin(&mut self, meta: &Value) {
        if !self.folder.as_os_str().is_empty() {
            return;
        }
        let text = |value: &Value| value.as_str().map(str::to_owned);
        self.folder = text(&meta["cwd"]).unwrap_or_default().into();
        self.log.branch = text(&meta["git"]["branch"]).unwrap_or_default();
        let version = meta["cli_version"].as_str().unwrap_or_default();
        let is_new = meta["history_mode"].as_str() == Some("paginated");
        self.cells.hears = is_new && records_commands(version);
        let spawned = &meta["source"]["subagent"]["thread_spawn"]["parent_thread_id"];
        let helps = |value: &Value| {
            value
                .as_str()
                .filter(|id| !id.is_empty() && *id != self.actor)
                .map(str::to_owned)
        };
        let helps = helps(&meta["parent_thread_id"]).or_else(|| helps(spawned));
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
        let sum = |name: &str| total[name].as_u64().unwrap_or(0);
        let model = self.log.model.clone();
        let id = format!("tokens:{}:{}", sum("input_tokens"), sum("output_tokens"));
        self.acts.note(id, at, What::Answered { model });
        if let Some(act) = self.acts.last() {
            let spent = self.thread.answers(last);
            // Codex includes the cache in input. An inconsistent report
            // cannot tell us how much would be read again.
            self.log.context_tokens = super::super::used::context_tokens(&spent)
                .filter(|&n| last["input_tokens"].as_u64() == Some(n));
            act.spent = Some(spent);
        }
    }

    pub fn finish(mut self) -> Log {
        self.log.step = self.tasks.running().map(str::to_owned);
        self.log.unsaid = self.cells.unsaid;
        self.cells.show(&mut self.acts);
        self.log.acts = self.acts.all;
        self.course.write(&mut self.log);
        self.log
    }
}

#[cfg(test)]
mod tests;
