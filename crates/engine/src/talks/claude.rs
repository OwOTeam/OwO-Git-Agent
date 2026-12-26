//! Claude Code: one JSON line per event in `projects/<folder>/<session>.jsonl`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use owo_git_domain::board::trash::{Cause, Course};
use owo_git_domain::board::{Agent, Ask, Offer, Talk};
use serde_json::Value;

use super::lines::{Content, Line, Message, is_useful};
use super::tasks::TaskList;
use super::words::{self, Words};
use super::{Entry, Place, entry, may_belong};

/// Longer folder names are cut by Claude Code and end in a check sum.
const NAME_CHARS: usize = 180;

/// Files that may belong to one of `wanted`. The name of a folder is its path
/// with `-` for every special character, so it can fit several paths. The
/// folder inside the file decides later.
pub fn files(root: &Path, wanted: &[Place]) -> Vec<Entry> {
    let names = wanted
        .iter()
        .map(|place| (folder_name(&place.folder), place.below));
    let names: Vec<(String, bool)> = names.collect();
    list(root, |name| {
        names.iter().any(|(start, below)| {
            // A long name is cut, so it can only be compared by its start.
            let open = *below || start.len() == NAME_CHARS;
            name == *start || (open && name.starts_with(start))
        })
    })
}

/// The files of every folder.
pub fn all_files(root: &Path) -> Vec<Entry> {
    list(root, |_| true)
}

fn list(root: &Path, is_wanted: impl Fn(&str) -> bool) -> Vec<Entry> {
    let mut found = Vec::new();
    let Ok(projects) = std::fs::read_dir(root.join("projects")) else {
        return found;
    };
    for project in projects.flatten() {
        let name = project.file_name().to_string_lossy().into_owned();
        if !is_wanted(&name) {
            continue;
        }
        let Ok(sessions) = std::fs::read_dir(project.path()) else {
            continue;
        };
        let paths = sessions.flatten().map(|session| session.path());
        let paths = paths.filter(|path| path.extension().is_some_and(|ending| ending == "jsonl"));
        found.extend(paths.filter_map(|path| entry(path, Agent::Claude)));
    }
    found
}

