//! The board of a project: what was started, what is left and what was only
//! mentioned, collected from conversations with coding agents.
//!
//! The steps are: [`find`] turns conversations into findings, [`merge`] brings
//! them into the saved board without undoing what the user changed, [`lookup`]
//! recognises what was there before, and [`summary`] lets a model tidy up.

pub mod find;
pub mod leftover;
pub mod likeness;
pub mod lookup;
pub mod merge;
mod open;
pub mod question;
pub mod summary;
pub mod title;
pub mod transcript;

use serde::{Deserialize, Serialize};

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
}

/// One request of the user and what became of it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ask {
    pub at: String,
    pub text: String,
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
    Done,
    /// Decided against. Kept, so that the same idea is recognised later.
    Dropped,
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
    pub open_steps: Vec<String>,
    pub sources: Vec<Source>,
    pub at: String,
}

/// Everything a scan found out.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Findings {
    pub open: Vec<Finding>,
    /// Ids of leftovers that were taken up. They appear only on cards the user
    /// already works with.
    pub settled: Vec<String>,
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
    #[serde(default)]
    pub open_steps: Vec<String>,
    #[serde(default)]
    pub sources: Vec<Source>,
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
