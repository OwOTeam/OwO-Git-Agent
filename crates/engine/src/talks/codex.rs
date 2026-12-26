//! Codex: one JSON line per event in `sessions/<year>/<month>/<day>/`, newer
//! ones packed with zstd. Conversations are sorted by day, not by project.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use owo_git_domain::board::kin::Kin;
use owo_git_domain::board::trash::{Cause, Course};
use owo_git_domain::board::{Agent, Ask, Talk};
use serde::Deserialize;
use serde_json::Value;

use super::lines::signed;
use super::log::codex::calls::follow_plan;
use super::removal::restored;
use super::tasks::TaskList;
use super::words::own_words;
use super::{Entry, Place, entry, may_belong};

const FOLDERS: &[&str] = &["sessions", "archived_sessions"];
/// Year, month, day.
const DEPTH: usize = 4;

pub fn files(root: &Path) -> Vec<Entry> {
    let mut found = Vec::new();
    for folder in FOLDERS {
        collect(&root.join(folder), DEPTH, &mut found);
    }
    found
}

fn collect(folder: &Path, depth: usize, found: &mut Vec<Entry>) {
    let Ok(items) = std::fs::read_dir(folder) else {
        return;
    };
    for item in items.flatten() {
        let path = restored(item.path());
        if path.is_dir() {
            if depth > 1 {
                collect(&path, depth - 1, found);
            }
            continue;
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        if name.ends_with(".jsonl") || name.ends_with(".jsonl.zst") {
            found.extend(entry(path, Agent::Codex));
        }
    }
}

#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    timestamp: String,
    #[serde(rename = "type")]
    kind: String,
    #[serde(default)]
    payload: Payload,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Payload {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    cwd: Option<PathBuf>,
    role: Option<String>,
    content: Value,
    name: Option<String>,
    arguments: Option<String>,
    /// Of a tool that takes a text, such as a script.
    input: Option<String>,
    last_agent_message: Option<String>,
    /// Of a tool, the same in a copy of the conversation.
    call_id: Option<String>,
    codex_error_info: Value,
    /// Of a turn.
    model: Option<String>,
}

fn is_useful(line: &str) -> bool {
    [
        "\"session_meta\"",
        "\"turn_context\"",
        "\"role\":\"user\"",
        "\"role\":\"assistant\"",
        "\"task_complete\"",
        "\"update_plan\"",
        // Results of tools are called `…_output` and can be huge.
        "\"type\":\"function_call\"",
        "\"type\":\"custom_tool_call\"",
        "\"type\":\"local_shell_call\"",
        "\"type\":\"turn_aborted\"",
        "\"type\":\"error\"",
    ]
    .iter()
    .any(|sign| line.contains(sign))
}

/// Returns whether reading on is worth it.
pub fn take(reader: &mut Reader, line: &str, wanted: &[Place]) -> bool {
    if is_useful(line)
        && let Ok(line) = serde_json::from_str::<Line>(line)
    {
        reader.take(line);
    }
    may_belong(reader.folder.as_deref(), wanted)
}

/// Without the title, which is not in the file.
pub fn made(mut reader: Reader) -> (PathBuf, Option<Arc<Talk>>) {
    let folder = reader.folder.take().unwrap_or_default();
    (folder, reader.finish().map(Arc::new))
}

/// Gives the conversations their titles. Another title changes nothing in the
/// file of a conversation, so what was remembered about the file cannot say it.
pub fn named(mut talks: Vec<Talk>, root: Option<&Path>) -> Vec<Talk> {
    let names = root.map(names).unwrap_or_default();
    for talk in talks.iter_mut().filter(|talk| talk.agent == Agent::Codex) {
        talk.title = names.get(&talk.id).cloned().unwrap_or_default();
    }
    talks
}

/// Titles are in a list next to the conversations. The last entry counts.
fn names(root: &Path) -> HashMap<String, String> {
    #[derive(Deserialize)]
    struct Named {
        id: String,
        #[serde(default)]
        thread_name: String,
    }
    let text = std::fs::read_to_string(root.join("session_index.jsonl"));
    let text = text.unwrap_or_default();
    let names = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Named>(line).ok());
    names.map(|named| (named.id, named.thread_name)).collect()
}

