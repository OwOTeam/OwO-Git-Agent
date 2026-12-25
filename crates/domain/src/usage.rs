//! What requests to models used and cost. Amounts are billionths of a dollar,
//! see `prices`.

use std::collections::BTreeMap;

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
    /// Handed to an agent. What it costs is up to the subscription.
    Task,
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

/// One request that reached a model. Nothing of its content.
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

/// The same requests, added up in several ways.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Report {
    pub total: Sum,
    /// By day, such as `2026-12-24`.
    pub days: BTreeMap<String, Sum>,
    /// By provider, model, and whether it runs here.
    pub models: BTreeMap<(String, String, bool), Sum>,
    pub projects: BTreeMap<String, Sum>,
    pub features: BTreeMap<Feature, Sum>,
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
        let cost = record.cost.or_else(|| {
            let price = later(&record.provider, &record.model)?;
            Some(price.cost(&record.tokens?))
        });
        let tokens = record.tokens.unwrap_or_default();
        let day = rfc3339(record.at + offset * 60)[..10].to_owned();
        let model = (record.provider, record.model, record.local);
        for sum in [
            &mut report.total,
            report.days.entry(day).or_default(),
            report.models.entry(model).or_default(),
            report.projects.entry(record.project).or_default(),
            report.features.entry(record.feature).or_default(),
        ] {
            sum.add(&tokens, cost);
        }
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-24, a Thursday, at midnight UTC.
    const THURSDAY: i64 = 1_798_070_400;

    #[test]
    fn adds_up_by_day_model_project_and_feature() {
        let record = |at, project: &str, model: &str, cost| Record {
            at,
            project: project.to_owned(),
            key: main_key(),
            provider: "custom".to_owned(),
            model: model.to_owned(),
            local: false,
            feature: Feature::Chat,
            tokens: Some(Tokens {
                input: 10,
                cached: 5,
                cache_write: 0,
                output: 2,
            }),
            cost,
        };
        let records = [
            record(THURSDAY - 10, "a", "one", Some(7)),
            record(THURSDAY + 10, "a", "two", None),
            record(THURSDAY + 20, "b", "three", None),
        ];
        let later = |_: &str, model: &str| {
            (model == "two").then_some(Price {
                input: 1,
                output: 100,
                ..Price::FREE
            })
        };
        let utc = report(records.clone(), 0, later);
        assert_eq!(
            (utc.total.requests, utc.total.input, utc.total.cached),
            (3, 45, 15)
        );
        assert_eq!((utc.total.cost, utc.total.unpriced), (7 + 210, 1));
        assert_eq!(utc.days.len(), 2);
        assert_eq!(utc.projects["a"].requests, 2);
        assert_eq!(utc.features[&Feature::Chat].requests, 3);
        // For somebody one hour east, all of it was on the same day.
        let berlin = report(records, 60, later);
        assert_eq!(berlin.days.keys().collect::<Vec<_>>(), ["2026-12-24"]);
    }
}
