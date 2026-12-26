//! Counts what the answers in all conversations used. This is a third way
//! through the same files: the first reads titles and requests, the second what
//! was done, and both only for one project. Here it is every file, once, and
//! nothing but numbers leaves this module (ADR-0065).

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use owo_git_domain::board::Agent;
use owo_git_domain::diff::fingerprint;
use owo_git_domain::time::seconds;
use owo_git_domain::usage::talks::{Answer, Held, Portion, Program};
use owo_git_domain::work::spent::Spent;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::follow::{Mark, Way, read_on};
use super::log::{DEPTH, claude, codex, collect};
use super::{Entry, Library, entry};

/// How far a record was counted. This is kept on the disk.
#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Counted {
    size: u64,
    /// Milliseconds since 1970.
    changed: u64,
    /// Where to go on, with the check sum of what stands in front of it.
    at: u64,
    before: String,
    state: State,
}

/// What has to be known of the lines before.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct State {
    /// Empty until a line names it.
    folder: String,
    began: i64,
    /// The rest is only for Codex: this conversation, the one it works for, and
    /// the one whose beginning it repeats.
    talk: String,
    helps: Option<String>,
    source: String,
    program: Program,
    model: String,
    /// An answer was counted, so that beginning is over.
    is_under_way: bool,
    /// Somebody has chosen the usual speed, which is the one with a price.
    is_usual: bool,
}

/// One file with a conversation, or with what a helper did.
pub struct File {
    entry: Entry,
    /// Stands for its path, which nobody has to know.
    pub key: String,
}

/// What is the same for several answers: the month they are filed under, and
/// everything else.
type Same = (String, Held);

/// The answers of one file so far, each of them once.
#[derive(Default)]
struct Found(BTreeMap<Same, BTreeMap<u64, Answer>>);

impl Library {
    /// All records of an agent, the latest first. It is an error if there are
    /// some that cannot be listed.
    pub(crate) fn all_records(&self, agent: Agent) -> io::Result<Vec<File>> {
        type List = fn(&Path) -> Vec<Entry>;
        let (root, folder, list): (_, _, List) = match agent {
            Agent::Claude => (&self.places.claude, "projects", of_claude),
            Agent::Codex => (&self.places.codex, "sessions", super::codex::files),
        };
        let Some(root) = root.as_deref() else {
            return Ok(Vec::new());
        };
        if let Err(error) = std::fs::read_dir(root.join(folder))
            && error.kind() != io::ErrorKind::NotFound
        {
            return Err(error);
        }
        let mut entries = list(root);
        entries.sort_by_key(|entry| std::cmp::Reverse(entry.changed));
        let named = entries.into_iter().map(|entry| File {
            key: fingerprint(entry.path.to_string_lossy().as_bytes()),
            entry,
        });
        Ok(named.collect())
    }
}

/// Also the records of helpers, which lie beside their conversation. They stay
/// when the conversation itself is gone.
fn of_claude(root: &Path) -> Vec<Entry> {
    let mut found = super::claude::all_files(root);
    let list = |folder: &Path| std::fs::read_dir(folder).into_iter().flatten().flatten();
    for project in list(&root.join("projects")) {
        for talk in list(&project.path()) {
            // Links are not followed.
            if !talk.file_type().is_ok_and(|kind| kind.is_dir()) {
                continue;
            }
            let mut helpers: Vec<PathBuf> = Vec::new();
            collect(&talk.path().join("subagents"), DEPTH, &mut helpers);
            let helpers = helpers.into_iter();
            found.extend(helpers.filter_map(|path| entry(path, Agent::Claude)));
        }
    }
    found
}

impl File {
    pub fn is_counted(&self, known: Option<&Counted>) -> bool {
        known.is_some_and(|known| (known.size, known.changed) == self.state())
    }

    /// The conversation it is named after. Claude Code keeps a helper in
    /// `<conversation>/subagents/agent-<id>.jsonl`.
    fn talk(&self) -> &str {
        let path = &self.entry.path;
        let mut above = path.ancestors();
        let beside = above.find(|folder| folder.ends_with("subagents"));
        let talk = match beside.and_then(Path::parent) {
            Some(folder) => folder.file_name(),
            None => path.file_stem(),
        };
        talk.and_then(|name| name.to_str()).unwrap_or_default()
    }