#[derive(Default, Clone)]
pub struct Reader {
    id: String,
    folder: Option<PathBuf>,
    requests: Vec<Ask>,
    /// The latest words of the agent, in case the turn ends without them.
    words: String,
    tasks: TaskList,
    updated_at: String,
    model: String,
    course: Course,
}

impl Reader {
    fn take(&mut self, line: Line) {
        let payload = line.payload;
        if line.kind == "turn_context" {
            self.model = payload.model.unwrap_or_default();
            return;
        }
        if line.timestamp > self.updated_at {
            self.updated_at.clone_from(&line.timestamp);
        }
        if line.kind == "session_meta" {
            if self.folder.is_none() {
                self.folder = payload.cwd;
                self.id = payload.id.unwrap_or_default();
            }
            return;
        }
        let is_call = payload
            .kind
            .as_deref()
            .is_some_and(|kind| kind.ends_with("_call"));
        self.course
            .answers
            .extend(payload.call_id.clone().filter(|_| is_call));
        match (payload.kind.as_deref(), payload.role.as_deref()) {
            (Some("message"), Some("user")) => {
                if let Some(text) = request(&text_of(&payload.content)) {
                    self.words.clear();
                    self.requests.push(Ask {
                        at: line.timestamp,
                        text,
                        ..Ask::default()
                    });
                }
            }
            (Some("message"), Some("assistant")) => {
                self.words = text_of(&payload.content);
                self.answered(&self.words.clone());
            }
            (Some("turn_aborted"), _) => self.course.trouble = Some(Cause::Interrupted),
            (Some("error"), _) => {
                self.course.trouble = Some(trouble(&payload.codex_error_info));
            }
            (Some("task_complete"), _) => {
                let words = std::mem::take(&mut self.words);
                let words = payload.last_agent_message.unwrap_or(words);
                self.answered(&words);
                self.tasks.end();
                if let Some(last) = self.requests.last_mut() {
                    last.reply = words;
                    // The list can be from an earlier request.
                    if !last.steps.is_empty() {
                        last.steps = self.tasks.steps();
                    }
                }
            }
            (Some("function_call"), _) if payload.name.as_deref() == Some("update_plan") => {
                self.tasks.replace(&payload.arguments.unwrap_or_default());
                self.planned();
            }
            (Some("custom_tool_call"), _) if payload.name.as_deref() == Some("exec") => {
                let script = payload.input.unwrap_or_default();
                if follow_plan(&mut self.tasks, &script) {
                    self.planned();
                }
            }
            _ => {}
        }
    }

    fn planned(&mut self) {
        if let Some(last) = self.requests.last_mut() {
            last.steps = self.tasks.steps();
        }
    }

    /// Messages have no id here.
    fn answered(&mut self, words: &str) {
        if !words.trim().is_empty() {
            let request = self.requests.last().map_or("", |ask| &ask.text);
            self.course.answers.insert(signed(request, words));
        }
    }

    fn finish(self) -> Option<Talk> {
        (!self.requests.is_empty()).then_some(Talk {
            agent: Agent::Codex,
            id: self.id,
            title: String::new(),
            model: self.model,
            requests: self.requests,
            offers: Vec::new(),
            updated_at: self.updated_at,
            course: self.course,
            kin: Kin::default(),
        })
    }
}

fn text_of(content: &Value) -> String {
    let blocks = content.as_array().map(Vec::as_slice).unwrap_or_default();
    let texts = blocks.iter().filter_map(|block| block["text"].as_str());
    texts.collect::<Vec<_>>().join("\n")
}

pub(super) fn trouble(info: &Value) -> Cause {
    match info.as_str() {
        Some("usage_limit_exceeded") => Cause::Limit,
        Some("unauthorized") => Cause::Login,
        _ => Cause::Failed,
    }
}

