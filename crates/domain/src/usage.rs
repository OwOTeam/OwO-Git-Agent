//! What requests to models used and cost. Amounts are billionths of a dollar,
//! see `prices`.

pub mod earlier;
pub mod project;
pub mod talks;

use std::collections::BTreeMap;
use std::ops::AddAssign;

use serde::{Deserialize, Serialize};

use crate::prices::Price;
use crate::time::rfc3339;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Tokens {
    /// Without the two below. Providers count this differently.
    pub input: u64,
    /// Read from the cache of the provider, which is cheaper.
    pub cached: u64,
    /// Written to it, which can cost more.
    pub cache_write: u64,
    /// Includes what the model only thought.
    pub output: u64,
}

/// About how many tokens a text has. Chinese takes about one for a character,
/// other languages one for four letters.
pub fn rough_tokens(text: &str) -> u64 {
    let (narrow, wide): (Vec<char>, Vec<char>) = text.chars().partition(char::is_ascii);
    (narrow.len().div_ceil(4) + wide.len()) as u64
}

impl Tokens {
    /// Everything that was sent.
    pub fn prompt(&self) -> u64 {
        self.input + self.cached + self.cache_write
    }

    /// What was added since an earlier count of the same thing. `None` if it
    /// cannot be the same, because something is less than before.
    pub fn since(&self, earlier: &Tokens) -> Option<Tokens> {
        Some(Tokens {
            input: self.input.checked_sub(earlier.input)?,
            cached: self.cached.checked_sub(earlier.cached)?,
            cache_write: self.cache_write.checked_sub(earlier.cache_write)?,
            output: self.output.checked_sub(earlier.output)?,
        })
    }
}

impl AddAssign for Tokens {
    fn add_assign(&mut self, more: Tokens) {
        self.input += more.input;
        self.cached += more.cached;
        self.cache_write += more.cache_write;
        self.output += more.output;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Feature {
    CommitMessage,
    Conflict,
    Integration,
    Chat,
    Board,
    /// Changes selected lines.
    Rewrite,
    /// "Save and test" in the settings.
    Test,
    /// Handed to an agent, which has an account of its own.
    Task,
}

/// How an agent is paid. Without a value, it could not be told, which is not
/// the same as free.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Paid {
    /// Part of a subscription, so a request costs nothing more.
    Plan,
    /// With a key for an API: each request is charged.
    Key,
    /// The subscription is used up, and credits beside it pay for each request.
    Credits,
}

/// The only key of most providers. Records without a key are from the time
/// when there could be only one.
pub const MAIN_KEY: &str = "main";

fn main_key() -> String {
    MAIN_KEY.to_owned()
}

fn is_main_key(key: &String) -> bool {
    key == MAIN_KEY
}

fn yes() -> bool {
    true
}

fn is_yes(value: &bool) -> bool {
    *value
}

/// One request to a model. Nothing of its content. Later fields are optional,
/// so that the files of earlier versions stay readable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Record {
    /// Seconds since 1970.
    pub at: i64,
    /// Empty where it was not about a project.
    pub project: String,
    pub provider: String,
    /// Which of the keys paid for it. Its id, never the key.
    #[serde(default = "main_key", skip_serializing_if = "is_main_key")]
    pub key: String,
    pub model: String,
    /// Runs on this computer or in the own network, and costs nothing.
    pub local: bool,
    pub feature: Feature,
    /// `None` if the provider did not tell, or the user stopped it before.
    pub tokens: Option<Tokens>,
    /// At the price of that moment. `None` if it was not known.
    pub cost: Option<u64>,
    /// Only for agents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub paid: Option<Paid>,
    /// Milliseconds until the answer was complete.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub time: Option<u64>,
    /// The part of it after the first piece of the answer.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub writing: Option<u64>,
    /// Code of the error it ended with.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub failed: Option<String>,
    /// The model began to work, so it may have cost something. Earlier versions
    /// wrote nothing down otherwise.
    #[serde(default = "yes", skip_serializing_if = "is_yes")]
    pub reached: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Sum {
    pub requests: u64,
    /// All of it, also what came from the cache.
    pub input: u64,
    pub cached: u64,
    pub output: u64,
    pub cost: u64,
    /// Requests whose price is not known. They are missing in `cost`.
    pub unpriced: u64,
}

impl Sum {
    fn add(&mut self, tokens: &Tokens, cost: Option<u64>) {
        self.requests += 1;
        self.input += tokens.prompt();
        self.cached += tokens.cached;
        self.output += tokens.output;
        self.cost += cost.unwrap_or(0);
        self.unpriced += u64::from(cost.is_none());
    }
}

/// Milliseconds. Below, the answer came in one piece, which says nothing about
/// how fast it was written.
const LEAST_WRITING: u64 = 50;

/// How long a model took, as far as it is known.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Pace {
    /// Milliseconds of those requests together whose time is known, and how
    /// many they are. Earlier versions did not write it down.
    pub time: Option<u64>,
    pub timed: u64,
    /// What was written, and the milliseconds that took. Both only of requests
    /// where both are known.
    written: u64,
    writing: u64,
}

