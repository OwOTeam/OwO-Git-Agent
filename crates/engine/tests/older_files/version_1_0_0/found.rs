//! Secrets that were found, the last update, and the line of heavy work.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use super::work::Kind;

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Leaks {
    pub rules: u32,
    pub seen: Vec<String>,
    pub cut_at: String,
    pub job: Option<Job>,
    pub failure: Option<Failure>,
    pub unread: BTreeSet<String>,
    pub leaks: Vec<Leak>,
    pub more: usize,
    pub readers: BTreeMap<String, Reach>,
    pub readers_at: u64,
    pub tags_at: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Job {
    pub ends: Vec<String>,
    pub without: Vec<String>,
    pub done: usize,
    pub total: Option<usize>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Failure {
    pub code: String,
    pub at: u64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Leak {
    pub id: String,
    pub kind: Kind,
    pub service: Option<String>,
    pub hint: String,
    pub certain: bool,
    pub places: Vec<Spot>,
    pub more_places: usize,
    pub remotes: BTreeSet<String>,
    #[serde(default)]
    pub answer: Answer,
    #[serde(default)]
    pub answered_at: u64,
    #[serde(default)]
    pub told_at: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spot {
    pub commit: String,
    pub path: String,
    pub line: usize,
    pub mark: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    Local,
    Private,
    Unknown,
    Public,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    #[default]
    Open,
    Later,
    Replaced,
    NotSecret,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Marks {
    pub projects: BTreeMap<String, Vec<Mark>>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Mark {
    pub id: String,
    pub path: String,
    pub kind: Kind,
    #[serde(default)]
    pub at: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Update {
    pub checked_at: Option<i64>,
    pub latest: Option<Release>,
    pub told: Option<String>,
    pub installing: Option<String>,
    pub result: Option<Outcome>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Outcome {
    pub version: String,
    pub succeeded: bool,
    pub seen: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Release {
    pub version: String,
    pub notes: String,
    pub page: String,
    pub published_at: Option<String>,
    pub archive: Option<Archive>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Archive {
    pub package: String,
    pub name: String,
    pub url: String,
    pub signature_url: String,
    pub size: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Queue {
    pub last_id: u64,
    pub paused: bool,
    #[serde(default)]
    pub at_once: usize,
    pub tickets: Vec<Ticket>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Ticket {
    pub id: u64,
    pub command: String,
    pub digest: String,
    pub project: String,
    pub folder: String,
    pub branch: Option<String>,
    pub who: Who,
    pub importance: Importance,
    pub asked_at: i64,
    #[serde(default)]
    pub counted: i64,
    #[serde(default)]
    pub counted_at: Option<i64>,
    pub expected: Option<i64>,
    pub jumped_at: Option<i64>,
    pub called_at: Option<i64>,
    #[serde(default)]
    pub lacks_space: bool,
    #[serde(default)]
    pub needs: Bytes,
    pub started_at: Option<i64>,
    #[serde(default)]
    pub gave_way: bool,
    pub process: Option<Process>,
    #[serde(default)]
    pub cancelled: bool,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Process {
    pub id: u32,
    pub started: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Who {
    Terminal,
    Claude,
    Codex,
    Check,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Importance {
    Asked,
    Blocking,
    #[default]
    Normal,
    Later,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Bytes {
    pub temporary: u64,
    pub project: u64,
}
