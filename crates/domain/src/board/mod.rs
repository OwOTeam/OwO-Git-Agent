//! The board of a project: what was started, what is left and what was only
//! mentioned, collected from conversations with coding agents.
//!
//! The steps are: [`find`] turns conversations into findings, [`merge`] brings
//! them into the saved board without undoing what the user changed, [`lookup`]
//! recognises what was there before, and [`summary`] lets a model tidy up.
//! [`rest`] keeps the file readable for version 0.1.0. [`labels`] and [`order`]
//! are what the user decides about the cards. [`trash`] keeps conversations
//! away that came to nothing.

mod advice;
pub mod find;
mod finished;
mod given;
mod heading;
pub mod labels;
pub mod leftover;
pub mod likeness;
pub mod lookup;
pub mod mention;
pub mod merge;
pub mod naming;
mod open;
pub mod order;
pub mod paper;
mod plain;
pub mod question;
mod relabel;
mod reply;
pub mod rest;
pub mod shelf;
pub mod summary;
pub mod title;
pub mod transcript;
pub mod trash;
mod wording;

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use labels::LabelEdit;
use order::{Rule, Suggestion};
use trash::{Course, Trashed};

/// The program a conversation was held with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Agent {
    Claude,
    Codex,
}

/// One conversation, reduced to what the board needs. Times are RFC 3339 in
/// UTC, so they can be compared as text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Talk {
    pub agent: Agent,
    pub id: String,
    /// As shown in the agent's own list, with marks such as `[done]`.
    pub title: String,
    pub requests: Vec<Ask>,
    pub offers: Vec<Offer>,
    pub updated_at: String,
    pub course: Course,
}

impl Talk {
    /// The requests in the user's own words.
    pub fn own_requests(&self) -> impl Iterator<Item = &Ask> {
        self.requests.iter().filter(|ask| !ask.summary)
    }

    /// How the conversation begins, if possible in the user's own words.
    pub fn opening(&self) -> &str {
        let first = self.own_requests().next().or(self.requests.first());
        first.map_or(&self.course.command, |ask| &ask.text)
    }
}

/// One request of the user and what became of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ask {
    pub at: String,
    pub text: String,
    /// The agent wrote it: a summary of what came before. It can only stand at
    /// the beginning and names the card, but these are not the user's words.
    pub summary: bool,
    /// The last state of the agent's own task list.
    pub steps: Vec<Step>,
    /// The closing words of the agent. Empty while it still works.
    pub reply: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub text: String,
    pub done: bool,
}

/// Work the agent proposed to do separately.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub at: String,
    pub title: String,
    pub note: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Idea,
    Planned,
    Doing,
    /// The agent is done, and the user still has to check it.
    Review,
    Done,
    /// Over, and put away so that it takes no place among what is done.
    Archived,
    /// Decided against. Kept, so that the same idea is recognised later.
    Dropped,
}

impl Stage {
    /// Whether there is still something to do.
    pub fn is_open(self) -> bool {
        !matches!(self, Stage::Done | Stage::Archived | Stage::Dropped)
    }
}

/// Where a card comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Written down by the user.
    Manual,
    /// Stands for a conversation.
    Talk,
    /// Something a conversation left open.
    Leftover,
    /// Written by a model.
    Model,
    /// Read from a plan or a to-do list in the project.
    File,
}

/// Why a card is where it is. The interface has a sentence for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    /// The title of the conversation says so.
    Marked,
    /// The title says that something has to happen elsewhere first.
    Waiting,
    /// The title says that the work rests.
    Paused,
    /// The agent finished its last answer and its task list.
    Answered,
    /// The task list has open steps.
    StepsLeft,
    /// The agent is still working, or was interrupted.
    Unanswered,
    /// Open, and nothing happened for days.
    Resting,
    /// The agent named it as not done.
    Mentioned,
    /// The agent proposed it, and nobody started it.
    Offered,
    /// The user put it off.
    Postponed,
    /// It was open, and a later request or commit deals with it.
    TakenUp,
    /// Its box in the file is not ticked.
    Listed,
    /// Its box, or every box of the plan, is ticked.
    Ticked,
    /// Some boxes of the plan are ticked.
    Begun,
    /// The file has no boxes, so the user has to say where it belongs.
    Unsorted,
}

/// The place of a card in a file of the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paper {
    pub path: String,
    /// Of the box, counted from one. `None` if the card stands for the file.
    pub line: Option<usize>,
    /// How many boxes of the file are ticked, and how many there are.
    pub done: usize,
    pub all: usize,
}

/// One of the old ticked boxes that share a card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub agent: Agent,
    pub talk: String,
    pub title: String,
    pub at: String,
    /// The words the card is based on.
    pub quote: String,
}