/// The editor puts open files and selections in front of the request.
pub(super) fn request(text: &str) -> Option<String> {
    let text = match text.rfind("## My request") {
        Some(at) => text[at..].split_once('\n').map_or("", |(_, own)| own),
        None if text.starts_with("# AGENTS.md instructions") => "",
        None => text,
    };
    own_words(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn event(at: &str, kind: &str, payload: Value) -> Value {
        json!({ "timestamp": at, "type": kind, "payload": payload })
    }

    fn message(role: &str, text: &str) -> Value {
        json!({ "type": "message", "role": role, "content": [{ "type": "input_text", "text": text }] })
    }

    #[test]
    fn reads_requests_plans_and_answers() {
        let plan = json!({ "plan": [
            { "step": "a", "status": "completed" }, { "step": "b", "status": "pending" }] });
        let call = json!({ "type": "function_call", "name": "update_plan", "arguments": plan.to_string() });
        let mut reader = Reader::default();
        for line in [
            event("1", "session_meta", json!({ "id": "t", "cwd": "/a" })),
            event(
                "2",
                "response_item",
                message("user", "<environment_context>x</environment_context>"),
            ),
            event(
                "3",
                "response_item",
                message("user", "# Context\n\n## My request for Codex:\nfix it\n"),
            ),
            event("4", "response_item", call),
            event("5", "response_item", message("assistant", "Fixed")),
            event(
                "6",
                "event_msg",
                json!({ "type": "task_complete", "last_agent_message": null }),
            ),
        ] {
            let text = line.to_string();
            assert!(is_useful(&text), "{text}");
            reader.take(serde_json::from_str(&text).unwrap());
        }
        assert_eq!(reader.folder.as_deref(), Some(Path::new("/a")));
        let talk = reader.finish().unwrap();
        let ask = &talk.requests[0];
        assert_eq!(
            (talk.requests.len(), ask.text.as_str(), ask.reply.as_str()),
            (1, "fix it", "Fixed")
        );
        let done: Vec<bool> = ask.steps.iter().map(|step| step.done).collect();
        assert_eq!(done, [true, false]);
    }

    #[test]
    fn a_script_can_write_down_the_plan() {
        let script = "const r = await tools.exec_command({cmd: \"ls\"});\n\
            await tools.update_plan({plan: [{step: \"a\", status: \"completed\"}, \
            {step: \"b\", status: \"pending\"}]});";
        let call =
            |source: &str| json!({ "type": "custom_tool_call", "name": "exec", "input": source });
        let mut reader = Reader::default();
        for line in [
            event("1", "response_item", message("user", "fix it")),
            event("2", "response_item", call(script)),
            event("3", "response_item", call("text(\"update_plan\")")),
        ] {
            let text = line.to_string();
            assert!(is_useful(&text), "{text}");
            reader.take(serde_json::from_str(&text).unwrap());
        }
        let talk = reader.finish().unwrap();
        let steps = talk.requests[0].steps.iter();
        let steps: Vec<_> = steps.map(|step| (&step.text[..], step.done)).collect();
        assert_eq!(steps, [("a", true), ("b", false)]);
    }

    #[test]
    fn the_last_step_ends_with_the_answer() {
        let plan = json!({ "plan": [
            { "step": "a", "status": "completed" }, { "step": "b", "status": "in_progress" }] });
        let call = json!({ "type": "function_call", "name": "update_plan", "arguments": plan.to_string() });
        let open = |end: &str| {
            let mut reader = Reader::default();
            for line in [
                event("1", "response_item", message("user", "fix it")),
                event("2", "response_item", call.clone()),
                event("3", "event_msg", json!({ "type": end })),
            ] {
                reader.take(serde_json::from_value(line).unwrap());
            }
            let talk = reader.finish().unwrap();
            let steps = talk.requests[0].steps.iter();
            steps.filter(|step| !step.done).count()
        };
        assert_eq!((open("task_complete"), open("turn_aborted")), (0, 1));
    }

    #[test]
    fn the_same_short_answer_does_not_make_a_copy() {
        let answers = |request: &str, answer: Value| {
            let mut reader = Reader::default();
            for line in [
                event("1", "response_item", message("user", request)),
                event("2", "event_msg", answer),
            ] {
                reader.take(serde_json::from_value(line).unwrap());
            }
            reader.finish().unwrap().course.answers
        };
        let done = json!({ "type": "task_complete", "last_agent_message": "Done." });
        let one = answers("Sort the list", done.clone());
        // The closing words alone are an answer, too.
        assert_eq!(one.len(), 1);
        assert!(one.is_disjoint(&answers("Print the labels", done.clone())));
        assert_eq!(one, answers("Sort the list", done));
        let silent = json!({ "type": "task_complete", "last_agent_message": null });
        assert!(answers("Sort the list", silent).is_empty());
    }
}
