//! One decision for tasks, the terminal hook and the two interfaces. Only the
//! user interface can grant an exception, and only for the reset it showed.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Mutex;

use owo_git_domain::model::Language;
use owo_git_domain::plan::{Plan, Window};
use owo_git_domain::time::rfc3339;
use serde::{Deserialize, Serialize};

use super::plans::FRESH;
use super::{PlanChange, Program, Workspace, lock};
use crate::error::{EngineError, Result};
use crate::ledger::now;
use crate::speak::{Message, Words};
use crate::store::{Home, read_json, write_json};

/// Neither plans.json nor plans.more.json can take a new field (ADR-0061).
pub(super) struct Reserves {
    file: PathBuf,
    rows: Mutex<BTreeMap<Program, Choice>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Choice {
    remind_only: bool,
    allowed_until: Option<i64>,
    // The two limits can overlap. Acknowledging one must not forget the other.
    notified: BTreeSet<(i64, i64)>,
    seen: BTreeSet<(i64, i64)>,
}

impl Reserves {
    pub fn open(home: &Home) -> Result<Self> {
        let file = home.data.join("reserves.json");
        let rows = Mutex::new(read_json(&file)?.unwrap_or_default());
        Ok(Self { file, rows })
    }

    fn choice(&self, program: Program) -> Choice {
        lock(&self.rows).get(&program).cloned().unwrap_or_default()
    }

