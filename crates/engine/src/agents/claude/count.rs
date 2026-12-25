//! What Claude Code used, and who pays for it.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::time::Duration;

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
    /// Claude Code adds up over the whole process: tokens, and what they cost.
    counted: BTreeMap<String, (Tokens, u64)>,
}

impl Counter {
    pub fn new(program: PathBuf, folder: PathBuf, gateway: bool) -> Self {
        Counter {
            program,
            folder,
            gateway,
            ..Counter::default()
        }
    }

    /// The first message says where the key comes from. Without one, somebody
    /// is signed in, and it has to be known by the time the numbers come.
    pub async fn see_who_pays(&mut self, message: &Value) {
        if message["type"] == "result"
            && let Some(login) = self.login.take()
        {
            let answer = tokio::time::timeout(LOGIN_TIMEOUT, login).await;
            self.paid = answer.ok().and_then(|paid| paid.ok()).flatten();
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

    pub fn count(&mut self, models: &Value) -> Vec<Event> {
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
            let paid = self.paid.filter(|_| provider == "firstParty");
            let known = dollars.is_some() && usage["costBasis"] != "unknown";
            events.push(Event::Used(Used {
                model: model.clone(),
                tokens,
                paid,
                cost: (paid == Some(Paid::Key) && known).then(|| cost.saturating_sub(old_cost)),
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
}