impl Pace {
    fn add(&mut self, record: &Record) {
        if let Some(time) = record.time {
            self.time = Some(self.time.unwrap_or(0) + time);
            self.timed += 1;
        }
        if let (Some(tokens), Some(writing)) = (record.tokens, record.writing)
            && writing >= LEAST_WRITING
        {
            self.written += tokens.output;
            self.writing += writing;
        }
    }

    /// Tokens for each second of writing. Reading the question does not count:
    /// that depends on its length.
    pub fn speed(&self) -> Option<f64> {
        let tenths = (self.written * 10_000).checked_div(self.writing)?;
        (tenths > 0).then_some(tenths as f64 / 10.0)
    }
}

/// What belongs together in the list of models.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Which {
    pub provider: String,
    pub model: String,
    /// Runs here or in the own network.
    pub local: bool,
    pub paid: Option<Paid>,
}

/// The same requests, added up in several ways.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub total: Sum,
    /// By day, such as `2026-12-24`.
    pub days: BTreeMap<String, Sum>,
    pub models: BTreeMap<Which, (Sum, Pace)>,
    pub projects: BTreeMap<String, Sum>,
    pub features: BTreeMap<Feature, Sum>,
    /// How often requests failed, by provider, model and code. Those that did
    /// not reach the model are in none of the sums above.
    pub failures: BTreeMap<(String, String, String), u64>,
}

/// `offset` is the distance of the clock of the user from UTC in minutes. A
/// price that was entered later counts for what had none.
pub fn report(
    records: impl IntoIterator<Item = Record>,
    offset: i64,
    later: impl Fn(&str, &str) -> Option<Price>,
) -> Report {
    let mut report = Report::default();
    for record in records {
        if let Some(code) = &record.failed {
            let which = (record.provider.clone(), record.model.clone(), code.clone());
            *report.failures.entry(which).or_default() += 1;
        }
        if !record.reached {
            continue;
        }
        let cost = record.cost.or_else(|| {
            let price = later(&record.provider, &record.model)?;
            Some(price.cost(&record.tokens?))
        });
        let tokens = record.tokens.unwrap_or_default();
        let day = rfc3339(record.at + offset * 60)[..10].to_owned();
        let which = Which {
            provider: record.provider.clone(),
            model: record.model.clone(),
            local: record.local,
            paid: record.paid,
        };
        let (of_model, pace) = report.models.entry(which).or_default();
        pace.add(&record);
        for sum in [
            &mut report.total,
            report.days.entry(day).or_default(),
            of_model,
            report.projects.entry(record.project).or_default(),
            report.features.entry(record.feature).or_default(),
        ] {
            sum.add(&tokens, cost);
        }
    }
    report
}

#[cfg(test)]
mod tests;
