//! What was used in conversations that agents have written down on this
//! computer. The ledger only knows what this program has asked for, so this is
//! a second count beside it (ADR-0065). Only for a whole project, the tokens of
//! both are added up: see [`super::project`].
//!
//! An answer is known by its number. It counts once, however many records it
//! stands in, and reading the same record again changes nothing.

mod in_project;

use std::collections::{BTreeMap, BTreeSet, HashMap};

pub use in_project::Own;
use serde::{Deserialize, Serialize};

use super::{Sum, Tokens};
use crate::board::Agent;
use crate::diff::fingerprint;
use crate::time::rfc3339;
use crate::work::spent::Spent;

/// What a conversation was held with, as far as its record says so.
#[derive(
    Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Program {
    Terminal,
    Desktop,
    /// An extension of an editor.
    Editor,
    /// Another program that lets the agent work, such as a script.
    Script,
    /// Also what a later version writes down and this one does not know.
    #[default]
    #[serde(other)]
    Unknown,
}

impl Program {
    /// Whether a task of this program can have been held with it. Older records
    /// do not say with what.
    fn is_of_tasks(self) -> bool {
        matches!(self, Program::Script | Program::Unknown)
    }

    /// By the `entrypoint` of Claude Code.
    pub fn of_claude(entrypoint: &str) -> Self {
        // MATCHED: names that Claude Code writes. Never translate these.
        match entrypoint {
            "cli" => Program::Terminal,
            "claude-desktop" | "claude-desktop-3p" | "local-agent" => Program::Desktop,
            "claude-vscode" => Program::Editor,
            "sdk-cli" | "sdk-ts" | "sdk-py" => Program::Script,
            _ => Program::Unknown,
        }
    }

    /// By the `source` and the `originator` of Codex. The desktop program and
    /// the extension have the same source.
    pub fn of_codex(source: &str, originator: &str) -> Self {
        // MATCHED: names that Codex writes. Never translate these.
        let originator = originator.to_ascii_lowercase();
        match source {
            "cli" => Program::Terminal,
            "exec" => Program::Script,
            _ if originator.contains("desktop") => Program::Desktop,
            "vscode" if originator.contains("vscode") => Program::Editor,
            _ => Program::Unknown,
        }
    }
}

/// What the answers of one portion have in common. The order decides whose an
/// answer is that stands in several records: the conversation that began first.
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Held {
    /// When the record begins, in seconds.
    pub began: i64,
    /// Id of the conversation.
    pub talk: String,
    /// Id of the one it works for. Only Codex keeps helpers as conversations.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub helps: Option<String>,
    /// Where the conversation was begun.
    pub folder: String,
    #[serde(default)]
    pub program: Program,
    pub model: String,
    /// The price in the list does not hold: it was answered faster or cheaper
    /// than usual, or nobody says whether it was.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unpriced: bool,
    /// The project of that folder when it was read. A work tree can be gone
    /// later, and then nothing else says to whom it belonged. It stands last,
    /// because it says nothing about which conversation this is.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project: Option<String>,
}

fn is_false(value: &bool) -> bool {
    !value
}

/// One answer: its number, when it was given in seconds, and its tokens: input,
/// output, read from the cache, written to it for five minutes and for an hour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answer(pub u64, pub i64, pub [u64; 5]);

impl Answer {
    pub fn new(id: &str, at: i64, spent: &Spent) -> Self {
        let number = u64::from_str_radix(&fingerprint(id.as_bytes()), 16);
        let Spent {
            input,
            output,
            cache_read,
            cache_short,
            cache_long,
            ..
        } = *spent;
        let tokens = [input, output, cache_read, cache_short, cache_long];
        Answer(number.unwrap_or_default(), at, tokens)
    }

    /// The same answer, seen once more. Its numbers only grow while it is
    /// written. Returns whether that said something new.
    pub fn merge(&mut self, other: &Answer) -> bool {
        let before = *self;
        self.1 = self.1.min(other.1);
        for (own, other) in self.2.iter_mut().zip(other.2) {
            *own = (*own).max(other);
        }
        *self != before
    }

    /// Its tokens, and what it would have cost through the API. `None` if there
    /// is no price for it.
    fn measured(&self, agent: Agent, held: &Held) -> (Tokens, Option<u64>) {
        let [input, output, cache_read, cache_short, cache_long] = self.2;
        let spent = Spent {
            input,
            output,
            cache_read,
            cache_short,
            cache_long,
            estimated: false,
        };
        let cost = spent.cost(agent, &held.model, self.1);
        let tokens = Tokens {
            input,
            cached: cache_read,
            cache_write: cache_short + cache_long,
            output,
        };
        (tokens, cost.filter(|_| !held.unpriced))
    }
}

/// Answers of one conversation within one month, as they are written down.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Portion {
    /// One of the answers was given then. It decides about the file.
    pub at: i64,
    #[serde(flatten)]
    pub held: Held,
    pub answers: Vec<Answer>,
}

struct Known {
    answer: Answer,
    /// Of the first of its conversations, and in which one that is.
    first: (i64, usize),
    /// All conversations it stands in.
    holders: Vec<usize>,
}

/// All answers of one agent, each of them once.
#[derive(Default)]
pub struct Answers {
    held: Vec<Held>,
    /// Without the project.
    places: HashMap<Held, usize>,
    known: HashMap<u64, Known>,
}

