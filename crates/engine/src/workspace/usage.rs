//! What the models used and cost, and the questions to them that are counted.

use owo_git_domain::prices::{PRICES_CHECKED, Price, official_price};
use owo_git_domain::time::rfc3339;
use owo_git_domain::usage::{Feature, Paid, Sum, Tokens, Which, report};
use owo_git_domain::zone::Zone;
use serde::{Deserialize, Serialize};

use super::Workspace;
use crate::ai::{Connected, ProgressSender, Reply, Request, ask, find_provider};
use crate::error::{EngineError, Result};
use crate::ledger::now;

pub(super) const DAY: i64 = 24 * 3600;
pub(super) const MOST_DAYS: i64 = 400;
/// $1000 for a thousand tokens. More is a slip of the finger.
const HIGHEST_PRICE: u64 = 1_000_000_000;

/// Which model said something, and what that took.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub provider: String,
    pub model: String,
    pub local: bool,
    pub tokens: Option<Tokens>,
    /// Billionths of a dollar. `None` if the price is not known.
    pub cost: Option<u64>,
}

impl Source {
    /// Both together, for an answer that took several requests.
    pub fn and(self, other: Source) -> Source {
        let tokens = match (self.tokens, other.tokens) {
            (Some(a), Some(b)) => Some(Tokens {
                input: a.input + b.input,
                cached: a.cached + b.cached,
                cache_write: a.cache_write + b.cache_write,
                output: a.output + b.output,
            }),
            _ => None,
        };
        Source {
            tokens,
            cost: self.cost.zip(other.cost).map(|(a, b)| a + b),
            ..other
        }
    }
}

pub(super) struct Answer {
    pub text: String,
    pub source: Source,
    pub reply: Reply,
}

#[derive(Debug, Clone, Serialize)]
pub struct UsageView {
    /// First and last day.
    pub from: String,
    pub to: String,
    pub total: Sum,
    /// Only days on which a model was used.
    pub days: Vec<DayUsage>,
    /// Most expensive first, like the lists below.
    pub models: Vec<ModelUsage>,
    pub projects: Vec<ProjectUsage>,
    pub features: Vec<FeatureUsage>,
    /// Most frequent first.
    pub failures: Vec<Failures>,
    pub prices_checked: &'static str,
}

#[derive(Debug, Clone, Serialize)]
pub struct DayUsage {
    pub day: String,
    #[serde(flatten)]
    pub sum: Sum,
}

#[derive(Debug, Clone, Serialize)]
pub struct ModelUsage {
    pub provider: String,
    pub model: String,
    pub local: bool,
    /// The price of a short request now.
    pub price: Option<Price>,
    /// The user entered this price.
    pub own_price: bool,
    /// How an agent is paid. `None` if that could not be told.
    pub paid: Option<Paid>,
    /// Milliseconds of all requests whose time is known.
    pub time: Option<u64>,
    /// How many those are.
    pub timed: u64,
    /// Tokens for each second of writing.
    pub speed: Option<f64>,
    #[serde(flatten)]
    pub sum: Sum,
}

#[derive(Debug, Clone, Serialize)]
pub struct ProjectUsage {
    /// Empty where it was not about a project.
    pub id: String,
    /// `None` if the project is no longer in the list.
    pub name: Option<String>,
    #[serde(flatten)]
    pub sum: Sum,
}

/// Requests that ended with the same error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failures {
    pub provider: String,
    pub model: String,
    pub code: String,
    pub requests: u64,
}

#[derive(Debug, Clone, Serialize)]
pub struct FeatureUsage {
    pub feature: Feature,
    #[serde(flatten)]
    pub sum: Sum,
}

impl Workspace {
    /// Asks a model and writes down what it took.
    pub(super) async fn ask(
        &self,
        model: &Connected,
        request: &Request,
        progress: &ProgressSender,
        project: &str,
        feature: Feature,
    ) -> Result<Answer> {
        if model.provider == super::chatgpt::ID {
            // The account match (with_chatgpt) controls the hint. The user
            // asking a question in person can always spend the reserve.
            self.check_plan(owo_git_domain::board::Agent::Codex, false)
                .await;
        }
        let project = self.project_id(project);
        let mut entry = self.ledger.begin(model, &project, feature);
        let reply = ask(model, request, progress, &mut entry.bill).await;
        let reply = reply.inspect_err(|error| entry.fail(error.code))?;
        let record = entry.record();
        let source = Source {
            provider: record.provider,
            model: record.model,
            local: record.local,
            tokens: record.tokens,
            cost: record.cost,
        };
        Ok(Answer {
            text: reply.text.clone(),
            source,
            reply,
        })
    }