fn folder_name(folder: &Path) -> String {
    let path = folder.to_string_lossy();
    let name = path
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' });
    name.take(NAME_CHARS).collect()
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

pub fn made(mut reader: Reader, path: &Path) -> (PathBuf, Option<Arc<Talk>>) {
    let id = path.file_stem().unwrap_or_default().to_string_lossy();
    let folder = reader.folder.take().unwrap_or_default();
    (folder, reader.finish(&id).map(Arc::new))
}

#[derive(Default, Clone)]
pub struct Reader {
    folder: Option<PathBuf>,
    custom_title: String,
    ai_title: String,
    requests: Vec<Ask>,
    offers: Vec<Offer>,
    /// Task list of the running request.
    tasks: TaskList,
    updated_at: String,
    model: String,
    course: Course,
}

impl Reader {
    fn take(&mut self, line: Line) {
        let trouble = line.trouble();
        if let Some(title) = line.custom_title {
            self.custom_title = title;
        }
        if let Some(title) = line.ai_title.or(line.summary) {
            self.ai_title = title;
        }
        if line.side || line.meta {
            return;
        }
        if self.folder.is_none() {
            self.folder.clone_from(&line.cwd);
        }
        let Some(message) = line.message else {
            return;
        };
        if line.timestamp > self.updated_at {
            self.updated_at.clone_from(&line.timestamp);
        }
        match line.kind.as_str() {
            "user" => {
                let kind = line.origin["kind"].as_str();
                if kind.is_none_or(|kind| kind == "human") {
                    self.request(message.content, line.timestamp, line.compact);
                }
            }
            "assistant" => {
                if line.failed || message.is_synthetic() {
                    self.course.trouble = Some(trouble);
                } else {
                    let request = self.requests.last().map_or("", |ask| &ask.text);
                    self.course.answers.extend(message.sign(request));
                    self.model = message.model.clone().unwrap_or_default();
                }
                self.answer(message, &line.timestamp);
            }
            _ => {}
        }
    }

    fn request(&mut self, content: Content, at: String, compact: bool) {
        let text = match content {
            Content::Text(text) => text,
            Content::Blocks(blocks) => {
                let texts = blocks.into_iter().filter_map(|block| block.text);
                texts.collect::<Vec<_>>().join("\n")
            }
        };
        let (text, summary) = match words::claude(&text, compact) {
            Words::User(text) => (text, false),
            // Later on, the work on the last request just continues.
            Words::Summary(text) if self.requests.is_empty() => (text, true),
            Words::Command(name) => {
                if self.course.command.is_empty() {
                    self.course.command = name;
                }
                return;
            }
            Words::Interruption => {
                self.course.trouble = Some(Cause::Interrupted);
                return;
            }
            _ => return,
        };
        // A list that is done belongs to what was wanted before.
        if self.tasks.is_done() {
            self.tasks = TaskList::default();
        }
        self.requests.push(Ask {
            at,
            text,
            summary,
            ..Ask::default()
        });
    }

    fn answer(&mut self, message: Message, at: &str) {
        let mut texts = Vec::new();
        if let Content::Blocks(blocks) = message.content {
            for block in blocks {
                match block.kind.as_str() {
                    "text" => texts.extend(block.text),
                    "tool_use" => {
                        self.tool(
                            &block.name.unwrap_or_default(),
                            &block.input.unwrap_or_default(),
                            at,
                        );
                    }
                    _ => {}
                }
            }
        }
        let ended = message.stop_reason.as_deref() == Some("end_turn");
        if let Some(last) = self.requests.last_mut() {
            // Words between two tools are not the closing words.
            last.reply = if ended {
                texts.join("\n")
            } else {
                String::new()
            };
        }
        if ended {
            self.tasks.end();
        }
        self.keep_steps();
    }

    fn tool(&mut self, name: &str, input: &Value, at: &str) {
        // Extensions add a prefix, as in `mcp__ccd_turn__update_plan`.
        let name = name.rsplit("__").next().unwrap_or(name);
        if !matches!(name, "start_session" | "spawn_task") {
            self.tasks.follow(name, input);
            return;
        }
        // Tasks the user asked for are requests, not proposals.
        let own = input["initiation"]
            .as_str()
            .is_none_or(|kind| kind == "own_initiative");
        if let (true, Some(title)) = (own, input["title"].as_str()) {
            let note = ["tldr", "background", "prompt"];
            let note = note.iter().find_map(|name| input[*name].as_str());
            self.offers.push(Offer {
                at: at.to_owned(),
                title: title.to_owned(),
                note: note.unwrap_or_default().to_owned(),
            });
        }
    }

    /// Notes the task list at the current request.
    fn keep_steps(&mut self) {
        if let Some(last) = self.requests.last_mut() {
            last.steps = self.tasks.steps();
        }
    }

    fn finish(self, id: &str) -> Option<Talk> {
        let title = if self.custom_title.is_empty() {
            self.ai_title
        } else {
            self.custom_title
        };
        let is_empty = self.requests.is_empty() && self.course.command.is_empty();
        (!is_empty).then(|| Talk {
            agent: Agent::Claude,
            id: id.to_owned(),
            title,
            model: self.model,
            requests: self.requests,
            offers: self.offers,
            updated_at: self.updated_at,
            course: self.course,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn talk(lines: &[Value]) -> Talk {
        let mut reader = Reader::default();
        for line in lines {
            let text = line.to_string();
            assert!(is_useful(&text), "{text}");
            reader.take(serde_json::from_str(&text).unwrap());
        }
        reader.finish("x").unwrap()
    }

    fn user(at: &str, text: &str) -> Value {
        json!({ "parentUuid": null, "type": "user", "timestamp": at, "cwd": "/a", "message": { "content": text } })
    }

    fn assistant(at: &str, stop: &str, blocks: Value) -> Value {
        json!({ "parentUuid": null, "type": "assistant", "timestamp": at,
            "message": { "content": blocks, "stop_reason": stop } })
    }

    fn plan(input: Value) -> Value {
        json!([{ "type": "tool_use", "name": "mcp__ccd_turn__update_plan", "input": input }])
    }

    fn steps(ask: &Ask) -> Vec<(&str, bool)> {
        let steps = ask.steps.iter();
        steps.map(|step| (step.text.as_str(), step.done)).collect()
    }

    #[test]
    fn reads_requests_closing_words_and_the_title() {
        let talk = talk(&[
            user("1", "fix it"),
            assistant(
                "2",
                "tool_use",
                json!([{ "type": "text", "text": "Looking" }]),
            ),
            assistant(
                "3",
                "end_turn",
                json!([{ "type": "text", "text": "Fixed" }]),
            ),
            json!({ "type": "ai-title", "aiTitle": "Guess" }),
            json!({ "type": "custom-title", "customTitle": "[done] Fix" }),
            user("4", "<task-notification>x</task-notification>"),
            user("5", "thanks"),
        ]);
        assert_eq!(
            (talk.title.as_str(), talk.updated_at.as_str()),
            ("[done] Fix", "5")
        );
        let requests = talk
            .requests
            .iter()
            .map(|ask| (ask.text.as_str(), ask.reply.as_str()));
        assert_eq!(
            requests.collect::<Vec<_>>(),
            [("fix it", "Fixed"), ("thanks", "")]
        );
    }

    #[test]
    fn names_the_model_that_answered_last() {
        let answer = |model: &str| json!({ "type": "assistant", "timestamp": "2", "message": { "model": model } });
        let mut side = answer("claude-haiku-5-5");
        side["isSidechain"] = json!(true);
        let lines = [user("1", "go"), answer("claude-opus-5-6"), side];
        let failed = [answer("<synthetic>")];
        assert_eq!(
            talk(&[&lines[..], &failed].concat()).model,
            "claude-opus-5-6"
        );
        assert_eq!(talk(&lines[..1]).model, "");
    }

    #[test]
    fn follows_the_task_list() {
        let items = json!({ "items": [
            { "content": "a", "status": "in_progress" }, { "content": "b", "status": "pending" }] });
        let start = [user("1", "go"), assistant("2", "tool_use", plan(items))];
        let open = talk(&start);
        assert_eq!(steps(&open.requests[0]), [("a", false), ("b", false)]);
        let next = assistant("3", "tool_use", plan(json!({ "advance": true })));
        let end = assistant("4", "end_turn", json!([{ "type": "text", "text": "ok" }]));
        // The last step still runs when the answer ends, and counts as done.
        let done = talk(&[&start[..], &[next, end.clone()]].concat());
        assert_eq!(steps(&done.requests[0]), [("a", true), ("b", true)]);
        let left = talk(&[&start[..], std::slice::from_ref(&end)].concat());
        assert_eq!(steps(&left.requests[0]), [("a", false), ("b", false)]);
        // An answer of two lines ends twice, and the next request has no list.
        let next = assistant("3", "tool_use", plan(json!({ "advance": true })));
        let thought = assistant("4", "end_turn", json!([{ "type": "thinking" }]));
        let more = [next, thought, end.clone(), user("5", "thanks"), end];
        let both = talk(&[&start[..], &more].concat());
        assert_eq!(steps(&both.requests[0]), [("a", true), ("b", true)]);
        assert_eq!(steps(&both.requests[1]), []);
    }

    #[test]
    fn keeps_proposals_but_not_tasks_the_user_ordered() {
        let offer = |kind: &str| {
            json!([{ "type": "tool_use", "name": "mcp__ccd_session__start_session",
            "input": { "title": kind, "initiation": kind, "background": "why" } }])
        };
        let talk = talk(&[
            user("1", "go"),
            assistant("2", "tool_use", offer("own_initiative")),
            assistant("3", "tool_use", offer("user_asked")),
        ]);
        assert_eq!(talk.offers.len(), 1);
        assert_eq!(talk.offers[0].note, "why");
    }

    #[test]
    fn skips_the_bulk_of_a_file() {
        for line in [
            r#"{"type":"api-request-blob","message":"x"}"#,
            r#"{"parentUuid":"1","message":{"content":[{"type":"tool_result","content":"x"}]}}"#,
        ] {
            assert!(!is_useful(line), "{line}");
        }
        assert_eq!(
            folder_name(Path::new("/home/me/my_app.x")),
            "-home-me-my-app-x"
        );
    }
}