    /// Size, and when it changed.
    fn state(&self) -> (u64, u64) {
        let changed = self.entry.changed;
        let changed = changed.and_then(|at| at.duration_since(UNIX_EPOCH).ok());
        let changed = changed.map_or(0, |since| since.as_millis() as u64);
        (self.entry.size, changed)
    }

    /// How much there is to read.
    pub fn rest(&self, known: Option<&Counted>) -> u64 {
        let read = known.map_or(0, |known| known.at);
        self.entry.size.checked_sub(read).unwrap_or(self.entry.size)
    }

    /// Reads on from `known`, or from the beginning if that no longer fits.
    /// Answers before `since` are left out. `None` if `goes_on` said no.
    pub fn count(
        &self,
        known: Option<Counted>,
        since: i64,
        goes_on: impl Fn() -> bool,
    ) -> io::Result<Option<(Vec<Portion>, Counted)>> {
        let mark = known.filter(|known| known.at > 0).map(|known| Mark {
            at: known.at,
            before: known.before,
            reader: known.state,
        });
        let mut found = Found::default();
        let talk = self.talk();
        let way = read_on(
            &self.entry.path,
            State::default(),
            mark,
            |state: &mut State, line| {
                match self.entry.agent {
                    Agent::Claude => state.claude(line, talk, &mut found),
                    Agent::Codex => state.codex(line, &mut found),
                }
                goes_on()
            },
        )?;
        let Way {
            mark, whole: true, ..
        } = way
        else {
            return Ok(None);
        };
        let (size, changed) = self.state();
        let mut counted = Counted {
            size,
            changed,
            ..Counted::default()
        };
        if let Some(mark) = mark {
            counted.at = mark.at;
            counted.before = mark.before;
            counted.state = mark.reader;
        }
        Ok(Some((found.portions(since), counted)))
    }
}

impl Found {
    fn add(&mut self, held: Held, id: &str, at: &str, spent: &Spent) {
        let Some(when) = seconds(at) else { return };
        // Not an answer. Codex, for example, also reports how full a
        // conversation is, and then only a sum is above zero.
        if *spent == Spent::default() {
            return;
        }
        let answer = Answer::new(id, when, spent);
        // The first seven letters are the month, in UTC like the files.
        let month = at.get(..7).unwrap_or_default().to_owned();
        let known = self.0.entry((month, held)).or_default();
        let old = known.entry(answer.0).or_insert(answer);
        old.merge(&answer);
    }

    fn portions(self, since: i64) -> Vec<Portion> {
        let portions = self.0.into_iter().filter_map(|((_, held), answers)| {
            let answers = answers.into_values().filter(|answer| answer.1 >= since);
            let answers: Vec<Answer> = answers.collect();
            let at = answers.iter().map(|answer| answer.1).min()?;
            Some(Portion { at, held, answers })
        });
        portions.collect()
    }
}

/// A line of Claude Code. What was said is skipped without being kept.
#[derive(Deserialize)]
struct Line {
    #[serde(rename = "type", default)]
    kind: String,
    #[serde(default)]
    timestamp: String,
    #[serde(default, rename = "sessionId")]
    talk: Option<String>,
    #[serde(default)]
    uuid: Option<String>,
    #[serde(default)]
    cwd: Option<String>,
    #[serde(default)]
    entrypoint: Option<String>,
    /// Written by the program instead of an answer.
    #[serde(default, rename = "isApiErrorMessage")]
    failed: Option<bool>,
    #[serde(default)]
    message: Option<Message>,
}

#[derive(Default, Deserialize)]
#[serde(default)]
struct Message {
    id: Option<String>,
    model: Option<String>,
    usage: Value,
}

impl State {
    fn begin(&mut self, folder: &str, at: &str) {
        if self.folder.is_empty() {
            self.folder = folder.to_owned();
        }
        if self.began == 0 {
            self.began = seconds(at).unwrap_or(0);
        }
    }

