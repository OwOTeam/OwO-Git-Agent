//! Claude Code: what a conversation or a helper did.

use std::collections::HashMap;

use owo_git_domain::work::commits::{Made, made};
use owo_git_domain::work::links::Dispatch;
use owo_git_domain::work::names::Letter;
use owo_git_domain::work::record::{Closing, Log};
use owo_git_domain::work::spent::Spent;
use owo_git_domain::work::{End, What};
use serde_json::Value;

use super::super::lines::{id_of_error, trouble};
use super::super::tasks::TaskList;
use super::super::words::{self, Words, letter, notice};
use super::{Acts, Course, is_full, texts, tools};

impl Reader {
    /// `helps` is true for the file of a helper, where every line is marked as a
    /// side of the conversation.
    pub fn new(actor: &str, helps: bool) -> Self {
        Reader {
            actor: actor.to_owned(),
            acts: Acts::of_actor(actor),
            helps,
            ..Reader::default()
        }
    }

    pub fn line(&mut self, line: &str) {
        if is_useful(line)
            && let Ok(event) = serde_json::from_str::<Value>(line)
        {
            self.take(&event);
        }
    }
}

fn is_useful(line: &str) -> bool {
    let signs = [
        "\"type\":\"user\"",
        "\"type\":\"assistant\"",
        "\"compact_boundary\"",
        "<task-notification>",
    ];
    signs.iter().any(|sign| line.contains(sign))
}

#[derive(Default, Clone)]
pub struct Reader {
    actor: String,
    helps: bool,
    log: Log,
    acts: Acts,
    course: Course,
    tasks: TaskList,
    /// Commands by the call that runs them, until their output is known.
    commands: HashMap<String, String>,
    /// Calls by the id of what they left running.
    background: HashMap<String, String>,
    /// Calls that stop something in the background, with its id.
    stops: HashMap<String, String>,
}

impl Reader {
    fn take(&mut self, event: &Value) {
        let at = event["timestamp"].as_str().unwrap_or_default();
        let content = &event["message"]["content"];
        let is = |name: &str| event[name].as_bool() == Some(true);
        if is("isSidechain") && !self.helps {
            return;
        }
        if event["subtype"] == "compact_boundary" || is("isCompactSummary") {
            self.log.context_tokens = None;
        }
        if at.is_empty() {
            return;
        }
        // News can wait in a line of its own before the agent gets it.
        let waiting = [&event["content"], &event["attachment"]["prompt"], content];
        for text in waiting {
            self.ended_apart(&texts(text), at);
        }
        let kind = event["type"].as_str().unwrap_or_default();
        if !matches!(kind, "user" | "assistant") {
            return;
        }
        if self.log.began_at.is_empty() {
            self.log.began_at = at.to_owned();
        }
        if *at > *self.log.active_at {
            self.log.active_at = at.to_owned();
        }
        // Without a branch it says `HEAD`.
        if let Some(branch) = event["gitBranch"].as_str().filter(|name| *name != "HEAD") {
            self.log.branch = branch.to_owned();
        }
        if kind == "assistant" {
            self.answer(event, at);
            return;
        }
        for block in content.as_array().into_iter().flatten() {
            if block["type"].as_str() == Some("tool_result") {
                self.result(block, &event["toolUseResult"], at);
            }
        }
        if !is("isMeta") {
            self.request(event, at, is("isCompactSummary"));
        }
    }

    fn request(&mut self, event: &Value, at: &str, compact: bool) {
        let text = texts(&event["message"]["content"]);
        if text.is_empty() || compact {
            return;
        }
        if self.log.opening.is_empty() {
            self.log.opening.clone_from(&text);
            self.course.open(&text);
        }
        let id = event["uuid"].as_str().unwrap_or(at).to_owned();
        let by = if let Some((from, words)) = letter(&text) {
            self.course.attach(&id, words);
            self.log.received.push(Letter {
                actor: self.actor.clone(),
                other: from.to_owned(),
                text: words.to_owned(),
            });
            Some(from.to_owned())
        } else {
            let origin = event["origin"]["kind"].as_str();
            let is_user = origin.is_none_or(|kind| kind == "human");
            match words::claude(&text, false) {
                Words::User(text) if is_user => self.course.attach(&id, &text),
                Words::Interruption => return self.course.end(at, Closing::Stopped),
                _ => return,
            }
            None
        };
        self.acts.note(id, at, What::Asked { by });
    }

