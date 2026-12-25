//! What Codex used, and what that costs.

use std::collections::HashMap;

use owo_git_domain::prices::official_price;
use owo_git_domain::usage::{Paid, Tokens};
use serde_json::{Value, json};

use super::super::Used;
use super::Server;
use super::limits::tokens;
use crate::ledger::now;

/// How the requests are paid. Codex goes to work even if it does not say so.
pub async fn paid(server: &mut Server) -> Option<Paid> {
    let answer = server.call("account/read", json!({})).await.ok()?;
    let account = &answer["account"];
    let paid = match account["type"].as_str()? {
        "chatgpt" if !costs_by_use(&account["planType"]) => Paid::Plan,
        "apiKey" => Paid::Key,
        // A cloud sends a bill of its own.
        _ => return None,
    };
    // The same key may be for another address than the one of OpenAI.
    let wanted = json!({ "includeLayers": false });
    let settings = server.call("config/read", wanted).await.ok()?;
    let settings = settings["config"].as_object()?;
    let elsewhere = settings
        .get("openai_base_url")
        .is_some_and(Value::is_string);
    (!elsewhere).then_some(paid)
}

/// Companies can have a plan that charges for each use, such as
/// `enterprise_cbp_usage_based`. Codex does not say what that costs.
fn costs_by_use(plan: &Value) -> bool {
    let name = plan.as_str().unwrap_or_default();
    name.contains("usage_based") || name.contains("consumption") || name == "unknown"
}

#[derive(Default)]
pub struct Counter {
    thread: String,
    model: String,
    paid: Option<Paid>,
    /// Other speeds have prices of their own.
    standard: bool,
    /// What each conversation has used in total. Helpers have their own.
    counted: HashMap<String, Tokens>,
}

impl Counter {
    /// `begun` is the answer to `thread/start` or `thread/resume`, `counted`
    /// what was already written down of this conversation.
    pub fn new(thread: &str, begun: &Value, paid: Option<Paid>, counted: Option<Tokens>) -> Self {
        let counted = counted.map(|tokens| (thread.to_owned(), tokens));
        Counter {
            thread: thread.to_owned(),
            model: begun["model"].as_str().unwrap_or_default().to_owned(),
            paid: paid.filter(|_| begun["modelProvider"] == "openai"),
            standard: matches!(begun["serviceTier"].as_str(), None | Some("default")),
            counted: counted.into_iter().collect(),
        }
    }

    /// The same report comes again whenever the limits change, also before the
    /// first request of a turn. So the difference of the total counts.
    pub fn count(&mut self, params: &Value) -> Option<Used> {
        // OpenAI has another model answer.
        if let Some(model) = params["toModel"].as_str() {
            if params["threadId"] == *self.thread {
                self.model = model.to_owned();
            }
            return None;
        }
        let usage = &params["tokenUsage"];
        let thread = params["threadId"].as_str().unwrap_or(&self.thread);
        let own = thread == self.thread;
        let last = tokens(&usage["last"]);
        let total = usage["total"].is_object().then(|| tokens(&usage["total"]));
        let before = total.and_then(|total| self.counted.insert(thread.to_owned(), total));
        let more = total.zip(before).and_then(|(now, old)| now.since(&old));
        let tokens = more.unwrap_or(last);
        // The model of a helper is not known, so neither is its price.
        let priced = self.paid == Some(Paid::Key) && self.standard && own;
        let price = || official_price("openai", &self.model, &tokens, now());
        (tokens != Tokens::default()).then(|| Used {
            model: self.model.clone(),
            tokens,
            paid: self.paid,
            cost: priced
                .then(price)
                .flatten()
                .map(|price| price.cost(&tokens)),
            total: total.filter(|_| own),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(thread: &str, total: u64, last: u64) -> Value {
        json!({ "threadId": thread, "turnId": "t", "tokenUsage": {
            "total": { "inputTokens": total, "outputTokens": 0 },
            "last": { "inputTokens": last, "outputTokens": 0 },
        } })
    }

    fn counter(paid: Option<Paid>, counted: Option<u64>) -> Counter {
        let begun = json!({ "model": "gpt-5.5", "modelProvider": "openai", "serviceTier": null });
        let counted = counted.map(|input| Tokens {
            input,
            ..Tokens::default()
        });
        Counter::new("a", &begun, paid, counted)
    }

    fn input(counter: &mut Counter, params: &Value) -> Option<u64> {
        counter.count(params).map(|used| used.tokens.input)
    }

    #[test]
    fn counts_a_report_that_comes_twice_only_once() {
        let mut new = counter(None, None);
        assert_eq!(input(&mut new, &report("a", 100, 100)), Some(100));
        assert_eq!(input(&mut new, &report("a", 100, 100)), None);
        assert_eq!(input(&mut new, &report("a", 130, 30)), Some(30));
        // One got lost.
        assert_eq!(input(&mut new, &report("a", 180, 20)), Some(50));
        // A helper counts for itself, and does not change the total to keep.
        let helper = new.count(&report("b", 7, 7)).unwrap();
        assert_eq!((helper.tokens.input, helper.total), (7, None));
        assert_eq!(input(&mut new, &report("a", 190, 10)), Some(10));
    }

    #[test]
    fn goes_on_where_the_last_turn_ended() {
        let mut later = counter(None, Some(100));
        // The old report comes again as soon as the new turn hears of a limit.
        assert_eq!(input(&mut later, &report("a", 100, 40)), None);
        assert_eq!(input(&mut later, &report("a", 125, 25)), Some(25));
        // The conversation began anew.
        assert_eq!(input(&mut later, &report("a", 9, 9)), Some(9));
    }

    #[test]
    fn only_a_key_at_the_usual_speed_has_a_price() {
        let cost = |mut counter: Counter| counter.count(&report("a", 1000, 1000)).unwrap().cost;
        assert!(cost(counter(Some(Paid::Key), None)).is_some_and(|cost| cost > 0));
        assert_eq!(cost(counter(Some(Paid::Plan), None)), None);
        assert_eq!(cost(counter(None, None)), None);
        let other = |begun: Value| Counter::new("a", &begun, Some(Paid::Key), None);
        let fast =
            json!({ "model": "gpt-5.5", "modelProvider": "openai", "serviceTier": "priority" });
        assert_eq!(cost(other(fast)), None);
        let mut elsewhere = other(json!({ "model": "gpt-5.5", "modelProvider": "mine" }));
        assert_eq!(elsewhere.count(&report("a", 1, 1)).unwrap().paid, None);
    }

    #[test]
    fn a_plan_can_charge_for_each_use() {
        for plan in [
            "self_serve_business_usage_based",
            "enterprise_cbp_usage_based",
            "hc_consumption",
            "unknown",
        ] {
            assert!(costs_by_use(&json!(plan)), "{plan}");
        }
        for plan in ["free", "plus", "pro", "team", "business", "enterprise"] {
            assert!(!costs_by_use(&json!(plan)), "{plan}");
        }
    }
}