    /// The last days up to today, either of the models or of the agents, which
    /// have accounts of their own. `zone` is the clock of the user.
    pub fn usage(&self, days: i64, zone: &Zone, agents: bool) -> Result<UsageView> {
        if !(1..=MOST_DAYS).contains(&days) {
            return Err(EngineError::new("bad_request", "days"));
        }
        let today = zone.midnight(now());
        self.usage_between(today - (days - 1) * DAY, today, zone, agents)
    }

    /// From the beginning of one day to the end of another, both as `Zone` counts
    /// them.
    pub(super) fn usage_between(
        &self,
        first: i64,
        last: i64,
        zone: &Zone,
        agents: bool,
    ) -> Result<UsageView> {
        let (from, to) = (zone.begins(first), zone.begins(last + DAY));
        let mut records = self.ledger.records(from, to)?;
        records.retain(|record| (record.feature == Feature::Task) == agents);
        let own = |provider: &str, model: &str| self.ledger.own_price(provider, model);
        let sums = report(records, zone, own);
        let models = sums.models.into_iter().map(|(which, (sum, pace))| {
            let Which {
                provider,
                model,
                local,
                paid,
            } = which;
            let entered = own(&provider, &model);
            let known = || official_price(&provider, &model, &Tokens::default(), now());
            ModelUsage {
                price: if local { None } else { entered.or_else(known) },
                own_price: entered.is_some(),
                provider,
                model,
                local,
                paid,
                time: pace.time,
                timed: pace.timed,
                speed: pace.speed(),
                sum,
            }
        });
        let failures = sums.failures.into_iter();
        let failures = failures.map(|((provider, model, code), requests)| Failures {
            provider,
            model,
            code,
            requests,
        });
        let projects = sums.projects.into_iter().map(|(id, sum)| ProjectUsage {
            name: self.repo(&id).ok().map(|repo| repo.name),
            id,
            sum,
        });
        let features = sums.features.into_iter();
        let mut view = UsageView {
            from: day(first),
            to: day(last),
            total: sums.total,
            days: sums
                .days
                .into_iter()
                .map(|(day, sum)| DayUsage { day, sum })
                .collect(),
            models: models.collect(),
            projects: projects.collect(),
            features: features
                .map(|(feature, sum)| FeatureUsage { feature, sum })
                .collect(),
            failures: failures.collect(),
            prices_checked: PRICES_CHECKED,
        };
        view.models.sort_by_key(|item| most_first(&item.sum));
        view.projects.sort_by_key(|item| most_first(&item.sum));
        view.features.sort_by_key(|item| most_first(&item.sum));
        view.failures
            .sort_by_key(|item| std::cmp::Reverse(item.requests));
        Ok(view)
    }

    /// `None` goes back to the published price.
    pub fn set_price(&self, provider: &str, model: &str, price: Option<Price>) -> Result<()> {
        if find_provider(provider).is_none() {
            return Err(EngineError::new("unknown_provider", provider));
        }
        let fits = |price: &Price| {
            [price.input, price.cached, price.cache_write, price.output]
                .iter()
                .all(|part| *part <= HIGHEST_PRICE)
        };
        if model.trim().is_empty() || !price.as_ref().is_none_or(fits) {
            return Err(EngineError::new("bad_request", "price"));
        }
        self.ledger.set_price(provider, model, price)
    }
}

/// The name of a day as `Zone` counts them.
pub(super) fn day(at: i64) -> String {
    rfc3339(at)[..10].to_owned()
}

fn most_first(sum: &Sum) -> std::cmp::Reverse<(u64, u64, u64)> {
    std::cmp::Reverse((sum.cost, sum.input + sum.output, sum.requests))
}