    fn answer(&mut self, event: &Value, at: &str) {
        let message = &event["message"];
        let model = message["model"].as_str().unwrap_or_default();
        let failed = event["isApiErrorMessage"].as_bool() == Some(true);
        let id = match message["id"].as_str().or(event["uuid"].as_str()) {
            Some(id) if failed => id_of_error(id, at),
            id => id.unwrap_or(at).to_owned(),
        };
        // Words that the program put in place of an answer have no model.
        let is_real = model != "<synthetic>" && !failed;
        if is_real {
            self.log.model = model.to_owned();
        }
        if is_real || failed {
            let model = if is_real { model } else { "" }.to_owned();
            self.acts.note(id, at, What::Answered { model });
            if let Some(act) = self.acts.last() {
                act.end = if failed { End::Failed } else { End::Done };
                act.spent = spent(&message["usage"]).filter(|_| is_real);
                self.log.context_tokens = act
                    .spent
                    .as_ref()
                    .and_then(super::super::used::context_tokens);
            }
        }
        for block in message["content"].as_array().into_iter().flatten() {
            if block["type"].as_str() == Some("tool_use") {
                self.call(block, at);
            }
        }
        if failed {
            let cause = trouble(&event["error"]);
            return self.course.end(at, Closing::Broke(cause));
        }
        let text = texts(&message["content"]);
        if is_real {
            self.course.say(at, &text);
        }
        if message["stop_reason"].as_str() == Some("end_turn") {
            self.course.close(at, &text);
            self.tasks.end();
        }
    }

    fn call(&mut self, block: &Value, at: &str) {
        let (Some(id), Some(name)) = (block["id"].as_str(), block["name"].as_str()) else {
            return;
        };
        if self.acts.calls.contains_key(id) {
            return;
        }
        let input = &block["input"];
        // Extensions add a prefix, as in `mcp__ccd_turn__update_plan`.
        let short = name.rsplit("__").next().unwrap_or(name);
        if TaskList::knows(short) {
            self.tasks.follow(short, input);
            self.acts.begin(id, at, self.tasks.planned());
            return;
        }
        let actor = self.actor.clone();
        if let Some((to, text)) = tools::message(name, input) {
            self.course.attach(id, text);
            self.log.sent.push(Letter {
                actor,
                other: to.to_owned(),
                text: text.to_owned(),
            });
        } else if let Some(prompt) = input["prompt"].as_str() {
            self.course.attach(id, prompt);
            let call = Dispatch {
                id: id.to_owned(),
                actor,
                at: at.to_owned(),
                instructions: prompt.to_owned(),
            };
            if tools::starts_talk(name) {
                self.log.dispatches.push(call);
            } else if tools::starts_helper(name) {
                self.log.helpers.push(call);
            }
        }
        if let Some(task) = tools::stops(name, input) {
            self.stops.insert(id.to_owned(), task.to_owned());
        }
        if let Some(command) = input["command"].as_str() {
            self.commands.insert(id.to_owned(), command.to_owned());
        }
        self.acts.begin(id, at, tools::what(name, input));
    }

