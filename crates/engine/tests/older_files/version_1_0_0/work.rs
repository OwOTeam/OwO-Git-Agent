//! Tasks, with the rehearsals that are in them.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::settings::{AgentModel, AiPolicy, ModelChoice};

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    #[serde(default)]
    pub route: Option<ModelChoice>,
    #[serde(default)]
    pub payer: Option<Payer>,
    #[serde(default)]
    pub provider_name: Option<String>,
    #[serde(default)]
    pub bill: Option<TaskBill>,
    #[serde(default)]
    pub result: Option<TaskResult>,
    pub id: String,
    pub title: String,
    pub agent: Agent,
    pub permission: Permission,
    pub push: bool,
    pub model: Option<String>,
    #[serde(default)]
    pub effort: Option<String>,
    #[serde(default)]
    pub works: Option<AgentModel>,
    pub state: State,
    pub created_at: String,
    pub updated_at: String,
    pub tree: Option<Tree>,
    pub beginning: Beginning,
    pub conversation: Option<String>,
    pub steps: Vec<Step>,
    pub tokens: Tokens,
    #[serde(default)]
    pub counted: Option<Tokens>,
    #[serde(default)]
    pub check: Option<Check>,
    #[serde(default)]
    pub tries: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tree {
    pub folder: PathBuf,
    pub branch: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Routed {
    pub task: Task,
    pub binding: Binding,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Beginning {
    pub files: String,
    pub head: Option<String>,
    pub branch: Option<String>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MoreOfTask {
    pub effort: Option<String>,
    pub works: Option<AgentModel>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Binding {
    pub session: String,
    pub address: String,
    pub key: String,
    pub policy: AiPolicy,
    pub payer: Payer,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Payer {
    Local,
    Metered,
    Unknown,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskResult {
    NothingDone,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TaskBill {
    pub requests: u64,
    pub incomplete: bool,
    pub cost: Option<u64>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Agent {
    Claude,
    Codex,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tokens {
    pub input: u64,
    pub cached: u64,
    pub cache_write: u64,
    pub output: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    Plan,
    Manual,
    #[default]
    Auto,
    Full,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Working,
    Asking,
    Ready,
    Stopped,
    Failed,
    Accepted,
    Discarded,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub command: String,
    pub rounds: u32,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Running,
    Done,
    Failed,
    Refused,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    User {
        text: String,
    },
    Agent {
        text: String,
    },
    Tool {
        id: String,
        name: String,
        about: String,
        outcome: Outcome,
    },
    Request {
        id: String,
        name: String,
        about: String,
        allowed: Option<bool>,
        #[serde(default)]
        unanswered: bool,
    },
    Git {
        id: String,
        operation: Operation,
        command: String,
        rehearsal: Box<Rehearsal>,
        allowed: Option<bool>,
        #[serde(default)]
        unanswered: bool,
    },
    Check {
        command: String,
        output: String,
        outcome: Outcome,
    },
    Problem {
        code: String,
        detail: String,
    },
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    Stage,
    Files,
    Commit,
    Merge,
    Rebase,
    Pick,
    Revert,
    Reset,
    Restore,
    Switch,
    Branch,
    Tag,
    Stash,
    Fetch,
    Pull,
    Push,
    Clean,
    Other,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rehearsal {
    pub before: Picture,
    pub after: Picture,
    pub files: Vec<Touched>,
    #[serde(default)]
    pub files_total: usize,
    #[serde(default)]
    pub deleted_total: usize,
    #[serde(default)]
    pub tags: Vec<Touched>,
    pub conflicts: Vec<String>,
    pub fails: Option<String>,
    pub unknown: Option<String>,
    #[serde(default)]
    pub secrets: Option<Traces>,
    #[serde(default)]
    pub submodules: Vec<Moved>,
    #[serde(default)]
    pub unpushed: Vec<Unpushed>,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    pub dots: Vec<Dot>,
    pub pointers: Vec<Pointer>,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub unstaged: Vec<Touched>,
    pub staged: Vec<Touched>,
    #[serde(default)]
    pub unstaged_total: usize,
    #[serde(default)]
    pub staged_total: usize,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dot {
    pub id: String,
    pub parents: Vec<String>,
    pub subject: String,
    pub from: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pointer {
    pub name: String,
    pub commit: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Touched {
    pub kind: char,
    pub path: String,
}

#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Traces {
    pub places: Vec<Trace>,
    pub more: usize,
    pub failed: bool,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    pub path: String,
    pub line: Option<usize>,
    pub kind: Kind,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Key,
    PrivateKey,
    Address,
    Password,
    Random,
    Login,
    File,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Moved {
    pub path: String,
    pub from: Option<String>,
    pub to: Option<String>,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unpushed {
    pub path: String,
    pub commits: u32,
}
