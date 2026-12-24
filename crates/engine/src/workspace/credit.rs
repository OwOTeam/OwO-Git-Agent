//! One day of using models: what it took, and what was left of the credit.

use std::collections::BTreeMap;

use owo_git_domain::credit::movement;
use owo_git_domain::time::day_start;
use owo_git_domain::usage::MAIN_KEY;
use serde::Serialize;

use super::quota::{DOLLAR, account};
use super::usage::{DAY, UsageView, check_offset};
use super::{Workspace, keys::FoundKey};
use crate::ai::{PROVIDERS, ProviderSpec, find_provider};
use crate::error::{EngineError, Result};

#[derive(Debug, Clone, Serialize)]
pub struct DayView {
    pub usage: UsageView,
    /// Only what is known about this day.
    pub credit: Vec<DayCredit>,
}

/// Amounts are billionths of the currency.
#[derive(Debug, Clone, Serialize)]
pub struct DayCredit {
    pub provider: String,
    pub name: String,
    pub key: String,
    /// Empty if the key has no name or is gone.
    pub alias: String,
    /// The provider said so. Otherwise it is worked out from the usage here.
    pub reported: bool,
    pub currency: String,
    pub before: i64,
    pub after: i64,
    pub used: i64,
    pub added: i64,
}

impl Workspace {
    /// `day` is such as `2026-12-24`, for a clock that is `offset` minutes ahead
    /// of UTC. Agents have a subscription, so there is no credit to show.
    pub async fn usage_day(&self, day: &str, offset: i64, agents: bool) -> Result<DayView> {
        check_offset(offset)?;
        let start = day_start(day).ok_or_else(|| EngineError::new("bad_request", "day"))?;
        let from = start - offset * 60;
        let usage = self.usage_between(start, start, offset, agents)?;
        if agents {
            let credit = Vec::new();
            return Ok(DayView { usage, credit });
        }
        let mut names = BTreeMap::new();
        let mut credit = Vec::new();
        for spec in PROVIDERS {
            let keys = self.keys(spec).await;
            if keys.is_empty() {
                credit.extend(self.estimated(spec, None, from)?);
            }
            for key in &keys {
                credit.extend(self.estimated(spec, Some(key), from)?);
                names.insert((spec.id.to_owned(), key.id.clone()), key.alias.clone());
            }
        }
        credit.extend(self.reported(&names, from)?);
        credit.sort_by(|one, other| one.name.cmp(&other.name));
        Ok(DayView { usage, credit })
    }

    /// From what the providers answered on that day.
    fn reported(
        &self,
        names: &BTreeMap<(String, String), String>,
        from: i64,
    ) -> Result<Vec<DayCredit>> {
        let mut purses: BTreeMap<_, Vec<_>> = BTreeMap::new();
        // What changed over several days does not belong to the last of them.
        for seen in self.quotas.history(from - DAY, from + DAY)? {
            let purse = ((seen.provider, seen.key), seen.currency);
            purses
                .entry(purse)
                .or_default()
                .push((seen.at, seen.amount));
        }
        let mut found = Vec::new();
        for ((owner, currency), seen) in purses {
            let Some(moved) = movement(&seen, from, from + DAY) else {
                continue;
            };
            let (provider, key) = owner.clone();
            found.push(DayCredit {
                name: find_provider(&provider)
                    .map_or_else(|| provider.clone(), |spec| spec.name.to_owned()),
                alias: names.get(&owner).cloned().unwrap_or_default(),
                provider,
                key,
                reported: true,
                currency,
                before: moved.before,
                after: moved.after,
                used: moved.used,
                added: moved.added,
            });
        }
        // Nobody misses dollars in an account that only ever had yuan.
        let unused = |item: &DayCredit| item.before == 0 && item.after == 0 && item.added == 0;
        let same = |one: &DayCredit, other: &DayCredit| {
            (&one.provider, &one.key) == (&other.provider, &other.key)
        };
        let all = found.clone();
        found.retain(|item| {
            !unused(item) || !all.iter().any(|other| same(item, other) && !unused(other))
        });
        Ok(found)
    }

    /// The start that the user entered, without what was used here until then.
    fn estimated(
        &self,
        spec: &ProviderSpec,
        key: Option<&FoundKey>,
        from: i64,
    ) -> Result<Option<DayCredit>> {
        let id = key.map_or(MAIN_KEY, |key| &key.id);
        let quota = self.quotas.get(&account(spec.id, id));
        let Some(start) = quota.start else {
            return Ok(None);
        };
        let to = from + DAY;
        if quota.off || quota.since >= to || self.quotas.is_reported(spec.id, id) {
            return Ok(None);
        }
        let left = |at: i64| {
            let (cost, _) = self.ledger.spent(spec.id, id, quota.since, at)?;
            Ok::<_, EngineError>(start.saturating_sub_unsigned(cost))
        };
        let (before, after) = (left(from.max(quota.since))?, left(to)?);
        Ok(Some(DayCredit {
            provider: spec.id.to_owned(),
            name: spec.name.to_owned(),
            key: id.to_owned(),
            alias: key.map_or_else(String::new, |key| key.alias.clone()),
            reported: false,
            currency: DOLLAR.to_owned(),
            before,
            after,
            used: before - after,
            added: 0,
        }))
    }
}
