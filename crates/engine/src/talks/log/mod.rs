//! Reads everything agents did, for `domain/work`. The board needs far less, so
//! this is a second way through the same files, taken only for conversations
//! somebody looks at. What was read stays in memory, and only what is new in a
//! file is read ([`super::follow`]).
//!
//! The formats are internal to the agents. Whatever is not understood is left
//! out, and nothing that was said gets into the log of this program.

pub(super) mod claude;
pub(super) mod codex;
pub(super) mod tools;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use owo_git_domain::board::Agent;
use owo_git_domain::board::transcript::Said;
use owo_git_domain::work::presence::Open;
use owo_git_domain::work::quotes::{Quote, question, quoted};
use owo_git_domain::work::record::{Closing, Ending, Log, Words};
use owo_git_domain::work::{Act, End, What};
use serde_json::Value;

use super::follow::Kept;
use super::opened::Opened;
use super::{Entry, Library, PARALLEL_FILES, blocking, entry, transcript};
use crate::error::{EngineError, Result};

/// What was read so far.
#[derive(Default)]
pub(super) struct Logs {
    claude: Kept<claude::Reader, Arc<Log>>,
    codex: Kept<codex::Reader, Arc<Log>>,
    /// What helpers are for, by the file that says it. It is written once.
    titles: Mutex<HashMap<PathBuf, String>>,
}

impl Logs {
    pub fn forget(&self, path: &Path) {
        self.claude.forget(path);
        self.codex.forget(path);
    }

    pub fn forget_unused(&self, after: Duration) -> usize {
        self.claude.forget_unused(after) + self.codex.forget_unused(after)
    }

    fn known(&self, entry: &Entry) -> Option<Arc<Log>> {
        match entry.agent {
            Agent::Claude => self.claude.known(entry),
            Agent::Codex => self.codex.known(entry),
        }
    }

    fn read(&self, entry: &Entry, actor: &str, helps: bool) -> std::io::Result<Arc<Log>> {
        match entry.agent {
            Agent::Claude => self.claude.read(
                entry,
                claude::Reader::new(actor, helps),
                |reader, line| {
                    reader.line(line);
                    true
                },
                |reader| Arc::new(reader.finish()),
            ),
            Agent::Codex => self.codex.read(
                entry,
                codex::Reader::new(actor),
                |reader, line| {
                    reader.line(line);
                    true
                },
                |reader| Arc::new(reader.finish()),
            ),
        }
    }

    /// Empty if nobody wrote it down.
    fn title(&self, file: PathBuf) -> String {
        let lock = || self.titles.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(title) = lock().get(&file) {
            return title.clone();
        }
        let about = std::fs::read_to_string(&file).unwrap_or_default();
        let about: Value = serde_json::from_str(&about).unwrap_or_default();
        let title = ["description", "agentType"];
        let title = title.iter().find_map(|name| about[*name].as_str());
        let title = title.unwrap_or_default().to_owned();
        if !title.is_empty() {
            lock().insert(file, title.clone());
        }
        title
    }
}

/// Folders in folders are followed so far below a conversation.
pub(super) const DEPTH: usize = 4;

/// The file of a conversation or of one of its helpers.
#[derive(Debug, Clone)]
pub struct Found {
    pub agent: Agent,
    /// Of a helper: the conversation, `:`, and its own id.
    pub id: String,
    /// `Some` for a helper: the conversation it belongs to.
    pub helps: Option<String>,
    /// What a helper is for. Empty if nobody wrote it down.
    pub title: String,
    pub folder: PathBuf,
    /// `None` if the conversation is closed, or the agent does not tell.
    pub open: Option<Open>,
    /// When the program was started that has it open, in seconds.
    pub since: Option<i64>,
    pub log: Arc<Log>,
}

