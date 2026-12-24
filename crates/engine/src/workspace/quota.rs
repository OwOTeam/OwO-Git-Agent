//! Watches the credit, so that nobody finds out only when it is gone. Each key
//! can belong to another account, and an account can hold several currencies.
//! Each of these is a purse of its own.

use std::collections::BTreeMap;
use std::sync::Mutex;

use owo_git_domain::quota::{Balance, Level, Quota};
use owo_git_domain::usage::MAIN_KEY;
use serde::{Deserialize, Serialize};

use super::keys::FoundKey;
use super::{Workspace, lock};
use crate::ai::{PROVIDERS, ProviderSpec, balances, find_provider};
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::store::{Home, read_json, write_json};

/// Providers do not like to be asked all the time.
const FRESH: i64 = 10 * 60;
/// A billion. More is a slip of the finger.
const HIGHEST: i64 = 1_000_000_000_000_000_000;
/// Prices are in dollars, so a guess is, too.
const DOLLAR: &str = "USD";

/// `anthropic`, or `deepseek/1a2b3c4d` for another key than the first.
fn account(provider: &str, key: &str) -> String {
    if key == MAIN_KEY {
        provider.to_owned()
    } else {
        format!("{provider}/{key}")
    }
}

/// `deepseek:CNY`, for providers that tell what is left.
fn purse(provider: &str, key: &str, currency: &str) -> String {
    format!("{}:{currency}", account(provider, key))
}

pub(super) struct Quotas {
    file: std::path::PathBuf,
    all: Mutex<BTreeMap<String, Quota>>,
}

impl Quotas {
    pub fn open(home: &Home) -> Result<Self> {
        let file = home.data.join("quotas.json");
        let mut all: BTreeMap<String, Quota> = read_json(&file)?.unwrap_or_default();
        // Until version 0.1.0 there was one balance for each provider.
        for spec in PROVIDERS {
            let last = all.get(spec.id).and_then(|quota| quota.last.as_ref());
            if let Some(currency) = last.map(|last| last.currency.clone())
                && let Some(quota) = all.remove(spec.id)
            {
                let name = purse(spec.id, MAIN_KEY, &currency);
                all.entry(name).or_insert(quota);
            }
        }
        Ok(Quotas {
            all: Mutex::new(all),
            file,
        })
    }

    fn get(&self, name: &str) -> Quota {
        lock(&self.all).get(name).cloned().unwrap_or_default()
    }

    /// The currencies the provider told about, with what is known about each.
    fn purses(&self, provider: &str, key: &str) -> Vec<(String, Quota)> {
        let start = purse(provider, key, "");
        let all = lock(&self.all);
        let own = all.iter().filter(|(_, quota)| quota.last.is_some());
        own.filter_map(|(name, quota)| {
            let currency = name.strip_prefix(&start)?;
            Some((currency.to_owned(), quota.clone()))
        })
        .collect()
    }

    fn change(&self, change: impl FnOnce(&mut BTreeMap<String, Quota>)) -> Result<()> {
        let mut all = lock(&self.all);
        let mut next = all.clone();
        change(&mut next);
        if next != *all {
            write_json(&self.file, &next)?;
            *all = next;
        }
        Ok(())
    }

    fn see(&self, provider: &str, key: &str, seen: Vec<Balance>) -> Result<()> {
        let at = now();
        self.change(|all| {
            let start = purse(provider, key, "");
            for (name, quota) in all.iter_mut() {
                let currency = name.strip_prefix(&start);
                let gone = |currency| !seen.iter().any(|seen| seen.currency == currency);
                if currency.is_some_and(gone) {
                    quota.first = None;
                    quota.last = None;
                }
            }
            for balance in seen {
                let name = purse(provider, key, &balance.currency);
                all.entry(name).or_default().see(balance, at);
            }
        })
    }
}

/// Amounts are billionths of the currency.
#[derive(Debug, Clone, Serialize)]
pub struct QuotaView {
    pub provider: &'static str,
    pub name: &'static str,
    /// Id and name of the key. The name is empty if the user gave it none.
    pub key: String,
    pub alias: String,
    /// The key is the one that requests are made with.
    pub used: bool,
    /// The provider says what is left. Otherwise it is the start without the
    /// cost of what was used here since.
    pub reported: bool,
    pub watched: bool,
    pub currency: String,
    pub start: Option<i64>,
    pub own_start: bool,
    pub threshold: Option<i64>,
    pub own_threshold: bool,
    /// `None` before the first answer, or without a start.
    pub left: Option<i64>,
    /// `None` also for a currency that was never paid in, next to one that was.
    pub level: Option<Level>,
    /// When it was asked or begun.
    pub since: Option<String>,
    /// Requests whose cost is not known, so that less may be left.
    pub unpriced: u64,
    /// Why the provider could not be asked. `left` is then an older answer.
    pub error: Option<&'static str>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QuotaChange {
    /// Which purse, as `QuotaView` names it.
    pub key: String,
    pub currency: String,
    pub watched: bool,
    /// `None` goes back to the first amount that was seen.
    pub start: Option<i64>,
    /// `None` goes back to a fifth of the start.
    pub threshold: Option<i64>,
    /// Counts from now on, for example after paying in.
    pub restart: bool,
}

impl Workspace {
    /// The providers that cost something and are set up, with all their keys.
    pub async fn quotas(&self, refresh: bool) -> Result<Vec<QuotaView>> {
        let mut views = Vec::new();
        for spec in PROVIDERS {
            let provider = self.view(spec).await;
            if !provider.ready || (provider.local && spec.balance.is_none()) {
                continue;
            }
            let keys = self.keys(spec).await;
            if keys.is_empty() {
                views.extend(self.credit(spec, None, refresh).await?);
            }
            for key in keys {
                views.extend(self.credit(spec, Some(key), refresh).await?);
            }
        }
        Ok(views)
    }

