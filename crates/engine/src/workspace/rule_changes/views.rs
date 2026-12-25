//! What the interface asks for and gets.

use owo_git_domain::branch_rules::{Demand, Warning, Wish};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(tag = "does", rename_all = "snake_case", deny_unknown_fields)]
pub enum RulesPlan {
    Create {
        name: String,
        wish: Wish,
        admins: bool,
    },
    Change {
        set: u64,
        name: String,
        wish: Wish,
        admins: bool,
    },
    Switch {
        set: u64,
        on: bool,
    },
    Delete {
        set: u64,
    },
    /// Puts back what was changed or deleted here.
    Restore {
        kept: String,
    },
}

/// What counts for a branch, from all rulesets and the older protection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Standing {
    pub wish: Wish,
    /// Administrators may do it anyway, as far as this ruleset is concerned.
    pub admins: bool,
    /// This ruleset counts at all.
    pub on: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RulesPreview {
    /// Whoever carries it out names it, and is refused if it is another one.
    pub seen: String,
    pub name: String,
    pub before: Standing,
    pub after: Standing,
    /// Patterns of the branches that the ruleset is for, and of exceptions.
    pub branches: Vec<String>,
    pub except: Vec<String>,
    /// Rules that this program does not change. They stay, or go with it.
    pub others: Vec<Demand>,
    /// People and programs with an exception, besides the administrators.
    pub more_exceptions: usize,
    pub warnings: Vec<Warning>,
    pub nothing: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RulesDone {
    pub set: Option<u64>,
    /// GitHub follows it for this branch, as was to be expected.
    pub works: bool,
    /// GitHub keeps exactly what the preview has shown.
    pub as_shown: bool,
    /// With this, it can be put back.
    pub kept: Option<String>,
}

/// Where the form begins.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RulesForm {
    pub set: Option<u64>,
    pub name: String,
    pub wish: Wish,
    pub admins: bool,
    pub others: Vec<Demand>,
    pub more_exceptions: usize,
    pub branches: Vec<String>,
    /// Names that are taken by other rulesets.
    pub names: Vec<String>,
    /// Checks that have run lately. `None` if nobody knows.
    pub checks: Option<Vec<String>>,
}
