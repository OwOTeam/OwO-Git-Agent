//! What a project has used from its beginning, out of both counts: the ledger,
//! and the conversations that agents have written down. No answer is in both,
//! so their tokens may be added up here (ADR-0073). What the same would have
//! cost through the API stands beside it: mostly, nobody has paid that.

use std::collections::BTreeMap;

use serde::Serialize;

use super::{Feature, Paid, Record, Tokens};
use crate::board::Agent;
use crate::prices::{Price, official_price};
use crate::zone::Zone;

/// The four kinds of tokens are never told as one number alone: most of them are
/// usually read from the cache again and again, which costs very little.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Amount {
    /// Answers in conversations, requests of this program, and turns of tasks.
    pub requests: u64,
    pub tokens: Tokens,
    /// Requests of which nobody said what they used. They are missing in `tokens`.
    pub untold: u64,
    /// Billionths of a dollar the same would have cost through the API.
    pub would: u64,
    /// Requests that are missing in `would`.
    pub unpriced: u64,
}

impl Amount {
    fn add(&mut self, used: &Used) {
        self.requests += 1;
        self.tokens += used.tokens.unwrap_or_default();
        self.untold += u64::from(used.tokens.is_none());
        self.would += used.would.unwrap_or(0);
        self.unpriced += u64::from(used.would.is_none());
    }

    /// All four kinds together.
    pub fn all(&self) -> u64 {
        self.tokens.prompt() + self.tokens.output
    }
}

/// Who used something.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Spender {
    Claude,
    Codex,
    /// This program itself, such as "Ask AI".
    Own,
}

impl From<Agent> for Spender {
    fn from(agent: Agent) -> Self {
        match agent {
            Agent::Claude => Spender::Claude,
            Agent::Codex => Spender::Codex,
        }
    }
}

/// One answer, request, or turn of a task.
#[derive(Debug, Clone, Copy)]
pub struct Used<'a> {
    /// Seconds since 1970.
    pub at: i64,
    pub by: Spender,
    pub provider: Option<&'a str>,
    pub model: &'a str,
    /// `None` if nobody said it.
    pub tokens: Option<Tokens>,
    pub would: Option<u64>,
}

/// What one conversation used, with its helpers and all of its files.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TalkSum {
    pub amount: Amount,
    /// Its last answer.
    pub last: i64,
    /// It is a task of this program.
    pub task: bool,
}

/// Everything a project has used, added up in several ways.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Whole {
    /// The clock of the user.
    zone: Zone,
    pub total: Amount,
    /// All tokens of each day, such as `2026-12-24`.
    pub days: BTreeMap<String, u64>,
    /// Such as `2026-12`.
    pub months: BTreeMap<String, Amount>,
    pub models: BTreeMap<(Spender, Option<String>, String), Amount>,
    pub spenders: BTreeMap<Spender, Amount>,
    /// Also those of tasks, which are in the sums above by way of the ledger.
    pub talks: BTreeMap<(Agent, String), TalkSum>,
    /// The first day of which an agent still had a record.
    pub recorded: Option<String>,
}

impl Whole {
    pub fn new(zone: Zone) -> Self {
        Whole {
            zone,
            ..Whole::default()
        }
    }

    pub(super) fn add(&mut self, used: &Used) {
        let day = self.zone.day(used.at);
        let month = day[..7].to_owned();
        let all = used
            .tokens
            .map_or(0, |tokens| tokens.prompt() + tokens.output);
        *self.days.entry(day).or_default() += all;
        let model = (
            used.by,
            used.provider.map(str::to_owned),
            used.model.to_owned(),
        );
        for amount in [
            &mut self.total,
            self.months.entry(month).or_default(),
            self.models.entry(model).or_default(),
            self.spenders.entry(used.by).or_default(),
        ] {
            amount.add(used);
        }
    }

    /// An answer that stands in the record of a conversation.
    pub(super) fn see(&mut self, agent: Agent, talk: &str, used: &Used, task: bool) {
        let day = self.zone.day(used.at);
        if self.recorded.as_ref().is_none_or(|first| day < *first) {
            self.recorded = Some(day);
        }
        let talk = self.talks.entry((agent, talk.to_owned())).or_default();
        talk.amount.add(used);
        talk.last = talk.last.max(used.at);
        talk.task |= task;
    }

    /// What the ledger has. `later` is the price that the user entered.
    pub fn add_record(&mut self, record: &Record, later: impl Fn(&str, &str) -> Option<Price>) {
        // It never got to the model.
        if !record.reached {
            return;
        }
        let (by, provider) = match (record.feature, &*record.provider) {
            (Feature::Task, "claude-code") => (Spender::Claude, None),
            (Feature::Task, "codex") => (Spender::Codex, None),
            (Feature::Task, "anthropic") => (Spender::Claude, Some("anthropic")),
            (Feature::Task, provider) => (Spender::Codex, Some(provider)),
            _ => (Spender::Own, None),
        };
        self.add(&Used {
            at: record.at,
            by,
            provider,
            model: &record.model,
            tokens: record.tokens,
            // The relay pays the named provider directly. Even for a local
            // model a missing bill must stay unknown.
            would: if provider.is_some() {
                record.cost
            } else {
                would_cost(record, later)
            },
        });
    }
}

/// What a request would have cost through the API. That differs from what was
/// paid where a subscription paid for it.
fn would_cost(record: &Record, later: impl Fn(&str, &str) -> Option<Price>) -> Option<u64> {
    if record.local {
        return Some(0);
    }
    let tokens = record.tokens?;
    let listed = |provider: &str, size: &Tokens| {
        let price = official_price(provider, &record.model, size, record.at)?;
        Some(price.cost(&tokens))
    };
    let is_charged = matches!(record.paid, Some(Paid::Key | Paid::Credits));
    match (record.feature, &*record.provider) {
        (Feature::Task, _) if is_charged && record.cost.is_some() => record.cost,
        // One record has a whole turn. How long its requests were is not known,
        // so this is the price of short ones.
        (Feature::Task, "claude-code") => listed("anthropic", &Tokens::default()),
        // Nobody wrote down how fast Codex had to be, and that decides the price.
        (Feature::Task, _) => None,
        (_, "chatgpt") => listed("openai", &tokens),
        (_, provider) => record
            .cost
            .or_else(|| Some(later(provider, &record.model)?.cost(&tokens))),
    }
}

#[cfg(test)]
mod tests;
