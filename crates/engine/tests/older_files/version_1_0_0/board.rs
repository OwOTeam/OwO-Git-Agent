//! The three files of a board.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::work::Agent;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Board {
    pub cards: Vec<Card>,
    pub scanned_at: Option<String>,
    pub talks: usize,
    pub overview: Option<Overview>,
    pub above: Above,
    pub files: BTreeMap<String, bool>,
    pub shelf: Vec<Listed>,
}

#[derive(Debug, Serialize, Deserialize)]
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
    pub labels: Vec<String>,
    #[serde(default)]
    pub open_steps: Vec<String>,
    #[serde(default)]
    pub sources: Vec<Source>,
    #[serde(default)]
    pub file: Option<Paper>,
    #[serde(default)]
    pub unsorted: bool,
    #[serde(default)]
    pub edited: bool,
    #[serde(default)]
    pub found_stage: Option<Stage>,
    #[serde(default)]
    pub merged_into: Option<String>,
    pub updated_at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Stage {
    Idea,
    Planned,
    Doing,
    Review,
    Done,
    Archived,
    Dropped,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    Manual,
    Talk,
    Leftover,
    Model,
    File,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    Marked,
    Waiting,
    Paused,
    Answered,
    StepsLeft,
    Unanswered,
    Resting,
    Mentioned,
    Offered,
    Postponed,
    TakenUp,
    Listed,
    Ticked,
    Begun,
    Unsorted,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub agent: Agent,
    pub talk: String,
    pub title: String,
    pub at: String,
    pub quote: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Paper {
    pub path: String,
    pub line: Option<usize>,
    pub done: usize,
    pub all: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub title: String,
    #[serde(default)]
    pub note: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Overview {
    pub text: String,
    pub at: String,
    pub left_out: usize,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Above {
    pub wanted: Option<bool>,
    pub used: bool,
    pub talks: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Listed {
    pub path: String,
    pub used: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Rest {
    pub board: BoardMore,
    pub cards: BTreeMap<String, RestOfCard>,
    pub first: String,
    pub before: Option<Box<Rest>>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RestOfCard {
    pub stage: Option<Stage>,
    pub found_stage: Option<Stage>,
    pub more: CardMore,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CardMore {
    pub archived_at: Option<String>,
    pub news: bool,
    pub watched: bool,
    pub finished: Vec<Entry>,
    pub marked: u8,
    pub seen: Option<SeenLine>,
    pub weight: Option<u8>,
    pub labels: Option<LabelEdit>,
    pub given: Option<Entry>,
    pub branch: Option<String>,
    pub claims: Vec<Claim>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BoardMore {
    pub rules: u32,
    pub order: Rule,
    pub mine: Vec<String>,
    pub suggested: Option<Suggestion>,
    pub trash: Vec<Trashed>,
    pub put_back: BTreeSet<String>,
    pub away: Vec<Away>,
    pub branch: Option<String>,
    pub talks: Vec<Known>,
    pub numbering: Numbering,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeenLine {
    pub path: String,
    pub file: String,
    pub line: usize,
    pub text: String,
    pub alone: bool,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LabelEdit {
    pub found: Vec<String>,
    pub added: Vec<String>,
    pub removed: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Claim {
    pub agent: Agent,
    #[serde(default)]
    pub talk: Option<String>,
    #[serde(default)]
    pub task: Option<String>,
    pub title: String,
    #[serde(default)]
    pub model: String,
    pub at: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    pub agent: Agent,
    pub talk: String,
    pub title: String,
    #[serde(default)]
    pub model: String,
    pub at: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Rule {
    #[default]
    Weight,
    Mine,
    Suggested,
    Recent,
    First,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suggestion {
    pub at: String,
    pub cards: Vec<Suggested>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Suggested {
    pub id: String,
    pub reason: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trashed {
    pub agent: Agent,
    pub talk: String,
    pub title: String,
    pub opening: String,
    pub cause: Cause,
    #[serde(default)]
    pub newer: Option<String>,
    pub at: String,
    pub bytes: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    Limit,
    Login,
    Failed,
    Interrupted,
    Command,
    Unanswered,
    Copy,
    Resent,
    Moved,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Away {
    pub id: String,
    pub path: String,
    #[serde(default)]
    pub branch: Option<String>,
    #[serde(default)]
    pub by_hand: bool,
    pub stage: Stage,
    pub found: Stage,
    #[serde(default)]
    pub unsorted: bool,
    #[serde(default)]
    pub words: String,
    #[serde(default)]
    pub raw: String,
    #[serde(default)]
    pub own: Option<Entry>,
    #[serde(default)]
    pub weight: Option<u8>,
    #[serde(default)]
    pub labels: Option<LabelEdit>,
    #[serde(default)]
    pub claims: Vec<Claim>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Numbering {
    pub number: u64,
    pub moved: BTreeMap<String, Option<String>>,
}

/// Leaves out an entry that it does not know, so `Value` stands for those.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Beyond {
    pub before: BTreeMap<String, Vec<String>>,
    pub forks: BTreeMap<String, Value>,
    pub told: BTreeSet<String>,
    pub binned: Vec<Value>,
    pub returned: Vec<Value>,
    pub back: BTreeMap<String, String>,
    pub alone: BTreeMap<String, Value>,
    pub deleted: BTreeSet<String>,
    pub archive: BTreeMap<String, bool>,
    pub renamed: BTreeMap<String, String>,
    pub trash: BTreeMap<String, Value>,
}