/// What the rules or a model know about one piece of work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub id: String,
    pub title: String,
    pub note: String,
    pub stage: Stage,
    pub origin: Origin,
    pub reason: Option<Reason>,
    pub labels: Vec<String>,
    /// How important its marks say it is, apart from the labels.
    pub weight: u8,
    pub open_steps: Vec<String>,
    pub sources: Vec<Source>,
    pub file: Option<Paper>,
    pub unsorted: bool,
    /// What it stands for, if it is the card for the old ticks of a file.
    pub finished: Vec<Entry>,
    pub at: String,
}

/// Everything a scan found out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Findings {
    pub open: Vec<Finding>,
    /// Ids of leftovers that were taken up. They appear only on cards the user
    /// already works with.
    pub settled: Vec<String>,
    /// What version 0.1.0 would have called them, by id.
    pub former: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Card {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub note: String,
    pub stage: Stage,
    pub origin: Origin,
    #[serde(default)]
    pub reason: Option<Reason>,
    /// What the mark in front of the title says besides the state.
    #[serde(default)]
    pub labels: Vec<String>,
    #[serde(default)]
    pub open_steps: Vec<String>,
    #[serde(default)]
    pub sources: Vec<Source>,
    #[serde(default)]
    pub file: Option<Paper>,
    /// Waits above the columns until the user moves it into one.
    #[serde(default)]
    pub unsorted: bool,
    /// The user changed it, so only news from the conversation may move it.
    #[serde(default)]
    pub edited: bool,
    /// Where the rules would have put it when the user moved it.
    #[serde(default)]
    pub found_stage: Option<Stage>,
    /// The card of a model that stands for this one.
    #[serde(default)]
    pub merged_into: Option<String>,
    pub updated_at: String,
    /// Not part of the first file: version 0.1.0 would refuse it.
    #[serde(skip)]
    pub more: CardMore,
}

/// What came after version 0.1.0. See ADR-0033.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CardMore {
    /// When it was put into the archive. Later news is worth a hint.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archived_at: Option<String>,
    /// Something happened since then.
    #[serde(skip_serializing_if = "is_default")]
    pub news: bool,
    /// The board saw it open before it was ticked, so it keeps its own card.
    #[serde(skip_serializing_if = "is_default")]
    pub watched: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub finished: Vec<Entry>,
    /// How important the marks say it is, apart from the labels.
    #[serde(skip_serializing_if = "is_default")]
    pub marked: u8,
    /// How important the user says it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub weight: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub labels: Option<LabelEdit>,
    /// Its words by the rules, once the user or a model changed something.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub given: Option<Entry>,
}

/// Keeps empty things out of the file.
fn is_default<T: Default + PartialEq>(value: &T) -> bool {
    *value == T::default()
}

/// What a model wrote about the project as a whole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overview {
    pub text: String,
    pub at: String,
    /// Conversations that did not fit into the request.
    pub left_out: usize,
}

/// The saved board of one project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Board {
    pub cards: Vec<Card>,
    pub scanned_at: Option<String>,
    /// Conversations found by the last scan.
    pub talks: usize,
    pub overview: Option<Overview>,
    /// Conversations held in the folder above the project.
    pub above: Above,
    /// Files the user decided about: whether they are read.
    pub files: BTreeMap<String, bool>,
    /// The plans and lists that the last scan found.
    pub shelf: Vec<Listed>,
    /// Not part of the first file, like that of a card.
    #[serde(skip)]
    pub more: BoardMore,
}

/// What came after version 0.1.0. See ADR-0033.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BoardMore {
    /// The rules the last scan went by, see [`merge::RULES`].
    pub rules: u32,
    /// How the cards are sorted.
    #[serde(skip_serializing_if = "is_default")]
    pub order: Rule,
    /// Ids in the order of the user. New cards are missing until they are moved.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub mine: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suggested: Option<Suggestion>,
    /// Conversations that came to nothing, as the last scan saw them.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub trash: Vec<Trashed>,
    /// Conversations the user took out of the trash. They stay out.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub put_back: BTreeSet<String>,
}

/// A file the board can read, and whether it does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    pub path: String,
    pub used: bool,
}

/// People often keep several repositories of one product in a folder and talk
/// to the agent there.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Above {
    /// The user's decision. `None` leaves it to the program.
    pub wanted: Option<bool>,
    pub used: bool,
    pub talks: usize,
}

/// Cuts a text for display. Never inside a character.
pub(crate) fn shorten(text: &str, max_chars: usize) -> String {
    let text = text.trim();
    match text.char_indices().nth(max_chars) {
        Some((cut, _)) => format!("{}…", text[..cut].trim_end()),
        None => text.to_owned(),
    }
}
