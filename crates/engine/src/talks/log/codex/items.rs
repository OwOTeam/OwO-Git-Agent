//! What Codex writes down once something is over: the command that ran, the
//! files it changed, the tool of a server that it called. Newer versions have
//! one line for each of them, `item_completed`. Looked up in the source of
//! 0.180.0 on 2026-12-27 (`protocol/src/items.rs`, `rollout/src/policy.rs`):
//!
//! | Version | Commands | Files and tools of servers |
//! | --- | --- | --- |
//! | from 0.162 | an item each | an item each |
//! | 0.149 to 0.161 | only the script that calls them | an item each |
//! | before, and conversations from then | only the call | `…_end` besides the call |

use std::collections::BTreeMap;

use owo_git_domain::time::rfc3339_exact;
use owo_git_domain::work::{Act, End, What};
use serde::Deserialize;

use super::super::is_full;
use super::Reader;
use super::calls::line_of;
use super::when::millis;

pub struct Finished {
    /// The same as in the call, if the model called it without a script. The
    /// hooks of Codex name it like this, too.
    pub id: String,
    /// When the line was written.
    pub at: String,
    /// In milliseconds since 1970, like `to`.
    pub from: i64,
    pub to: i64,
    pub end: End,
    pub thing: Thing,
}

pub enum Thing {
    Ran {
        command: String,
        /// What Codex calls it while it goes on.
        process: Option<String>,
        /// Up to 64 KB. Whoever gets this looks at it and drops it (5.124).
        output: String,
    },
    Edited {
        paths: Vec<String>,
    },
    Called {
        server: String,
        tool: String,
    },
}

/// Most items repeat what was said and thought. Those are not read at all.
pub fn is_one(line: &str) -> bool {
    let kinds = [
        "\"type\":\"CommandExecution\"",
        "\"type\":\"FileChange\"",
        "\"type\":\"McpToolCall\"",
        "\"type\":\"patch_apply_end\"",
        "\"type\":\"mcp_tool_call_end\"",
    ];
    kinds.iter().any(|kind| line.contains(kind))
}

/// What has no place in here is passed over while reading, above all what tools
/// gave back and the contents of files.
#[derive(Deserialize)]
struct Line {
    #[serde(default)]
    timestamp: String,
    payload: Payload,
}

#[derive(Deserialize)]
struct Payload {
    item: Option<Item>,
    started_at_ms: Option<i64>,
    completed_at_ms: Option<i64>,
    // The same from before there were items.
    call_id: Option<String>,
    invocation: Option<Tool>,
    result: Option<Outcome>,
    duration: Option<Duration>,
    #[serde(default)]
    changes: BTreeMap<String, Change>,
    success: Option<bool>,
}

#[derive(Deserialize)]
struct Item {
    #[serde(rename = "type")]
    kind: String,
    id: String,
    status: Option<String>,
    source: Option<String>,
    #[serde(default)]
    command: Vec<String>,
    process_id: Option<String>,
    aggregated_output: Option<String>,
    exit_code: Option<i64>,
    #[serde(default)]
    changes: BTreeMap<String, Change>,
    server: Option<String>,
    tool: Option<String>,
}

#[derive(Deserialize)]
struct Tool {
    server: String,
    tool: String,
}

#[derive(Deserialize)]
struct Change {
    move_path: Option<String>,
}

#[derive(Deserialize)]
struct Outcome {
    #[serde(rename = "Ok")]
    answer: Option<Answer>,
}

#[derive(Deserialize)]
struct Answer {
    #[serde(default, rename = "isError")]
    is_error: Option<bool>,
}

#[derive(Deserialize)]
struct Duration {
    secs: i64,
}

