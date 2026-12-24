//! Watches the credit, so that nobody finds out only when it is gone.

use std::collections::BTreeMap;
use std::sync::Mutex;

use owo_git_domain::quota::{Balance, Level, Quota};
use serde::{Deserialize, Serialize};

use super::{Workspace, lock};
use crate::ai::{PROVIDERS, ProviderSpec, balance, find_provider};
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::store::{Home, read_json, write_json};

/// Providers do not like to be asked all the time.
const FRESH: i64 = 10 * 60;
/// A billion. More is a slip of the finger.
const HIGHEST: i64 = 1_000_000_000_000_000_000;

pub(super) struct Quotas {
    file: std::path::PathBuf,
    all: Mutex<BTreeMap<String, Quota>>,
}

impl Quotas {
    pub fn open(home: &Home) -> Result<Self> {
        let file = home.data.join("quotas.json");
        let all = read_json(&file)?.unwrap_or_default();
        Ok(Quotas {
            all: Mutex::new(all),
            file,
        })
    }

    fn get(&self, id: &str) -> Quota {
        lock(&self.all).get(id).cloned().unwrap_or_default()
    }

    fn change(&self, id: &str, change: impl FnOnce(&mut Quota)) -> Result<()> {
        let mut all = lock(&self.all);
        let mut next = all.clone();
        change(next.entry(id.to_owned()).or_default());
        write_json(&self.file, &next)?;
        *all = next;
        Ok(())
    }
}

/// Amounts are billionths of the currency.
#[derive(Debug, Clone, Serialize)]
pub struct QuotaView {
    pub provider: &'static str,
    pub name: &'static str,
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
    pub watched: bool,
    /// `None` goes back to the first amount that was seen.
    pub start: Option<i64>,
    /// `None` goes back to a fifth of the start.
    pub threshold: Option<i64>,
    /// Counts from now on, for example after paying in.
    pub restart: bool,
}

impl Workspace {
    /// The providers that cost something and are set up.
    pub async fn quotas(&self, refresh: bool) -> Result<Vec<QuotaView>> {
        let mut views = Vec::new();
        for spec in PROVIDERS {
            let provider = self.view(spec).await;
            if provider.ready && (!provider.local || spec.balance.is_some()) {
                views.push(self.quota(spec, refresh).await?);
            }
        }
        Ok(views)
    }

    async fn quota(&self, spec: &'static ProviderSpec, refresh: bool) -> Result<QuotaView> {
        let mut quota = self.quotas.get(spec.id);
        let mut error = None;
        if let Some(path) = spec.balance
            && !quota.off
            && (refresh || self.is_old(spec.id, &quota))
        {
            let connection = self.connection(spec.id).await?;
            match balance(&connection, path).await {
                Ok(Some(seen)) => {
                    self.quotas
                        .change(spec.id, |quota| quota.see(seen, now()))?;
                    quota = self.quotas.get(spec.id);
                }
                Ok(None) => {}
                // A service that only speaks the language of the provider.
                Err(reason) if reason.code == "ai_not_found" => {}
                Err(reason) => error = Some(reason.code),
            }
        }
        let reported = quota.last.is_some();
        let (left, unpriced) = if let Some(Balance { amount, .. }) = quota.last {
            (Some(amount), 0)
        } else if error.is_some() {
            // It would tell, only not now. A guess could be in another currency.
            (None, 0)
        } else {
            self.estimate(spec.id, &quota)?
        };
        let at = if reported {
            quota.checked_at
        } else {
            quota.since
        };
        Ok(QuotaView {
            provider: spec.id,
            name: spec.name,
            reported,
            watched: !quota.off,
            currency: quota
                .last
                .as_ref()
                .map_or("USD", |last| &last.currency)
                .to_owned(),
            start: quota.start(),
            own_start: quota.start.is_some(),
            threshold: quota.threshold(),
            own_threshold: quota.threshold.is_some(),
            left,
            level: left.map(|left| quota.level(left)),
            since: (at > 0).then(|| owo_git_domain::time::rfc3339(at)),
            unpriced,
            error,
        })
    }

    /// Another key can belong to another account.
    pub(super) fn forget_balance(&self, id: &str) -> Result<()> {
        if self.quotas.get(id).last.is_none() {
            return Ok(());
        }
        self.quotas.change(id, |quota| {
            quota.first = None;
            quota.last = None;
        })
    }

    fn is_old(&self, id: &str, quota: &Quota) -> bool {
        quota.last.is_none()
            || now() - quota.checked_at > FRESH
            || self.ledger.last_use(id) >= quota.checked_at
    }

    /// The start without what was used here since it was entered.
    fn estimate(&self, id: &str, quota: &Quota) -> Result<(Option<i64>, u64)> {
        let Some(start) = quota.start else {
            return Ok((None, 0));
        };
        let (cost, unpriced) = self.ledger.spent(id, quota.since)?;
        Ok((Some(start.saturating_sub_unsigned(cost)), unpriced))
    }

    pub async fn change_quota(&self, id: &str, change: QuotaChange) -> Result<QuotaView> {
        let spec = find_provider(id).ok_or_else(|| EngineError::new("unknown_provider", id))?;
        let fits = |amount: &i64| (0..=HIGHEST).contains(amount);
        if !change.start.iter().chain(&change.threshold).all(fits) {
            return Err(EngineError::new("bad_request", "amount"));
        }
        self.quotas.change(id, |quota| {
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
        self.quota(spec, false).await
    }
}