    fn update<T>(&self, program: Program, change: impl FnOnce(&mut Choice) -> T) -> Result<T> {
        let mut rows = lock(&self.rows);
        let mut next = rows.clone();
        let choice = next.entry(program).or_default();
        let now = now();
        choice.seen.retain(|(_, at)| *at > now);
        choice.notified.retain(|(_, at)| *at > now);
        choice.allowed_until = choice.allowed_until.filter(|at| *at > now);
        let result = change(choice);
        if *choice == Choice::default() {
            next.remove(&program);
        }
        if *rows != next {
            write_json(&self.file, &next)?;
            *rows = next;
        }
        Ok(result)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct ReserveHit {
    pub minutes: i64,
    pub keep: u8,
    pub left: u8,
    pub resets_at: i64,
    pub expires_at: i64,
}

impl ReserveHit {
    fn key(self) -> (i64, i64) {
        (self.minutes, self.resets_at)
    }

    pub fn error(self) -> EngineError {
        EngineError::new("agent_reserve_reached", rfc3339(self.resets_at))
    }
}

#[derive(Debug, Clone, Serialize)]
pub struct ReserveView {
    pub minutes: i64,
    pub keep: u8,
    pub left: u8,
    pub resets_at: String,
    pub expires_at: String,
    pub seen: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct GuardView {
    pub stop_at_reserve: bool,
    pub allowed_until: Option<String>,
    pub hold_connected: bool,
    pub reserve: Option<ReserveView>,
}

impl GuardView {
    pub fn stops_tasks(&self) -> bool {
        self.stop_at_reserve && self.allowed_until.is_none()
    }
}

impl Workspace {
    /// A sparse update for another model does not freshen this reading.
    pub(super) fn reached_window(
        &self,
        id: &str,
        plan: &Plan,
        window: &Window,
        at: i64,
    ) -> Option<ReserveHit> {
        if plan.reached(window, at) != Some(true) || window.resets_at? <= at {
            return None;
        }
        let pace = self.plans.paces.outlook(id, window, at);
        let read = pace.readings.last()?.0.min(plan.checked_at);
        if !(0..FRESH).contains(&at.saturating_sub(read)) {
            return None;
        }
        // Track keeps the first reset of a period even if it drifts a little.
        let resets_at = pace.resets_at?;
        Some(ReserveHit {
            minutes: window.minutes?,
            keep: plan.keep_for(window)?,
            left: window.left(at),
            resets_at,
            expires_at: (read + FRESH).min(resets_at).min(window.resets_at?),
        })
    }

    fn hit(&self, program: Program) -> Option<ReserveHit> {
        let id = program.id();
        let (plan, answer) = self.plan_row(id);
        let account = answer?.ok()?;
        if !account.signed_in || !account.subscription || account.gateway {
            return None;
        }
        let at = now();
        plan.windows
            .iter()
            .filter_map(|window| self.reached_window(id, &plan, window, at))
            .min_by_key(|hit| hit.resets_at)
    }

    pub(super) fn reserve_stop(&self, agent: impl Into<Program>) -> Option<ReserveHit> {
        let program = agent.into();
        let hit = self.hit(program)?;
        let choice = self.reserves.choice(program);
        (!choice.remind_only && !choice.allowed_until.is_some_and(|at| at > now())).then_some(hit)
    }

    pub(super) fn guard_view(&self, program: Program) -> GuardView {
        let choice = self.reserves.choice(program);
        let reserve = self.hit(program).map(|hit| ReserveView {
            minutes: hit.minutes,
            keep: hit.keep,
            left: hit.left,
            resets_at: rfc3339(hit.resets_at),
            expires_at: rfc3339(hit.expires_at),
            seen: choice.seen.contains(&hit.key()),
        });
        let agent = program.as_agent();
        GuardView {
            stop_at_reserve: agent.is_some() && !choice.remind_only,
            allowed_until: choice.allowed_until.filter(|at| *at > now()).map(rfc3339),
            hold_connected: agent.is_some_and(|agent| self.hold_connected(agent)),
            reserve,
        }
    }

    pub(super) fn change_reserve(&self, program: Program, change: &PlanChange) -> Result<()> {
        let mut hit = None;
        if change.seen_reset.is_some() || change.allow_until_reset == Some(true) {
            let current = self
                .hit(program)
                .ok_or_else(|| EngineError::code("git_outdated_view"))?;
            if change.seen_reset.as_deref() != Some(&rfc3339(current.resets_at)) {
                return Err(EngineError::code("git_outdated_view"));
            }
            hit = Some(current);
        }
        self.reserves.update(program, |choice| {
            if let Some(stop) = change.stop_at_reserve {
                choice.remind_only = !stop;
            }
            if let Some(hit) = hit {
                choice.seen.insert(hit.key());
            }
            if let Some(allow) = change.allow_until_reset {
                choice.allowed_until = hit.filter(|_| allow).map(|hit| hit.resets_at);
            }
        })?;
        self.reserve_changed(program);
        Ok(())
    }

    /// One system message per period, across windows and service restarts.
    pub(super) fn reserve_changed(&self, program: Program) {
        self.refresh_reserve_gate();
        self.notify_reserve(program);
    }

    pub(super) fn notify_reserve(&self, program: Program) {
        let Some(hit) = self.hit(program) else { return };
        let alert = self.reserves.update(program, |choice| {
            if choice.allowed_until.is_some() || !choice.notified.insert(hit.key()) {
                return None;
            }
            Some(program.as_agent().is_some() && !choice.remind_only)
        });
        let Ok(Some(stop)) = alert else { return };
        tracing::info!(?program, minutes = hit.minutes, stop, "reserve");
        let speaker = self.speaker().clone();
        if speaker.patience().is_none() {
            return;
        }
        let outside = stop
            && program
                .as_agent()
                .is_some_and(|agent| self.hold_connected(agent));
        let words = Words::new(self.language(), |language| {
            notice(program.name(), hit, stop, outside, language)
        });
        tokio::spawn(async move {
            speaker.say(&words).await;
        });
    }
}

fn notice(name: &str, hit: ReserveHit, stop: bool, outside: bool, language: Language) -> Message {
    let keep = hit.keep;
    let reset = rfc3339(hit.resets_at);
    let at = format!("{} UTC", reset.trim_end_matches('Z').replace('T', " "));
    let (title, text) = match language {
        Language::Chinese => {
            let action = if outside {
                "，已让它停下"
            } else if stop {
                "，已暂停派活"
            } else {
                ""
            };
            (
                format!("{name} 用到了你留的 {keep}%{action}"),
                format!("{at} 重置。"),
            )
        }
        Language::German => {
            let action = if outside {
                " Stopp angefordert."
            } else if stop {
                " Aufgaben pausiert."
            } else {
                ""
            };
            (
                format!("{name} hat deine Reserve von {keep} % erreicht."),
                format!("Zurückgesetzt am {at}.{action}"),
            )
        }
        Language::English => {
            let action = if outside {
                " Asked to stop."
            } else if stop {
                " Tasks paused."
            } else {
                ""
            };
            (
                format!("{name} reached your {keep}% reserve."),
                format!("Resets at {at}.{action}"),
            )
        }
    };
    Message { title, text }
}
