//! A short-lived sign for each agent at its reserve line (FR-202). Without it
//! the hook need not even read a command unless Git is held. The sign itself
//! is never an answer. Its keys open no Git request, nor another agent's sign.

use std::collections::BTreeMap;

use owo_git_domain::programs::Program;
use serde::{Deserialize, Serialize};

use super::Gate;
use super::service::{Clock, reserve_reason};
use crate::error::Result;
use crate::ledger::now;
use crate::store::{Home, read_json, write_json};

const FILE: &str = "reserve-gate.json";

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Sign {
    expires_at: i64,
    pub(super) gate: Gate,
}

impl Sign {
    pub fn reason(&self, clock: &Clock) -> Option<String> {
        if self.expires_at <= now() {
            return None;
        }
        let reason = reserve_reason(&self.gate, clock)?;
        (self.expires_at > now()).then_some(reason)
    }
}

#[derive(Default, Serialize, Deserialize)]
pub(crate) struct ReserveGates(BTreeMap<Program, Sign>);

impl ReserveGates {
    /// One open per hook, even for a line that starts several agents.
    pub(super) fn find(home: &Home) -> Option<Self> {
        let mut signs = read_json::<Self>(&home.data.join(FILE)).ok()??;
        let at = now();
        signs.0.retain(|_, sign| sign.expires_at > at);
        (!signs.0.is_empty()).then_some(signs)
    }

    pub(super) fn sign(&self, program: Program) -> Option<&Sign> {
        self.0.get(&program)
    }

    /// The service has just started. A sign from a crash no longer applies.
    pub fn clear(home: &Home) {
        let _ = std::fs::remove_file(home.data.join(FILE));
    }

    pub fn publish(&mut self, home: &Home, port: u16, wanted: &[(Program, i64)]) -> Result<()> {
        if wanted.is_empty() {
            self.close(home);
            return Ok(());
        }
        let unchanged = wanted.iter().all(|(agent, expires_at)| {
            self.0
                .get(agent)
                .is_some_and(|sign| sign.expires_at == *expires_at && sign.gate.port == port)
        });
        if unchanged && self.0.len() == wanted.len() && home.data.join(FILE).is_file() {
            return Ok(());
        }
        let mut next = Self::default();
        for &(agent, expires_at) in wanted {
            // Keep the keys: a hook can already be on the way.
            let gate = match self.0.get(&agent) {
                Some(sign) if sign.gate.port == port => sign.gate.clone(),
                _ => Gate::new(port)?,
            };
            next.0.insert(agent, Sign { expires_at, gate });
        }
        write_json(&home.data.join(FILE), &next)?;
        *self = next;
        Ok(())
    }

    /// As for gate.json, leave a sign by a later service alone.
    pub fn close(&mut self, home: &Home) {
        if self.0.is_empty() {
            return;
        }
        if let Ok(Some(current)) = read_json::<Self>(&home.data.join(FILE))
            && current
                .0
                .values()
                .any(|sign| self.knows(&sign.gate.key).is_some())
        {
            Self::clear(home);
        }
        self.0.clear();
    }

    fn knows(&self, key: &str) -> Option<(Program, &Sign)> {
        self.0
            .iter()
            .find_map(|(&agent, sign)| sign.gate.accepts(key).then_some((agent, sign)))
    }

    pub fn answer(&self, key: &str) -> Option<(Program, String)> {
        let (agent, sign) = self.knows(key)?;
        (sign.expires_at > now()).then(|| (agent, sign.gate.answer.clone()))
    }
}
