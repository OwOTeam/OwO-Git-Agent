//! What Claude Code used, and who pays for it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use owo_git_domain::plan::Payer;
use owo_git_domain::release::is_newer;
use owo_git_domain::usage::{Paid, Tokens};
use serde_json::{Value, json};
use tokio::task::JoinHandle;

use super::super::{Event, Used};
use super::paid_by_login;

/// How long the end of a turn waits for who is signed in.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(5);
/// Names the question about what was used before, and its answer.
const BEFORE: &str = "before";
/// Since this version, a process can go on counting where another one ended.
const GOES_ON_SINCE: &str = "2.1.277";

/// What each model has used so far, and what that cost in billionths of a
/// dollar, if anybody knows.
type Totals = BTreeMap<String, (Tokens, Option<u64>)>;

#[derive(Default)]
pub struct Counter {
    program: PathBuf,
    folder: PathBuf,
    /// Requests go to another address, which has prices of its own.
    gateway: bool,
    paid: Option<Paid>,
    /// Asks who is signed in while the agent works.
    login: Option<JoinHandle<Option<Paid>>>,
    /// Whether the subscription pays, or the credits beside it.
    payer: Payer,
    /// The model that has answered since the last numbers.
    answered: Option<String>,
    /// Claude Code adds up over the whole process: tokens, and what they cost.
    /// Since 2.1.277 it goes on from the last process of the conversation that
    /// could end by itself. Ours are killed after each turn. One in a terminal
    /// ends by itself, and then every later turn begins with what was used
    /// until then. So this begins with that, too (`begins_at`).
    counted: Totals,
    /// The next totals may contain what was used before, and nobody has said
    /// how much that was.
    is_unsure: bool,
}

impl Counter {
    // The workspace checked the account before consent. Do not start a
    // second process that could outlive the one answering the question.
    pub(super) fn for_copy(paid: Option<Paid>) -> Self {
        Counter {
            paid,
            is_unsure: true,
            payer: Payer::new(paid.map(|who| who == Paid::Credits)),
            ..Counter::default()
        }
    }

    pub fn new(program: PathBuf, folder: PathBuf, gateway: bool, beyond: Option<bool>) -> Self {
        Counter {
            program,
            folder,
            gateway,
            payer: Payer::new(beyond),
            ..Counter::default()
        }
    }

    /// The first message says where the key comes from. Without one, somebody
    /// is signed in, and it has to be known by the time the numbers come.
    pub async fn see_who_pays(&mut self, message: &Value) {
        match message["type"].as_str() {
            Some("result") => self.wait_for_login().await,
            Some("rate_limit_event") => {
                let limits = &message["rate_limit_info"];
                let beyond = limits["isUsingOverage"] == true || limits["overageInUse"] == true;
                self.payer.told(Some(beyond));
            }
            // Not a word of a model, but of Claude Code itself.
            Some("assistant") if message["message"]["model"] != "<synthetic>" => {
                let model = message["message"]["model"].as_str();
                self.answered = Some(model.unwrap_or_default().to_owned());
            }
            _ => {}
        }
        if message["type"] != "system" || message["subtype"] != "init" {
            return;
        }
        // An earlier version begins at zero, whatever it answers.
        let version = message["claude_code_version"].as_str();
        self.is_unsure &= !version.is_some_and(|version| is_newer(GOES_ON_SINCE, version));
        if self.gateway {
            return;
        }
        (self.paid, self.login) = match message["apiKeySource"].as_str() {
            Some("ANTHROPIC_API_KEY" | "apiKeyHelper" | "/login managed key") => {
                (Some(Paid::Key), None)
            }
            Some("none") => {
                let (program, folder) = (self.program.clone(), self.folder.clone());
                let asking = async move { paid_by_login(&program, &folder).await };
                (None, Some(tokio::spawn(asking)))
            }
            _ => (None, None),
        };
    }

    async fn wait_for_login(&mut self) {
        if let Some(login) = self.login.take() {
            let answer = tokio::time::timeout(LOGIN_TIMEOUT, login).await;
            self.paid = answer.ok().and_then(|paid| paid.ok()).flatten();
        }
    }

    /// Who pays for what was used since the last time somebody asked.
    fn payer(&mut self) -> Option<Paid> {
        let paid = self.payer.since_last();
        if self.paid == Some(Paid::Plan) {
            paid
        } else {
            self.paid
        }
    }

    /// For a turn without a result: the connection broke, or it did not stop.
    /// A model has worked, and nobody says how much that was.
    pub async fn give_up(&mut self) -> Option<Event> {
        let model = self.answered.take()?;
        self.wait_for_login().await;
        Some(unknown(model, self.payer()))
    }

