//! Providers, subscriptions and MCP servers.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProviderSettings {
    pub providers: BTreeMap<String, Choice>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Choice {
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub keys: Vec<KeyEntry>,
    #[serde(default)]
    pub key: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct KeyEntry {
    pub id: String,
    #[serde(default)]
    pub alias: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    pub input: u64,
    pub cached: u64,
    pub cache_write: u64,
    pub output: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Quota {
    pub off: bool,
    pub start: Option<i64>,
    pub threshold: Option<i64>,
    pub since: i64,
    pub first: Option<Balance>,
    pub last: Option<Balance>,
    pub checked_at: i64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Balance {
    pub amount: i64,
    pub currency: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    pub off: bool,
    pub threshold: Option<u8>,
    pub windows: Vec<Window>,
    pub credits: Option<Credits>,
    pub keep_session: Option<u8>,
    pub keep_week: Option<u8>,
    pub checked_at: i64,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    pub minutes: Option<i64>,
    pub scope: Option<String>,
    pub used: u8,
    pub resets_at: Option<i64>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Credits {
    pub unlimited: bool,
    pub left: Option<String>,
    pub spent: Option<u64>,
    pub cap: Option<u64>,
    pub currency: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MoreOfPlan {
    pub credits: Option<Credits>,
    pub keep_session: Option<u8>,
    pub keep_week: Option<u8>,
    pub tier: Option<PlanTier>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanTier {
    pub asked_at: i64,
    pub name: Option<String>,
    pub session_id: Option<String>,
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Program {
    Claude,
    Codex,
    Antigravity,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Reserve {
    pub remind_only: bool,
    pub allowed_until: Option<i64>,
    pub notified: BTreeSet<(i64, i64)>,
    pub seen: BTreeSet<(i64, i64)>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ToolServer {
    pub id: String,
    pub name: String,
    pub reach: Reach,
    pub on: bool,
    pub allowed: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Reach {
    Program { line: String },
    Address { url: String },
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MoreOfServers {
    pub market: bool,
    pub servers: BTreeMap<String, Origin>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    pub name: String,
    pub version: String,
    pub place: String,
    pub ran: bool,
    pub fetched: bool,
    pub headers: Vec<String>,
    pub fields: Vec<Field>,
    pub clear: BTreeMap<String, String>,
    pub given: BTreeMap<String, String>,
    pub projects: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Field {
    pub name: String,
    pub before: String,
    pub after: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Remembered {
    pub host: String,
    pub known: Option<Known>,
    #[serde(default)]
    pub refused: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Known {
    pub client: String,
    pub subject: String,
    pub email: String,
}