    /// What is left with one key, in every currency.
    async fn credit(
        &self,
        spec: &'static ProviderSpec,
        key: Option<FoundKey>,
        refresh: bool,
    ) -> Result<Vec<QuotaView>> {
        let (id, alias, used) = match &key {
            Some(key) => (key.id.clone(), key.alias.clone(), key.used),
            None => (MAIN_KEY.to_owned(), String::new(), true),
        };
        let guess = self.quotas.get(&account(spec.id, &id));
        let mut purses = self.quotas.purses(spec.id, &id);
        let watched = match purses.is_empty() {
            true => !guess.off,
            false => purses.iter().any(|(_, quota)| !quota.off),
        };
        let mut error = None;
        if let Some(path) = spec.balance
            && watched
            && (refresh || self.is_old(spec.id, &purses))
        {
            match balances(&self.connection_with(spec, key)?, path).await {
                // A service that only speaks the language of the provider.
                Ok(seen) if seen.is_empty() => {}
                Err(reason) if reason.code == "ai_not_found" => {}
                Ok(seen) => {
                    self.quotas.see(spec.id, &id, seen)?;
                    purses = self.quotas.purses(spec.id, &id);
                }
                Err(reason) => error = Some(reason.code),
            }
        }
        let view = |currency: &str, quota: &Quota, left: Option<i64>, level, at: i64| QuotaView {
            provider: spec.id,
            name: spec.name,
            key: id.clone(),
            alias: alias.clone(),
            used,
            reported: quota.last.is_some(),
            watched: !quota.off,
            currency: currency.to_owned(),
            start: quota.start(),
            own_start: quota.start.is_some(),
            threshold: quota.threshold(),
            own_threshold: quota.threshold.is_some(),
            left,
            level,
            since: (at > 0).then(|| owo_git_domain::time::rfc3339(at)),
            unpriced: 0,
            error,
        };
        if purses.is_empty() {
            // If it would tell, only not now, a guess could be in another currency.
            let (left, unpriced) = match error {
                Some(_) => (None, 0),
                None => self.estimate(spec.id, &id, &guess)?,
            };
            let level = left.map(|left| guess.level(left));
            let view = view(DOLLAR, &guess, left, level, guess.since);
            return Ok(vec![QuotaView { unpriced, ..view }]);
        }
        let amount = |quota: &Quota| quota.last.as_ref().map_or(0, |last| last.amount);
        let funded = purses.iter().any(|(_, quota)| amount(quota) > 0);
        let views = purses.iter().map(|(currency, quota)| {
            let left = amount(quota);
            // Nobody misses dollars in an account that only ever had yuan.
            let unused = funded && left == 0 && quota.start() == Some(0);
            let level = (!unused).then(|| quota.level(left));
            view(currency, quota, Some(left), level, quota.checked_at)
        });
        Ok(views.collect())
    }

    /// Another key can belong to another account. What the user entered stays.
    pub(super) fn forget_balance(&self, provider: &str, key: &str) -> Result<()> {
        self.quotas.see(provider, key, Vec::new())
    }

    /// The key is gone, and everything about it.
    pub(super) fn forget_quota(&self, provider: &str, key: &str) -> Result<()> {
        let (name, start) = (account(provider, key), purse(provider, key, ""));
        self.quotas.change(|all| {
            all.retain(|other, _| *other != name && !other.starts_with(&start));
        })
    }

    fn is_old(&self, provider: &str, purses: &[(String, Quota)]) -> bool {
        let asked = purses.iter().map(|(_, quota)| quota.checked_at).min();
        asked.is_none_or(|asked| now() - asked > FRESH || self.ledger.last_use(provider) >= asked)
    }

    /// The start without what was used here since it was entered.
    fn estimate(&self, provider: &str, key: &str, quota: &Quota) -> Result<(Option<i64>, u64)> {
        let Some(start) = quota.start else {
            return Ok((None, 0));
        };
        let (cost, unpriced) = self.ledger.spent(provider, key, quota.since)?;
        Ok((Some(start.saturating_sub_unsigned(cost)), unpriced))
    }

    pub async fn change_quota(&self, id: &str, change: QuotaChange) -> Result<QuotaView> {
        let wrong = |what: &str| EngineError::new("bad_request", what);
        let spec = find_provider(id).ok_or_else(|| EngineError::new("unknown_provider", id))?;
        let fits = |amount: &i64| (0..=HIGHEST).contains(amount);
        if !change.start.iter().chain(&change.threshold).all(fits) {
            return Err(wrong("amount"));
        }
        let mut keys = self.keys(spec).await.into_iter();
        let key = keys.find(|key| key.id == change.key);
        if key.is_none() && change.key != MAIN_KEY {
            return Err(wrong("key"));
        }
        let purses = self.quotas.purses(id, &change.key);
        let name = if purses.iter().any(|(name, _)| *name == change.currency) {
            purse(id, &change.key, &change.currency)
        } else if purses.is_empty() && change.currency == DOLLAR {
            account(id, &change.key)
        } else {
            return Err(wrong("currency"));
        };
        self.quotas.change(|all| {
            let quota = all.entry(name).or_default();
            if change.restart {
                quota.first = quota.last.clone();
            }
            if change.restart || change.start != quota.start {
                quota.since = now();
            }
            quota.start = change.start;
            quota.threshold = change.threshold;
            quota.off = !change.watched;
        })?;
        let mut views = self.credit(spec, key, false).await?.into_iter();
        let same = views.find(|view| view.currency == change.currency);
        same.ok_or_else(|| wrong("currency"))
    }
}