/// Which answers to add up.
pub struct Wanted<'a> {
    pub agent: Agent,
    /// Seconds. The end does not belong to it.
    pub from: i64,
    pub to: i64,
    /// Minutes the clock of the user is ahead of UTC.
    pub offset: i64,
    /// Conversations of tasks of this program. The ledger has what they used.
    pub tasks: &'a BTreeSet<String>,
}

/// Added up in several ways. `cost` is what the same would have cost through
/// the API. Nobody has paid it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TalkReport {
    pub total: Sum,
    pub days: BTreeMap<String, Sum>,
    pub models: BTreeMap<(Agent, String), Sum>,
    /// By what `owner` said.
    pub projects: BTreeMap<String, Sum>,
    pub programs: BTreeMap<(Agent, Program), Sum>,
}

impl Answers {
    pub fn len(&self) -> usize {
        self.known.len()
    }

    pub fn is_empty(&self) -> bool {
        self.known.is_empty()
    }

    /// Where the conversations were begun, each folder once.
    pub fn folders(&self) -> BTreeSet<&str> {
        self.held.iter().map(|held| &*held.folder).collect()
    }

    /// Returns what was not known yet, which is all that has to be written down.
    pub fn add(&mut self, mut portion: Portion) -> Option<Portion> {
        let (place, has_learned) = self.place(&portion.held);
        let Answers { held, known, .. } = self;
        portion.answers.retain(|answer| {
            let Some(old) = known.get_mut(&answer.0) else {
                let new = Known {
                    answer: *answer,
                    first: (answer.1, place),
                    holders: vec![place],
                };
                known.insert(answer.0, new);
                return true;
            };
            let (at, first) = old.first;
            if (answer.1, &held[place]) < (at, &held[first]) {
                old.first = (answer.1, place);
            }
            let is_elsewhere = !old.holders.contains(&place);
            if is_elsewhere {
                old.holders.push(place);
            }
            old.answer.merge(answer) || is_elsewhere || has_learned
        });
        (!portion.answers.is_empty()).then_some(portion)
    }

    /// Also whether the project of a known conversation is only known now. Once
    /// known, it stays: the folder may be gone when the record is read again.
    fn place(&mut self, held: &Held) -> (usize, bool) {
        let nameless = Held {
            project: None,
            ..held.clone()
        };
        if let Some(place) = self.places.get(&nameless) {
            let known = &mut self.held[*place].project;
            let has_learned = known.is_none() && held.project.is_some();
            if has_learned {
                known.clone_from(&held.project);
            }
            return (*place, has_learned);
        }
        let place = self.held.len();
        self.places.insert(nameless, place);
        self.held.push(held.clone());
        (place, false)
    }

    /// Adds what is wanted to a report. `owner` names the project.
    pub fn tell(&self, wanted: &Wanted, owner: impl Fn(&Held) -> String, report: &mut TalkReport) {
        let ours = self.ours(wanted.agent, wanted.tasks);
        let owners: Vec<String> = self.held.iter().map(owner).collect();
        for Known {
            answer,
            first,
            holders,
        } in self.known.values()
        {
            let at = answer.1;
            let is_wanted = (wanted.from..wanted.to).contains(&at);
            if !is_wanted || holders.iter().any(|place| ours[*place]) {
                continue;
            }
            let held = &self.held[first.1];
            let (tokens, cost) = answer.measured(wanted.agent, held);
            let day = rfc3339(at + wanted.offset * 60)[..10].to_owned();
            let model = (wanted.agent, held.model.clone());
            let program = (wanted.agent, held.program);
            let project = owners[first.1].clone();
            for sum in [
                &mut report.total,
                report.days.entry(day).or_default(),
                report.models.entry(model).or_default(),
                report.projects.entry(project).or_default(),
                report.programs.entry(program).or_default(),
            ] {
                sum.add(&tokens, cost);
            }
        }
    }

    /// Where the ledger has what was used: in conversations of tasks, and of
    /// helpers that they have sent out. Somebody can go on with such a
    /// conversation in a terminal (ADR-0076).
    ///
    /// With Codex, the next turn of the task reports the sum of the whole
    /// conversation, that part included. So all of it is left to the ledger, and
    /// is missing until then. Turns of Claude Code are counted without that
    /// part, so it belongs to the conversations outside.
    fn ours(&self, agent: Agent, tasks: &BTreeSet<String>) -> Vec<bool> {
        let helps = self.helps();
        let is_ours = |held: &Held| {
            let can_be = agent == Agent::Codex || held.program.is_of_tasks();
            can_be && above(held, &helps).any(|talk| tasks.contains(talk))
        };
        self.held.iter().map(is_ours).collect()
    }

    /// For whom each helper works.
    fn helps(&self) -> HashMap<&String, &String> {
        let helps = self.held.iter();
        let helps = helps.filter_map(|held| Some((&held.talk, held.helps.as_ref()?)));
        helps.collect()
    }
}

/// A conversation, the one it works for, and so on.
fn above<'a>(
    held: &'a Held,
    helps: &HashMap<&String, &'a String>,
) -> impl Iterator<Item = &'a String> {
    let next = |talk: &&'a String| helps.get(*talk).copied();
    // A damaged record could lead in a circle.
    std::iter::successors(Some(&held.talk), next).take(8)
}

#[cfg(test)]
mod tests;
