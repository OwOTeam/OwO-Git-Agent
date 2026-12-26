//! Scripts of Codex while they run. What has ended is told by a line of its own
//! ([`super::items`]), which counts more than the script: that only says what
//! was meant to run. So a script stands in the acts while nothing else tells of
//! it, and for good only in records without such lines.

use std::collections::{HashMap, HashSet};

use owo_git_domain::work::commits::{Made, made};
use owo_git_domain::work::{End, What};
use serde_json::Value;

use super::super::{Acts, texts};
use super::sessions::Left;
use super::when::millis;

/// One script, from its call until it is over.
#[derive(Clone)]
struct Cell {
    id: String,
    from: String,
    /// The agent has the word again, and asks for the rest by this number.
    number: Option<String>,
    /// What it calls in any case, and nothing else has told of yet.
    meant: Vec<What>,
    /// It calls nothing else, so its answer is the one of this call.
    single: bool,
    /// When the last thing in it was over that something else tells of.
    since: Option<String>,
    /// It has given back something, but not that it is over.
    spoke: bool,
}

/// A command that only a script tells of, until its own line comes after all.
#[derive(Clone)]
struct Guess {
    act: String,
    /// In milliseconds since 1970, like `to`.
    from: i64,
    to: i64,
}

#[derive(Default, Clone)]
pub struct Cells {
    open: Vec<Cell>,
    /// Every script. Records can say a call twice.
    seen: HashSet<String>,
    /// Calls that ask for the rest of a script, with its number.
    waits: HashMap<String, String>,
    guesses: Vec<Guess>,
    /// Commands that can go on, since the agent did something last.
    pub left: Vec<Left>,
    /// This record has a line of its own for every command that is over.
    pub hears: bool,
    /// It had none for some commands, so nobody knows how they went on.
    pub unsaid: bool,
}

/// What Codex says about a script in the first line of its answer.
pub enum Answer {
    /// It still runs, under this number.
    Runs(String),
    Over(End),
}

pub fn answer(text: &str) -> Option<Answer> {
    // MATCHED: what Codex itself writes. Never translate these.
    let first = text.lines().next()?;
    if let Some(number) = first.strip_prefix("Script running with cell ID ") {
        return Some(Answer::Runs(number.trim().to_owned()));
    }
    let end = match first {
        "Script completed" => End::Done,
        "Script failed" => End::Failed,
        "Script terminated" => End::Stopped,
        _ => return None,
    };
    Some(Answer::Over(end))
}

/// What is known when a script is over.
pub struct Over<'a> {
    pub at: &'a str,
    /// What it gave back.
    pub output: &'a Value,
}

impl Cells {
    /// `since` is set if something in it is already told.
    pub fn begin(
        &mut self,
        id: &str,
        at: &str,
        meant: Vec<What>,
        single: bool,
        since: Option<String>,
    ) {
        self.seen.insert(id.to_owned());
        self.open.push(Cell {
            id: id.to_owned(),
            from: at.to_owned(),
            number: None,
            meant,
            single,
            since,
            spoke: false,
        });
    }

    pub fn wait(&mut self, call: &str, number: String) {
        self.waits.insert(call.to_owned(), number);
    }

    fn place(&self, call: &str) -> Option<usize> {
        let number = self.waits.get(call);
        let waits = |cell: &Cell| number.is_some() && cell.number.as_ref() == number;
        self.open
            .iter()
            .position(|cell| cell.id == call || waits(cell))
    }

    pub fn has_seen(&self, call: &str) -> bool {
        self.seen.contains(call)
    }

    /// Whether this call runs a script or waits for one.
    pub fn knows(&self, call: &str) -> bool {
        self.waits.contains_key(call) || self.place(call).is_some()
    }

    /// A script can say something before it is over.
    pub fn spoke(&mut self, call: &str) {
        if let Some(place) = self.place(call) {
            self.open[place].spoke = true;
        }
    }

    pub fn answered(&mut self, acts: &mut Acts, call: &str, answer: Answer, over: &Over) {
        let place = self.place(call);
        self.waits.remove(call);
        let Some(place) = place else { return };
        match answer {
            Answer::Runs(number) => self.open[place].number = Some(number),
            Answer::Over(end) => {
                let cell = self.open.remove(place);
                self.close(acts, cell, end, over);
            }
        }
    }

    /// The agent does something else, so it has had every answer.
    pub fn go_on(&mut self, acts: &mut Acts, at: &str) {
        self.left.clear();
        let is_lost = |cell: &mut Cell| cell.spoke && cell.number.is_none();
        let lost: Vec<Cell> = self.open.extract_if(.., is_lost).collect();
        for cell in lost {
            self.give_up(acts, cell, End::Unclear, at);
        }
    }

    /// The user stopped the agent, and its scripts with it.
    pub fn stop(&mut self, acts: &mut Acts, at: &str) {
        for cell in std::mem::take(&mut self.open) {
            self.give_up(acts, cell, End::Stopped, at);
        }
    }

    fn give_up(&mut self, acts: &mut Acts, cell: Cell, end: End, at: &str) {
        let output = &Value::Null;
        self.close(acts, cell, end, &Over { at, output });
    }