/// `None` if it is something else, or written in a way that is not known.
pub fn read(line: &str) -> Option<Finished> {
    let Line { timestamp, payload } = serde_json::from_str(line).ok()?;
    let written = millis(&timestamp)?;
    match payload.item {
        Some(item) => {
            let to = payload.completed_at_ms.filter(|to| *to > 0);
            let to = to.unwrap_or(written);
            Some(Finished {
                from: payload.started_at_ms.unwrap_or(to).min(to),
                to,
                end: end(item.status.as_deref(), item.exit_code),
                at: timestamp,
                id: item.id.clone(),
                thing: thing(item)?,
            })
        }
        None => {
            let (worked, thing) = if let Some(Tool { server, tool }) = payload.invocation {
                let answer = payload.result?.answer;
                let worked = answer.is_some_and(|answer| answer.is_error != Some(true));
                (worked, Thing::Called { server, tool })
            } else {
                (payload.success?, paths(payload.changes))
            };
            let took = payload.duration.map_or(0, |took| took.secs * 1000);
            Some(Finished {
                id: payload.call_id?,
                at: timestamp,
                from: written - took,
                to: written,
                end: if worked { End::Done } else { End::Failed },
                thing,
            })
        }
    }
}

fn thing(item: Item) -> Option<Thing> {
    match &item.kind[..] {
        // The user has typed it, and it is nothing that the agent does.
        "CommandExecution" if item.source.as_deref() == Some("user_shell") => None,
        "CommandExecution" => Some(Thing::Ran {
            command: line_of(
                &item
                    .command
                    .iter()
                    .map(|word| &word[..])
                    .collect::<Vec<_>>(),
            )?,
            process: item.process_id,
            output: item.aggregated_output.unwrap_or_default(),
        }),
        "FileChange" => Some(paths(item.changes)),
        "McpToolCall" => Some(Thing::Called {
            server: item.server?,
            tool: item.tool?,
        }),
        _ => None,
    }
}

/// A file that was moved is there under both names, as in a patch.
fn paths(changes: BTreeMap<String, Change>) -> Thing {
    let paths = changes
        .into_iter()
        .flat_map(|(path, change)| [Some(path), change.move_path]);
    Thing::Edited {
        paths: paths.flatten().collect(),
    }
}

fn end(status: Option<&str>, code: Option<i64>) -> End {
    match (status, code) {
        (Some("completed"), _) => End::Done,
        // There was no code: Codex or the system ended it.
        (Some("declined"), _) | (Some("failed"), Some(-1)) => End::Stopped,
        (Some("failed"), _) => End::Failed,
        _ => End::Unclear,
    }
}

impl Reader {
    /// Whatever stood for it until now makes room.
    pub(super) fn finished(&mut self, one: Finished) {
        self.heard(&one.at);
        let (id, end) = (&one.id[..], one.end);
        let (since, until) = (rfc3339_exact(one.from), rfc3339_exact(one.to));
        let is_known = self.acts.calls.contains_key(id);
        match one.thing {
            Thing::Ran {
                command,
                process,
                output,
            } => {
                self.cells.hears = true;
                let session = process.and_then(|number| self.sessions.end(number));
                if session.is_none() && is_known {
                    // Its call says the rest.
                    return self.acts.end(id, &until, end);
                }
                let apart = session.is_some() || self.word.was_back(one.from, one.to);
                let stood = session.or_else(|| self.cells.stood(&self.acts, &command, one.from));
                let what = What::ran("", &command, apart);
                if stood.is_none() {
                    self.cells.told(&what, one.from, &until);
                }
                self.acts.put(
                    stood.as_deref(),
                    Act {
                        id: id.to_owned(),
                        actor: self.acts.actor.clone(),
                        from: since,
                        to: Some(until.clone()),
                        what,
                        end,
                        spent: None,
                    },
                );
                if end == End::Failed && is_full(&output) {
                    self.log.full.insert(id.to_owned());
                }
                self.commits(id, &command, &output, &until);
            }
            Thing::Edited { paths } => {
                let paths = paths.iter().map(|path| self.folder.join(path));
                let paths: Vec<String> = paths
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect();
                if let Some(path) = paths.first().filter(|_| !is_known) {
                    let (folder, path) = (None, path.clone());
                    let what = What::Edited { folder, path };
                    self.cells.told(&what, one.from, &until);
                    self.edit(id, &since, &paths);
                }
                self.acts.end(id, &until, end);
                for part in self.patches.remove(id).unwrap_or_default() {
                    self.acts.end(&part, &until, end);
                }
            }
            Thing::Called { server, tool } => {
                if !is_known {
                    let what = What::Called { server, tool };
                    self.cells.told(&what, one.from, &until);
                    self.acts.begin(id, &since, what);
                }
                self.acts.end(id, &until, end);
            }
        }
    }
}
