//! Quota readings and the separately refreshed Antigravity tier.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use owo_git_domain::plan::Plan;
use owo_git_domain::visits::tidy;

use super::{FRESH, lock};
use crate::agents::Account;
use crate::agents::antigravity::{invalidates_tier, tier};
use crate::error::Result;
use crate::ledger::now;
use crate::store::{PlanTier, read_plans, write_plan_tier, write_plans};

const DAY: i64 = 24 * 60 * 60;

pub(super) struct Saved {
    file: PathBuf,
    state: Mutex<State>,
}

struct State {
    rows: BTreeMap<String, Plan>,
    tier: Option<PlanTier>,
    asking_tier: bool,
}

impl Saved {
    pub(super) fn open(file: PathBuf) -> Result<Self> {
        let (rows, tier) = read_plans(&file)?;
        let state = State {
            rows,
            tier,
            asking_tier: false,
        };
        Ok(Self {
            file,
            state: Mutex::new(state),
        })
    }

    pub(super) fn row(&self, id: &str) -> Option<Plan> {
        lock(&self.state).rows.get(id).cloned()
    }

    pub(super) fn change(&self, id: &str, change: impl FnOnce(&mut Plan)) -> Result<()> {
        let mut state = lock(&self.state);
        let mut next = state.rows.clone();
        change(next.entry(id.to_owned()).or_default());
        write_plans(&self.file, &next, state.tier.as_ref())?;
        state.rows = next;
        Ok(())
    }

    pub(super) fn tier_name(&self) -> Option<String> {
        lock(&self.state)
            .tier
            .as_ref()?
            .name
            .as_deref()
            .and_then(tidy)
    }

    pub(super) fn after_antigravity_usage(
        self: &Arc<Self>,
        program: &Path,
        folder: &Path,
        answer: &Result<Account>,
        refresh: bool,
    ) {
        let mut state = lock(&self.state);
        match answer {
            Ok(account) if account.signed_in && account.subscription => {}
            Err(error) if invalidates_tier(error) => {
                if state.tier.take().is_some() {
                    let _ = write_plan_tier(&self.file, None);
                }
                return;
            }
            _ => return,
        }
        let asked_at = now();
        let interval = if refresh { FRESH } else { DAY };
        if state.asking_tier
            || state
                .tier
                .as_ref()
                .is_some_and(|tier| asked_at.saturating_sub(tier.asked_at) <= interval)
        {
            return;
        }
        state.asking_tier = true;
        let tier = state.tier.get_or_insert(PlanTier {
            asked_at,
            name: None,
            session_id: None,
        });
        tier.asked_at = asked_at;
        let previous = tier.session_id.clone();
        let _ = write_plan_tier(&self.file, state.tier.as_ref());
        let saved = Arc::clone(self);
        let program = program.to_owned();
        let folder = folder.join("antigravity-tier");
        tokio::spawn(async move {
            let found = tier::read(&program, &folder, previous.as_deref()).await;
            let mut state = lock(&saved.state);
            state.asking_tier = false;
            // Signing out while ACP was open invalidates its answer, too. Without
            // an answer, the name from last time stays: it is hardly another one.
            if let (Some(tier), Some(found)) = (&mut state.tier, found) {
                tier.name = found.name;
                tier.session_id = Some(found.session_id);
                let _ = write_plan_tier(&saved.file, state.tier.as_ref());
            }
        });
    }
}
