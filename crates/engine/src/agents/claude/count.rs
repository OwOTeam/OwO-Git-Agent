//! What Claude Code used, and who pays for it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

use owo_git_domain::plan::Payer;
use owo_git_domain::usage::{Paid, Tokens};
use serde_json::Value;
use tokio::task::JoinHandle;

use super::super::{Event, Used};
use super::paid_by_login;

/// How long the end of a turn waits for who is signed in.
const LOGIN_TIMEOUT: Duration = Duration::from_secs(5);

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
    /// Since 2.1.277 it goes on from the last process of a conversation, but only
    /// if that one could end by itself. Ours is killed after each turn, so the
    /// next one begins at zero. Tried with 2.1.358 on 2026-12-26.
    counted: BTreeMap<String, (Tokens, u64)>,
}

impl Counter {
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
        if message["type"] != "system" || message["subtype"] != "init" || self.gateway {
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
        Some(Event::Used(Used {
            model,
            paid: self.payer(),
            ..Used::default()
        }))
    }

    pub fn count(&mut self, models: &Value) -> Vec<Event> {
        self.answered = None;
        let payer = self.payer();
        let mut events = Vec::new();
        for (model, usage) in models.as_object().into_iter().flatten() {
            let count = |name: &str| usage[name].as_u64().unwrap_or(0);
            let now = Tokens {
                input: count("inputTokens"),
                cached: count("cacheReadInputTokens"),
                cache_write: count("cacheCreationInputTokens"),
                output: count("outputTokens"),
            };
            // Its own estimate, which knows the size and kind of each request.
            let dollars = usage["costUSD"].as_f64().filter(|cost| *cost >= 0.0);
            let cost = (dollars.unwrap_or_default() * 1e9).round() as u64;
            let before = self.counted.insert(model.clone(), (now, cost));
            let (old, old_cost) = before.unwrap_or_default();
            let tokens = now.since(&old).unwrap_or(now);
            if tokens == Tokens::default() {
                continue;
            }
            // A cloud sends a bill of its own.
            let provider = usage["provider"].as_str().unwrap_or("firstParty");
            let paid = payer.filter(|_| provider == "firstParty");
            let known = dollars.is_some() && usage["costBasis"] != "unknown";
            events.push(Event::Used(Used {
                model: model.clone(),
                tokens,
                paid,
                cost: (matches!(paid, Some(Paid::Key | Paid::Credits)) && known)
                    .then(|| cost.saturating_sub(old_cost)),
                total: None,
            }));
        }
        events
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[tokio::test]
    async fn only_what_a_key_paid_has_a_cost() {
        async fn used(source: &str, gateway: bool, more: Value) -> (Option<Paid>, Option<u64>) {
            let mut counter = Counter {
                gateway,
                ..Counter::default()
            };
            let init = json!({ "type": "system", "subtype": "init", "apiKeySource": source });
            counter.see_who_pays(&init).await;
            let mut found = Vec::new();
            for cost in [0.25, 0.75] {
                let output = (cost * 100.0) as u64;
                let mut usage = json!({ "outputTokens": output, "costUSD": cost });
                for (name, value) in more.as_object().unwrap() {
                    usage[name] = value.clone();
                }
                let result = json!({ "type": "result", "modelUsage": { "m": usage } });
                counter.see_who_pays(&result).await;
                found = counter.count(&result["modelUsage"]);
            }
            match &found[0] {
                Event::Used(used) => (used.paid, used.cost),
                _ => panic!("{found:?}"),
            }
        }
        let key = "ANTHROPIC_API_KEY";
        let cost = Some(500_000_000);
        assert_eq!(used(key, false, json!({})).await, (Some(Paid::Key), cost));
        let named = json!({ "provider": "firstParty", "costBasis": "list" });
        assert_eq!(used(key, false, named).await, (Some(Paid::Key), cost));
        let unknown = json!({ "costBasis": "unknown" });
        assert_eq!(used(key, false, unknown).await, (Some(Paid::Key), None));
        let cloud = json!({ "provider": "bedrock" });
        assert_eq!(used(key, false, cloud).await, (None, None));
        assert_eq!(used(key, true, json!({})).await, (None, None));
        // Nobody can be asked here, and what is not known is not free.
        assert_eq!(used("none", false, json!({})).await, (None, None));
        assert_eq!(used("something new", false, json!({})).await, (None, None));
    }

    /// With a subscription, unless the message says something else.
    async fn hear(counter: &mut Counter, message: Value) {
        if message["subtype"] == "init" {
            counter.paid = Some(Paid::Plan);
        } else {
            counter.see_who_pays(&message).await;
        }
    }

    fn paid(events: &[Event]) -> Vec<Option<Paid>> {
        let of = |event: &Event| match event {
            Event::Used(used) => used.paid,
            _ => panic!("{event:?}"),
        };
        events.iter().map(of).collect()
    }

    #[tokio::test]
    async fn beyond_the_subscription_credits_pay() {
        let mut counter = Counter {
            payer: Payer::new(Some(false)),
            ..Counter::default()
        };
        let limits = |beyond: bool| json!({ "type": "rate_limit_event", "rate_limit_info": { "status": "allowed", "isUsingOverage": beyond } });
        hear(&mut counter, json!({ "subtype": "init" })).await;
        let used = |output: u64| json!({ "m": { "outputTokens": output, "costUSD": 0.1 } });
        assert_eq!(paid(&counter.count(&used(1))), [Some(Paid::Plan)]);
        // It began and ended within one turn.
        hear(&mut counter, limits(true)).await;
        hear(&mut counter, limits(false)).await;
        assert_eq!(paid(&counter.count(&used(2))), [None]);
        assert_eq!(paid(&counter.count(&used(3))), [Some(Paid::Plan)]);
        // It goes on, although nobody says it again.
        hear(&mut counter, limits(true)).await;
        assert_eq!(paid(&counter.count(&used(4))), [None]);
        let after = counter.count(&json!({ "m": { "outputTokens": 5, "costUSD": 0.35 } }));
        assert_eq!(paid(&after), [Some(Paid::Credits)]);
        let Event::Used(used) = &after[0] else {
            panic!("{after:?}");
        };
        assert_eq!(used.cost, Some(250_000_000));
    }

    #[tokio::test]
    async fn a_turn_that_breaks_off_was_not_free() {
        let mut counter = Counter::default();
        let says = |model: &str| json!({ "type": "assistant", "message": { "model": model } });
        counter.paid = Some(Paid::Key);
        assert_eq!(counter.give_up().await, None);
        // Claude Code reports its own errors like this.
        hear(&mut counter, says("<synthetic>")).await;
        assert_eq!(counter.give_up().await, None);
        hear(&mut counter, says("claude-test")).await;
        let Some(Event::Used(used)) = counter.give_up().await else {
            panic!("nothing");
        };
        assert_eq!((used.model.as_str(), used.cost), ("claude-test", None));
        assert_eq!(
            (used.paid, used.tokens),
            (Some(Paid::Key), Tokens::default())
        );
        // Once is enough, and a turn with its numbers needs none.
        assert_eq!(counter.give_up().await, None);
        hear(&mut counter, says("claude-test")).await;
        counter.count(&json!({ "claude-test": { "outputTokens": 1 } }));
        assert_eq!(counter.give_up().await, None);
    }
}