impl Library {
    /// What was done in these conversations, which were found before, and by
    /// their helpers.
    pub async fn logs(&self, talks: &[(Agent, String)]) -> Result<Vec<Found>> {
        let mut wanted: Vec<(Entry, Found)> = Vec::new();
        for (agent, talk) in talks {
            let known = self.latest(*agent, talk)?;
            let found = Found {
                agent: *agent,
                id: talk.clone(),
                helps: None,
                title: String::new(),
                folder: known.folder,
                open: None,
                since: None,
                log: Arc::default(),
            };
            wanted.push((known.entry, found));
        }
        let root = self.places.claude.clone();
        let logs = self.logs.clone();
        let mut wanted = blocking(move || {
            let opened = root.map(|root| Opened::read(&root));
            let mut all = Vec::new();
            for (entry, mut found) in wanted {
                if found.agent == Agent::Claude {
                    let opened = opened.as_ref();
                    found.open = opened.and_then(|opened| opened.state(&found.id));
                    found.since = opened.and_then(|opened| opened.since(&found.id));
                    all.extend(helpers(&entry.path, &found, &logs));
                }
                all.push((entry, found));
            }
            all
        })
        .await?;

        for group in wanted.chunks_mut(PARALLEL_FILES) {
            let mut tasks = Vec::new();
            for (entry, found) in group {
                if let Some(log) = self.logs.known(entry) {
                    found.log = log;
                    continue;
                }
                let (logs, file) = (self.logs.clone(), entry.clone());
                let (id, helps) = (found.id.clone(), found.helps.is_some());
                let read = move || logs.read(&file, &id, helps);
                tasks.push((entry, found, tokio::task::spawn_blocking(read)));
            }
            for (entry, found, task) in tasks {
                let log = task
                    .await
                    .map_err(|error| EngineError::new("io_failed", error.to_string()))?;
                match log {
                    Ok(log) => found.log = log,
                    // One damaged or vanished file does not stop the others.
                    Err(error) => {
                        tracing::warn!(file = %entry.path.display(), %error, "record skipped");
                    }
                }
            }
        }
        Ok(wanted.into_iter().map(|(_, found)| found).collect())
    }

    /// What a helper of a conversation is for, and everything it said. The
    /// conversation was found before.
    pub async fn helper(&self, agent: Agent, id: &str) -> Result<(String, Vec<Said>)> {
        let unknown = || EngineError::new("unknown_talk", id);
        let (talk, _) = id.split_once(':').ok_or_else(unknown)?;
        let known = self.latest(agent, talk)?;
        let of = Found {
            agent,
            id: talk.to_owned(),
            helps: None,
            title: String::new(),
            folder: known.folder,
            open: None,
            since: None,
            log: Arc::default(),
        };
        let wanted = id.to_owned();
        let logs = self.logs.clone();
        let read = move || {
            let mut all = helpers(&known.entry.path, &of, &logs).into_iter();
            let (entry, found) = all.find(|(_, found)| found.id == wanted)?;
            Some((found.title, transcript::of_helper(&entry.path, agent)))
        };
        let (title, said) = blocking(read).await?.ok_or_else(unknown)?;
        Ok((title, said?))
    }
}

/// Claude Code keeps the record of every helper next to its conversation, in
/// `<conversation>/subagents/agent-<id>.jsonl`.
fn helpers(talk: &Path, of: &Found, logs: &Logs) -> Vec<(Entry, Found)> {
    let mut files = Vec::new();
    collect(
        &talk.with_extension("").join("subagents"),
        DEPTH,
        &mut files,
    );
    let helper = |path: PathBuf| {
        let name = path.file_stem()?.to_str()?;
        let id = name.strip_prefix("agent-")?;
        let title = logs.title(path.with_file_name(format!("{name}.meta.json")));
        let found = Found {
            id: format!("{}:{id}", of.id),
            helps: Some(of.id.clone()),
            title,
            open: None,
            since: None,
            ..of.clone()
        };
        Some((entry(path, of.agent)?, found))
    };
    files.into_iter().filter_map(helper).collect()
}

pub(super) fn collect(folder: &Path, depth: usize, found: &mut Vec<PathBuf>) {
    let items = std::fs::read_dir(folder).into_iter().flatten().flatten();
    for item in items {
        // Links are not followed.
        let Ok(kind) = item.file_type() else { continue };
        let path = item.path();
        if kind.is_dir() && depth > 1 {
            collect(&path, depth - 1, found);
        } else if kind.is_file() && path.extension().is_some_and(|ending| ending == "jsonl") {
            found.push(path);
        }
    }
}