    fn close(&mut self, acts: &mut Acts, cell: Cell, end: End, over: &Over) {
        let from = cell.since.as_ref().unwrap_or(&cell.from);
        let mut notes = Notes::of(&cell.id);
        let mut is_told = cell.since.is_some();
        for (index, what) in cell.meant.iter().enumerate() {
            // Nobody knows how far a script came that was not completed.
            if end != End::Done && index > 0 {
                break;
            }
            let What::Ran { command, .. } = what else {
                // A line of its own tells of these in every version. Without
                // one, they have never begun.
                if !matches!(what, What::Edited { .. } | What::Called { .. }) {
                    is_told = true;
                    notes.add(acts, from, over.at, what.clone(), end);
                }
                continue;
            };
            is_told = true;
            let mut left = Left {
                act: None,
                what: what.clone(),
                from: from.clone(),
            };
            // A line that is missing comes later: it still runs.
            if !self.hears || end != End::Done {
                let code = code_in(over.output).filter(|_| cell.single);
                let ended = match (end, code) {
                    (End::Stopped, _) => End::Stopped,
                    (End::Done, Some(0)) => End::Done,
                    (End::Done, Some(_)) => End::Failed,
                    _ => End::Unclear,
                };
                let act = notes.add(acts, from, over.at, what.clone(), ended);
                if !self.hears {
                    self.unsaid = true;
                    notes.commits(acts, &act, over.at, made(command, &said_in(over.output)));
                }
                if let (Some(from), Some(to)) = (millis(&cell.from), millis(over.at)) {
                    let act = act.clone();
                    self.guesses.push(Guess { act, from, to });
                }
                left.act = Some(act);
            }
            self.left.push(left);
        }
        if !is_told {
            self.unsaid |= !self.hears;
            notes.add(acts, from, over.at, unnamed(), end);
        }
    }

    /// A command is over. Returns what stood for it until now, after its script
    /// was closed.
    pub fn stood(&mut self, acts: &Acts, command: &str, from: i64) -> Option<String> {
        let is_it = |guess: &Guess| {
            let what = acts.look(&guess.act).map(|act| &act.what);
            let is_same =
                matches!(what, Some(What::Ran { command: known, .. }) if known == command);
            is_same && (guess.from..=guess.to).contains(&from)
        };
        let place = self.guesses.iter().position(is_it)?;
        Some(self.guesses.remove(place).act)
    }

    /// Something is over that began at `from`, and one of the scripts that
    /// still run has called it.
    pub fn told(&mut self, what: &What, from: i64, to: &str) {
        let is_it = |meant: &What| match (meant, what) {
            (What::Ran { command: a, .. }, What::Ran { command: b, .. }) => a == b,
            // The name of a server is written in two ways.
            (What::Called { tool: a, .. }, What::Called { tool: b, .. }) => a == b,
            (What::Edited { .. }, What::Edited { .. }) => true,
            _ => false,
        };
        let holds = |cell: &Cell| cell.meant.iter().position(is_it);
        let had_begun = |cell: &Cell| millis(&cell.from).is_some_and(|at| at <= from);
        let mut cells = self.open.iter_mut().filter(|cell| had_begun(cell));
        // If its words were only known while it ran, it is the latest.
        let Some(first) = cells.next() else { return };
        let mut cell = first;
        for next in cells {
            if holds(cell).is_none() {
                cell = next;
            }
        }
        if let Some(index) = holds(cell) {
            cell.meant.remove(index);
        }
        cell.since = Some(to.to_owned());
    }

    /// Adds what runs right now, as far as the scripts say it. Whoever reads on
    /// in the file later has none of this.
    pub fn show(self, acts: &mut Acts) {
        for cell in self.open {
            let what = cell.meant.into_iter().next().unwrap_or_else(unnamed);
            let (id, from) = match cell.since {
                Some(since) => (format!("{}:next", cell.id), since),
                None => (cell.id, cell.from),
            };
            acts.begin(&id, &from, what);
            if cell.number.is_some() {
                acts.go_on(&id);
            }
        }
    }
}

/// The acts of one script. The first has the id of its call.
struct Notes<'a> {
    call: &'a str,
    count: usize,
    commits: HashSet<String>,
}

impl<'a> Notes<'a> {
    fn of(call: &'a str) -> Self {
        Notes {
            call,
            count: 0,
            commits: HashSet::new(),
        }
    }

    fn add(&mut self, acts: &mut Acts, from: &str, to: &str, what: What, end: End) -> String {
        let id = match self.count {
            0 => self.call.to_owned(),
            count => format!("{}:{count}", self.call),
        };
        self.count += 1;
        acts.begin(&id, from, what);
        acts.end(&id, to, end);
        id
    }

    /// All commands of a script share what it gave back.
    fn commits(&mut self, acts: &mut Acts, act: &str, at: &str, made: Vec<Made>) {
        for Made { commit, branch } in made {
            if self.commits.insert(commit.clone()) {
                let id = format!("{act}:{commit}");
                acts.note(id, at, What::Committed { commit, branch });
            }
        }
    }
}

/// A script of which nobody can say what it does.
fn unnamed() -> What {
    What::Other {
        name: "exec".to_owned(),
    }
}

/// Scripts can pass on all that a call gave back, packed into a text.
fn packed(output: &Value) -> Vec<Value> {
    let blocks = output.as_array().into_iter().flatten();
    let texts = blocks.filter_map(|block| block["text"].as_str());
    let texts = output.as_str().into_iter().chain(texts);
    texts
        .filter_map(|text| serde_json::from_str(text).ok())
        .collect()
}

fn code_in(output: &Value) -> Option<i64> {
    let mut packed = packed(output).into_iter();
    packed.find_map(|answer| answer["exit_code"].as_i64())
}

fn said_in(output: &Value) -> String {
    let mut said = texts(output);
    for answer in packed(output) {
        if let Some(text) = answer["output"].as_str() {
            said.push('\n');
            said.push_str(text);
        }
    }
    said
}
