//! The types of version 1.0.0 for the second file of a board. It refuses what
//! it does not know, and a failed update goes back to it. They must never
//! follow the current ones. What this is not about is only named: `Value` takes
//! everything.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    pub schema_version: u32,
    pub content: Rest,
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
    pub stage: Value,
    pub found_stage: Value,
    pub more: CardMore,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CardMore {
    pub archived_at: Value,
    pub news: Value,
    pub watched: Value,
    pub finished: Value,
    pub marked: Value,
    pub seen: Value,
    pub weight: Value,
    pub labels: Value,
    pub given: Value,
    pub branch: Value,
    pub claims: Value,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct BoardMore {
    pub rules: u32,
    pub order: Value,
    pub mine: Vec<String>,
    pub suggested: Value,
    pub trash: Vec<Trashed>,
    pub put_back: Vec<String>,
    pub away: Value,
    pub branch: Value,
    pub talks: Vec<Known>,
    pub numbering: Numbering,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Numbering {
    pub number: u64,
    pub moved: BTreeMap<String, Option<String>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    pub agent: Value,
    pub talk: String,
    pub title: String,
    #[serde(default)]
    pub model: Value,
    pub at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Cause {
    Limit,
    Login,
    Failed,
    Interrupted,
    Command,
    Unanswered,
    Copy,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trashed {
    pub agent: Value,
    pub talk: String,
    pub title: String,
    pub opening: String,
    pub cause: Cause,
    #[serde(default)]
    pub newer: Option<String>,
    pub at: String,
    pub bytes: u64,
}