    /// `file` is the conversation the file is named after.
    fn claude(&mut self, line: &str, file: &str, found: &mut Found) {
        // Most of a file is output of tools. That is not even parsed.
        if !self.folder.is_empty() && !line.contains("\"type\":\"assistant\"") {
            return;
        }
        let Ok(line) = serde_json::from_str::<Line>(line) else {
            return;
        };
        self.begin(line.cwd.as_deref().unwrap_or_default(), &line.timestamp);
        let message = line.message.unwrap_or_default();
        let model = message.model.unwrap_or_default();
        let is_real = line.kind == "assistant" && line.failed != Some(true);
        if !is_real || matches!(&*model, "" | "<synthetic>") {
            return;
        }
        let Some(spent) = claude::spent(&message.usage) else {
            return;
        };
        let Some(id) = message.id.or(line.uuid) else {
            return;
        };
        let usual = |name: &str| {
            let kind = message.usage[name].as_str();
            kind.is_none_or(|kind| kind == "standard")
        };
        let held = Held {
            began: self.began,
            talk: file.to_owned(),
            helps: None,
            folder: self.folder.clone(),
            project: None,
            program: Program::of_claude(line.entrypoint.as_deref().unwrap_or_default()),
            model,
            unpriced: !(usual("speed") && usual("service_tier")),
        };
        // A copied line can keep the name of the conversation it comes from.
        // Either of them can be one of our tasks.
        if let Some(talk) = line.talk.filter(|talk| talk != file) {
            let held = Held {
                talk,
                ..held.clone()
            };
            found.add(held, &id, &line.timestamp, &spent);
        }
        found.add(held, &id, &line.timestamp, &spent);
    }

    fn codex(&mut self, line: &str, found: &mut Found) {
        let signs = [
            "\"session_meta\"",
            "\"turn_context\"",
            "\"token_count\"",
            "\"thread_settings_applied\"",
        ];
        if !signs.iter().any(|sign| line.contains(sign)) {
            return;
        }
        let Ok(event) = serde_json::from_str::<Value>(line) else {
            return;
        };
        let at = event["timestamp"].as_str().unwrap_or_default();
        let payload = &event["payload"];
        match event["type"].as_str().unwrap_or_default() {
            "session_meta" => self.meta(payload, at),
            "turn_context" => {
                let model = payload["model"].as_str().unwrap_or_default();
                self.model = model.to_owned();
            }
            _ => match payload["type"].as_str().unwrap_or_default() {
                "token_count" => self.answered(&payload["info"], at, found),
                "thread_settings_applied" => self.settled(payload),
                _ => {}
            },
        }
    }

    /// The only line that names the speed, and it is only written when somebody
    /// changes a setting (`thread_settings.rs` of Codex, 2026-12-26). Without a
    /// name, the model can have another speed of its own.
    fn settled(&mut self, payload: &Value) {
        let whose = payload["thread_id"].as_str().unwrap_or(&self.source);
        if whose == self.talk {
            let speed = &payload["thread_settings"]["service_tier"];
            self.is_usual = speed.as_str() == Some("default");
        }
    }

    /// A copy begins with a line of its own, and then repeats what it was
    /// copied from, with the first line of that. So the last of them names the
    /// conversation in which the repeated answers were given.
    fn meta(&mut self, meta: &Value, at: &str) {
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let Some(id) = text(&meta["id"]) else { return };
        if !self.is_under_way {
            let copied = text(&meta["forked_from_id"]);
            self.source = copied.unwrap_or_else(|| id.clone());
        }
        if !self.talk.is_empty() {
            return;
        }
        self.begin(meta["cwd"].as_str().unwrap_or_default(), at);
        let source = &meta["source"];
        let spawned = &source["subagent"]["thread_spawn"]["parent_thread_id"];
        let helps = text(&meta["parent_thread_id"]).or(text(spawned));
        self.helps = helps.filter(|parent| *parent != id);
        let name = |value: &Value| value.as_str().unwrap_or_default().to_owned();
        self.program = Program::of_codex(&name(source), &name(&meta["originator"]));
        self.talk = id;
    }

    /// The sum of all answers so far tells one from the others. It is repeated
    /// whenever the limits change, and in copies.
    fn answered(&mut self, info: &Value, at: &str, found: &mut Found) {
        let total = &info["total_token_usage"];
        if !total.is_object() || self.talk.is_empty() {
            return;
        }
        let spent = codex::spent(&info["last_token_usage"]);
        self.is_under_way |= spent != Spent::default();
        let sum = |name: &str| total[name].as_u64().unwrap_or(0);
        let (sent, cached) = (sum("input_tokens"), sum("cached_input_tokens"));
        let id = format!("{}\n{sent}:{cached}:{}", self.source, sum("output_tokens"));
        let held = Held {
            began: self.began,
            talk: self.talk.clone(),
            helps: self.helps.clone(),
            folder: self.folder.clone(),
            project: None,
            program: self.program,
            model: self.model.clone(),
            unpriced: !self.is_usual,
        };
        found.add(held, &id, at, &spent);
    }
}