/// The acts of one file. A record has one line for the beginning of a tool and
/// another one for its end.
///
/// Whoever reads on in the file later has the same acts as the log that is made
/// now. One that ends meanwhile is copied then, and the log keeps its own.
#[derive(Default, Clone)]
struct Acts {
    actor: Arc<str>,
    all: Vec<Arc<Act>>,
    calls: HashMap<String, usize>,
}

impl Acts {
    fn of_actor(actor: &str) -> Self {
        Acts {
            actor: actor.into(),
            ..Acts::default()
        }
    }

    /// Something without a duration.
    fn note(&mut self, id: String, at: &str, what: What) {
        self.all.push(Arc::new(Act {
            id,
            actor: self.actor.clone(),
            from: at.to_owned(),
            to: Some(at.to_owned()),
            what,
            end: End::Done,
            spent: None,
        }));
    }

    /// The one that was noted last.
    fn last(&mut self) -> Option<&mut Act> {
        self.all.last_mut().map(Arc::make_mut)
    }

    /// A tool that begins. Records can say it twice.
    fn begin(&mut self, call: &str, at: &str, what: What) {
        if self.calls.contains_key(call) {
            return;
        }
        self.calls.insert(call.to_owned(), self.all.len());
        self.note(call.to_owned(), at, what);
        if let Some(act) = self.last() {
            (act.to, act.end) = (None, End::Running);
        }
    }

    fn shared(&mut self, call: &str) -> Option<&mut Arc<Act>> {
        let index = self.calls.get(call)?;
        self.all.get_mut(*index)
    }

    fn of(&mut self, call: &str) -> Option<&mut Act> {
        self.shared(call).map(Arc::make_mut)
    }

    /// The first end counts. Whatever follows is only told again.
    fn end(&mut self, call: &str, at: &str, end: End) {
        let running = self.shared(call).filter(|act| act.end == End::Running);
        if let Some(act) = running.map(Arc::make_mut) {
            (act.to, act.end) = (Some(at.to_owned()), end);
        }
    }
}

/// Collects what was said, and where the agent came to rest.
#[derive(Default, Clone)]
struct Course {
    /// Shared with the logs, like the acts.
    words: Arc<Words>,
    endings: Vec<Ending>,
}

impl Course {
    /// The first message.
    fn open(&mut self, text: &str) {
        Arc::make_mut(&mut self.words).opening = quoted(text);
    }

    fn say(&mut self, at: &str, text: &str) {
        if !text.trim().is_empty() {
            let (at, text) = (at.to_owned(), quoted(text));
            Arc::make_mut(&mut self.words).said.push(Quote { at, text });
        }
    }

    /// The words of an act, such as a message to somebody.
    fn attach(&mut self, act: &str, text: &str) {
        if !text.trim().is_empty() {
            let words = Arc::make_mut(&mut self.words);
            words.acts.insert(act.to_owned(), quoted(text));
        }
    }

    /// The agent has said its last words for now.
    fn close(&mut self, at: &str, last: &str) {
        let question = question(last);
        self.end(at, Closing::Said { question });
    }

    fn end(&mut self, at: &str, how: Closing) {
        let at = at.to_owned();
        self.endings.push(Ending { at, how });
    }

    fn write(self, log: &mut Log) {
        log.words = self.words;
        log.endings = self.endings;
    }
}

/// Whether a command could not go on because there is no space left.
fn is_full(output: &str) -> bool {
    // MATCHED: what the systems themselves write. Never translate these.
    let signs = [
        "No space left on device",
        "Disk quota exceeded",
        "os error 28",
    ];
    signs.iter().any(|sign| output.contains(sign))
}

/// The words in a content that is a text or a list of blocks.
fn texts(content: &Value) -> String {
    if let Some(text) = content.as_str() {
        return text.to_owned();
    }
    let blocks = content.as_array().into_iter().flatten();
    let texts = blocks.filter_map(|block| block["text"].as_str());
    texts.collect::<Vec<_>>().join("\n")
}
