//! Claude Code: one JSON line per event in `projects/<folder>/<session>.jsonl`.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use owo_git_domain::board::kin::{Kin, Mark};
use owo_git_domain::board::trash::{Cause, Course};
use owo_git_domain::board::{Agent, Ask, Offer, Talk};
use owo_git_domain::work::goes_on::Kind;
use serde_json::Value;

use super::lines::{Content, Line, Message, id_of_error, is_useful};
use super::removal::restored;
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
        let paths = sessions.flatten().map(|session| restored(session.path()));
        let paths = paths.filter(|path| path.extension().is_some_and(|ending| ending == "jsonl"));
        found.extend(paths.filter_map(|path| entry(path, Agent::Claude)));
    }
    found
}

/// Claude resumes by cwd and id. Never resolve a different record with
/// the same id when the original has moved between project folders.
pub(super) fn can_resume(record: &Path, folder: &Path) -> bool {
    let Some(parent) = record.parent() else {
        return false;
    };
    let Some(actual) = parent.file_name().and_then(|name| name.to_str()) else {
        return false;
    };
    let start = folder_name(folder);
    parent.symlink_metadata().is_ok_and(|meta| meta.is_dir())
        && (actual == start || start.len() == NAME_CHARS && actual.starts_with(&start))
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
                let text = message.content.text();
                let is_letter = words::letter(&text).is_some();
                let count = self.requests.len();
                if kind.is_none_or(|kind| kind == "human") {
                    self.request(&text, &line.timestamp, line.compact);
                }
                let is_asked = is_letter || (self.requests.len() > count && !line.compact);
                if is_asked {
                    self.mark(line.uuid, line.timestamp, Kind::Asked, false);
                }
            }
            "assistant" => {
                if line.failed || !message.is_synthetic() {
                    let done = !line.failed;
                    let id = message.id.clone().or(line.uuid);
                    let id = match done {
                        true => id,
                        false => id.map(|id| id_of_error(&id, &line.timestamp)),
                    };
                    let changes = message.may_change();
                    self.mark(id, line.timestamp.clone(), Kind::Answered { done }, changes);
                }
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

    /// Notes who said something and when, to find copies of it in other files.
    fn mark(&mut self, id: Option<String>, at: String, kind: Kind, changes: bool) {
        let id = id.unwrap_or_else(|| at.clone());
        let trail = Arc::make_mut(&mut self.course.trail);
        // An answer has a line for each of its parts.
        if let Some(last) = trail.last_mut().filter(|last| last.id == id) {
            last.changes |= changes;
            last.until = at;
            return;
        }
        trail.push(Mark {
            id,
            until: at.clone(),
            at,
            kind,
            changes,
        });
    }

    fn request(&mut self, text: &str, at: &str, compact: bool) {
        let (text, summary) = match words::claude(text, compact) {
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
            at: at.to_owned(),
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
            kin: Kin::default(),
        })
    }
}

#[cfg(test)]
mod tests;
