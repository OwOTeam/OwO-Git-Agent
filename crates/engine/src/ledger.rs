//! Writes down what requests to models used and cost: one line for each, one
//! file for each month, on this computer only. Nothing of their content.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use owo_git_domain::board::Agent;
use owo_git_domain::prices::{Price, official_price};
use owo_git_domain::usage::{Feature, MAIN_KEY, Record, Tokens};

use crate::ai::{Bill, Connected};
use crate::error::Result;
use crate::journal::Journal;
use crate::store::{Home, read_json, write_json};

/// Prices the user entered, by provider and model.
type OwnPrices = BTreeMap<String, BTreeMap<String, Price>>;

pub struct Ledger {
    journal: Journal,
    prices_file: PathBuf,
    prices: Mutex<OwnPrices>,
    /// Two lines must not be mixed. Remembers when a provider was last used.
    writing: Mutex<BTreeMap<String, i64>>,
}

impl Ledger {
    pub fn open(home: &Home) -> Result<Self> {
        let prices_file = home.config.join("prices.json");
        Ok(Ledger {
            journal: Journal::new(home.data.join("usage")),
            prices: Mutex::new(read_json(&prices_file)?.unwrap_or_default()),
            prices_file,
            writing: Mutex::default(),
        })
    }

    pub fn own_price(&self, provider: &str, model: &str) -> Option<Price> {
        let prices = self.prices.lock().unwrap_or_else(PoisonError::into_inner);
        prices.get(provider)?.get(model).copied()
    }

    /// What this many tokens cost at a moment. `None` if the price is unknown.
    /// `name` is the model that answers, which can be another one.
    pub fn cost(&self, model: &Connected, name: &str, tokens: &Tokens, at: i64) -> Option<u64> {
        if model.local || model.plan {
            return Some(Price::FREE.cost(tokens));
        }
        let own = self.own_price(model.provider, name);
        // Somebody else's service may have any price.
        let known = || official_price(model.provider, name, tokens, at);
        let price = own.or_else(|| known().filter(|_| model.official))?;
        Some(price.cost(tokens))
    }

    /// `None` goes back to the published price.
    pub fn set_price(&self, provider: &str, model: &str, price: Option<Price>) -> Result<()> {
        let mut prices = self.prices.lock().unwrap_or_else(PoisonError::into_inner);
        let mut next = prices.clone();
        let models = next.entry(provider.to_owned()).or_default();
        match price {
            Some(price) => models.insert(model.to_owned(), price),
            None => models.remove(model),
        };
        write_json(&self.prices_file, &next)?;
        *prices = next;
        Ok(())
    }

    /// Begins an entry. It is written when it goes away, whether the request
    /// succeeded, failed, or was stopped. For Go readers: like `defer`.
    pub fn begin<'a>(
        &'a self,
        model: &'a Connected,
        project: &'a str,
        feature: Feature,
    ) -> Entry<'a> {
        Entry {
            ledger: self,
            model,
            project,
            feature,
            bill: Bill::default(),
        }
    }

    /// What an agent used for a task. It has a subscription or a key of its
    /// own, so the cost is not known here.
    pub fn task(&self, agent: Agent, project: &str, model: &str, tokens: Tokens) {
        let provider = match agent {
            Agent::Claude => "claude-code",
            Agent::Codex => "codex",
        };
        let record = Record {
            at: now(),
            project: project.to_owned(),
            provider: provider.to_owned(),
            key: MAIN_KEY.to_owned(),
            model: model.to_owned(),
            local: false,
            feature: Feature::Task,
            tokens: Some(tokens),
            cost: None,
        };
        if let Err(error) = self.write(&record) {
            tracing::warn!(%error, "usage not written down");
        }
    }

    fn write(&self, record: &Record) -> Result<()> {
        let mut last = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        last.insert(record.provider.clone(), record.at);
        self.journal.add(record.at, record)
    }

    /// When a provider was last used since the program started, or zero.
    pub fn last_use(&self, provider: &str) -> i64 {
        let last = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        last.get(provider).copied().unwrap_or(0)
    }

    /// What requests with one key of a provider cost in that time, and how many
    /// of them have no known cost.
    pub fn spent(&self, provider: &str, key: &str, from: i64, to: i64) -> Result<(u64, u64)> {
        let (mut cost, mut unknown) = (0, 0);
        for record in self.records(from, to)? {
            if record.provider != provider || record.key != key || record.local {
                continue;
            }
            let later = || {
                let price = self.own_price(provider, &record.model)?;
                Some(price.cost(&record.tokens?))
            };
            match record.cost.or_else(later) {
                Some(more) => cost += more,
                None => unknown += 1,
            }
        }
        Ok((cost, unknown))
    }

    /// Everything from one moment to another, oldest first.
    pub fn records(&self, from: i64, to: i64) -> Result<Vec<Record>> {
        self.journal.between(from, to, |record| record.at)
    }
}

/// Seconds since 1970.
pub fn now() -> i64 {
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    since.unwrap_or_default().as_secs() as i64
}

/// A request that is under way.
pub struct Entry<'a> {
    ledger: &'a Ledger,
    model: &'a Connected,
    project: &'a str,
    feature: Feature,
    pub bill: Bill,
}

impl Entry<'_> {
    pub fn record(&self) -> Record {
        let Connected {
            provider,
            key_id,
            name,
            local,
            plan,
            ..
        } = self.model;
        let at = now();
        let model = self.bill.model.as_ref().unwrap_or(name);
        let tokens = self.bill.tokens;
        let cost = match tokens {
            Some(tokens) => self.ledger.cost(self.model, model, &tokens, at),
            None => (*local || *plan).then_some(0),
        };
        Record {
            at,
            project: self.project.to_owned(),
            provider: (*provider).to_owned(),
            key: key_id.clone(),
            model: model.clone(),
            local: *local,
            feature: self.feature,
            tokens,
            cost,
        }
    }
}

impl Drop for Entry<'_> {
    fn drop(&mut self) {
        // A request that was refused at the door costs nothing.
        if !self.bill.reached {
            return;
        }
        if let Err(error) = self.ledger.write(&self.record()) {
            tracing::warn!(%error, "usage not written down");
        }
    }
}