    /// Asks what the numbers of this process begin with. Nothing of that gets
    /// into the conversation. The numbers in the text of `/usage` are rounded,
    /// these are not. Tried with 2.1.358 on 2026-12-26.
    pub fn question(&mut self) -> Value {
        self.is_unsure = true;
        json!({ "type": "control_request", "request_id": BEFORE,
            "request": { "subtype": "get_usage", "skip_behaviors": true } })
    }

    /// Whether the message is the answer. Without all of the numbers in it, it
    /// is not known where this process begins.
    pub fn begins_at(&mut self, message: &Value) -> bool {
        let answer = &message["response"];
        if message["type"] != "control_response" || answer["request_id"] != BEFORE {
            return false;
        }
        if let Some(counted) = totals(&answer["response"]["session"]["model_usage"]) {
            (self.counted, self.is_unsure) = (counted, false);
        }
        true
    }

    /// What the turn has used, by the `modelUsage` at its end.
    pub fn count(&mut self, models: &Value) -> Vec<Event> {
        let answered = self.answered.take();
        let payer = self.payer();
        let now = totals(models).filter(|now| !now.is_empty());
        let more = now.map(|now| self.more(now)).unwrap_or_default();
        let used = more.into_iter().map(|(model, tokens, cost)| {
            // A cloud sends a bill of its own.
            let provider = models[&model]["provider"].as_str();
            let paid = payer.filter(|_| provider.is_none_or(|name| name == "firstParty"));
            Event::Used(Used {
                model,
                tokens,
                paid,
                cost: cost.filter(|_| matches!(paid, Some(Paid::Key | Paid::Credits))),
                total: None,
            })
        });
        let mut events: Vec<Event> = used.collect();
        // A model has worked, and nobody says how much that was.
        if events.is_empty() {
            events.extend(answered.map(|model| unknown(model, payer)));
        }
        events
    }

    /// What was added since the last totals. Nothing if they may contain
    /// something else: that must not be written down as if it were certain.
    fn more(&mut self, now: Totals) -> Vec<(String, Tokens, Option<u64>)> {
        let mut old = std::mem::replace(&mut self.counted, now.clone());
        let is_gone = old.keys().any(|model| !now.contains_key(model));
        if std::mem::take(&mut self.is_unsure) || is_gone {
            tracing::warn!("what this turn has used is not known");
            return Vec::new();
        }
        // They began anew, as after `/clear`: all models at once, and what they
        // cost, too. A sum that is less than before does not contain it.
        let is_less = |(model, (tokens, cost)): (&String, &(Tokens, Option<u64>))| {
            let (sum, all) = &now[model];
            sum.since(tokens).is_none() || all.zip(*cost).is_some_and(|(all, cost)| all < cost)
        };
        if old.iter().any(is_less) {
            old.clear();
        }
        let more = now.into_iter().filter_map(|(model, (sum, all))| {
            let (tokens, cost) = old
                .get(&model)
                .copied()
                .unwrap_or((Tokens::default(), Some(0)));
            let more = sum.since(&tokens)?;
            let cost = all.zip(cost).and_then(|(all, cost)| all.checked_sub(cost));
            (more != Tokens::default()).then_some((model, more, cost))
        });
        more.collect()
    }
}

/// A model has worked, but not a single number is known.
fn unknown(model: String, paid: Option<Paid>) -> Event {
    Event::Used(Used {
        model,
        paid,
        ..Used::default()
    })
}

/// `None` if something is missing. As a zero, it would count as new later on.
fn totals(models: &Value) -> Option<Totals> {
    let models = models.as_object()?.iter();
    let told = models.map(|(model, usage)| Some((model.clone(), told(usage)?)));
    told.collect()
}

/// What a model has used so far, and what that cost. This is an estimate of
/// Claude Code itself, which knows the size and kind of each request.
fn told(usage: &Value) -> Option<(Tokens, Option<u64>)> {
    let tokens = Tokens {
        input: usage["inputTokens"].as_u64()?,
        cached: usage["cacheReadInputTokens"].as_u64()?,
        cache_write: usage["cacheCreationInputTokens"].as_u64()?,
        output: usage["outputTokens"].as_u64()?,
    };
    let dollars = usage["costUSD"].as_f64().filter(|cost| *cost >= 0.0);
    let dollars = dollars.filter(|_| usage["costBasis"] != "unknown");
    Some((tokens, dollars.map(|cost| (cost * 1e9).round() as u64)))
}

#[cfg(test)]
mod tests;