    fn result(&mut self, block: &Value, more: &Value, at: &str) {
        let id = block["tool_use_id"].as_str().unwrap_or_default();
        let output = texts(&block["content"]);
        let is = |name: &str| more[name].as_bool() == Some(true);
        let end = if is("interrupted") || is_refused(&output) {
            End::Stopped
        } else if block["is_error"].as_bool() == Some(true) {
            End::Failed
        } else {
            End::Done
        };
        if end == End::Failed && is_full(&output) {
            self.log.full.insert(id.to_owned());
        }
        // A tool that began in the background ends with a notice.
        let left = more["backgroundTaskId"].as_str();
        let is_watch = more["timeoutMs"].is_number() && more["taskId"].is_string();
        let left = left.or(more["taskId"].as_str().filter(|_| is_watch));
        if let Some(limit) = more["timeoutMs"].as_i64()
            && is_watch
            && !is("persistent")
        {
            self.log.limits.insert(id.to_owned(), limit / 1000);
        }
        let helper = more["agentId"].as_str().or(after(&output, "agentId: "));
        let mut goes_on = false;
        if let Some(act) = self.acts.of(id) {
            match &mut act.what {
                What::Ran { background, .. } => {
                    *background |= left.is_some();
                    goes_on = *background;
                }
                What::Started { whom, .. } => {
                    *whom = helper.map(str::to_owned);
                    goes_on = more["status"].as_str() == Some("async_launched") || is("isAsync");
                }
                _ => {}
            }
        }
        if end == End::Done && goes_on {
            for task in [left, helper].into_iter().flatten() {
                self.background.insert(task.to_owned(), id.to_owned());
            }
        } else {
            self.acts.end(id, at, end);
        }
        let stopped = self.stops.remove(id).filter(|_| end == End::Done);
        if let Some(call) = stopped.and_then(|task| self.background.get(&task).cloned()) {
            self.acts.end(&call, at, End::Stopped);
        }
        if let Some(name) = local_name(&output)
            && self.log.dispatches.iter().any(|call| call.id == id)
        {
            self.log.started.insert(id.to_owned(), name.to_owned());
        }
        let command = self.commands.remove(id).unwrap_or_default();
        for Made { commit, branch } in made(&command, &output) {
            let id = format!("{id}:{commit}");
            self.acts.note(id, at, What::Committed { commit, branch });
        }
    }

    fn ended_apart(&mut self, text: &str, at: &str) {
        let Some(notice) = notice(text) else { return };
        let end = match notice.status {
            "completed" => End::Done,
            "failed" => End::Failed,
            "killed" | "stopped" => End::Stopped,
            _ => return,
        };
        let known = self.background.get(notice.task).map(String::as_str);
        if let Some(call) = notice.call.or(known) {
            self.acts.end(call, at, end);
        }
    }

    pub fn finish(mut self) -> Log {
        self.log.step = self.tasks.running().map(str::to_owned);
        self.log.acts = self.acts.all;
        self.course.write(&mut self.log);
        self.log
    }
}

/// The user said no, or stopped the agent.
fn is_refused(output: &str) -> bool {
    // MATCHED: what Claude Code itself writes. Never translate these.
    let signs = ["The user doesn't want to", "[Request interrupted by user"];
    signs.iter().any(|sign| output.starts_with(sign))
}

fn after<'a>(text: &'a str, sign: &str) -> Option<&'a str> {
    let (_, rest) = text.split_once(sign)?;
    let end = rest.find(|c: char| !c.is_ascii_alphanumeric());
    Some(&rest[..end.unwrap_or(rest.len())])
}

/// What the desktop program calls a conversation.
fn local_name(output: &str) -> Option<&str> {
    let start = output.find("local_")?;
    let rest = &output[start..];
    let end = rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    Some(&rest[..end.unwrap_or(rest.len())])
}

pub(in crate::talks) fn spent(usage: &Value) -> Option<Spent> {
    let count = |name: &str| usage[name].as_u64();
    let input = count("input_tokens")?;
    let written = count("cache_creation_input_tokens").unwrap_or(0);
    let kept = &usage["cache_creation"];
    let short = kept["ephemeral_5m_input_tokens"].as_u64();
    let long = kept["ephemeral_1h_input_tokens"].as_u64();
    let is_told = short.is_some() || long.is_some();
    let is_usual = |name: &str| {
        let kind = usage[name].as_str();
        kind.is_none_or(|kind| kind == "standard")
    };
    Some(Spent {
        input,
        output: count("output_tokens").unwrap_or(0),
        cache_read: count("cache_read_input_tokens").unwrap_or(0),
        cache_short: if is_told { short.unwrap_or(0) } else { written },
        cache_long: long.unwrap_or(0),
        estimated: !is_told && written > 0,
        unpriced: !(is_usual("speed") && is_usual("service_tier")),
    })
}

#[cfg(test)]
mod tests;
