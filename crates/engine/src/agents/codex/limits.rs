//! Reads values: what a request used, and what is left of the subscription.

use owo_git_domain::plan::{Credits, Window};
use owo_git_domain::usage::Tokens;
use serde_json::Value;

/// `inputTokens` includes what came from the cache.
pub fn tokens(usage: &Value) -> Tokens {
    let count = |name: &str| usage[name].as_u64().unwrap_or(0);
    let (cached, cache_write) = (count("cachedInputTokens"), count("cacheWriteInputTokens"));
    Tokens {
        input: count("inputTokens").saturating_sub(cached + cache_write),
        cached,
        cache_write,
        output: count("outputTokens"),
    }
}

pub fn windows(limits: &Value) -> Vec<Window> {
    let scope = limits["limitName"].as_str().map(str::to_owned);
    let used = used(limits);
    [&limits["primary"], &limits["secondary"]]
        .into_iter()
        .zip(used)
        .filter(|(window, _)| window.is_object())
        .map(|(window, used)| Window {
            minutes: window["windowDurationMins"].as_i64(),
            scope: scope.clone(),
            used: used.unwrap_or(0).min(100) as u8,
            resets_at: window["resetsAt"].as_i64(),
        })
        .collect()
}

/// Percent of both windows. A limit can be reached at 99 already: Codex refuses
/// to go on and says so in another field, but not which of the two it is. It is
/// the fuller one.
fn used(limits: &Value) -> [Option<u64>; 2] {
    let mut used = ["primary", "secondary"].map(|name| limits[name]["usedPercent"].as_u64());
    if limits["rateLimitReachedType"] == "rate_limit_reached" {
        let most = used.iter().flatten().max().copied();
        for one in used.iter_mut().filter(|one| one.is_some() && **one == most) {
            *one = Some(100);
        }
    }
    used
}

/// Only if there are some. A number of them, not an amount of money.
pub fn credits(limits: &Value) -> Option<Credits> {
    let credits = &limits["credits"];
    let unlimited = credits["unlimited"] == true;
    (unlimited || credits["hasCredits"] == true).then(|| Credits {
        unlimited,
        left: credits["balance"].as_str().map(str::to_owned),
        ..Credits::default()
    })
}

/// The newest numbers. Codex sends only parts of them while it works, and says
/// that what is missing did not change ("sparse" in the contract of
/// `account/rateLimits/updated`). So missing credits are not "none".
#[derive(Debug, Default)]
pub struct Known {
    /// Percent of both windows.
    used: [Option<u64>; 2],
    credits: Option<bool>,
}

impl Known {
    /// `credits`: there were some when somebody last looked. Otherwise nobody
    /// knows whether there are.
    pub fn new(credits: bool) -> Self {
        Known {
            credits: credits.then_some(true),
            ..Known::default()
        }
    }

    pub fn see(&mut self, limits: &Value) {
        for (new, known) in used(limits).into_iter().zip(&mut self.used) {
            *known = new.or(*known);
        }
        if limits["credits"].is_object() {
            self.credits = Some(credits(limits).is_some());
        }
    }

    /// Whether credits pay from now on. Once they did, a lower percentage alone
    /// does not say that the subscription pays again.
    pub fn is_beyond(&self, before: bool) -> Option<bool> {
        let used_up = self.used.iter().flatten().any(|used| *used >= 100);
        match self.credits {
            Some(true) if used_up => Some(true),
            None if used_up => None,
            _ => (!before).then_some(false),
        }
    }
}

pub fn all_windows(answer: &Value) -> Vec<Window> {
    match answer["rateLimitsByLimitId"].as_object() {
        Some(limits) if !limits.is_empty() => limits.values().flat_map(windows).collect(),
        _ => windows(&answer["rateLimits"]),
    }
}

pub fn text(value: &Value) -> String {
    value.as_str().unwrap_or_default().to_owned()
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn a_reached_limit_has_nothing_left_whatever_the_percentage_says() {
        let limits = |first: u64, second: u64, reached: Value| {
            json!({ "primary": { "usedPercent": first, "windowDurationMins": 300 },
                "secondary": { "usedPercent": second, "windowDurationMins": 10080 },
                "rateLimitReachedType": reached })
        };
        let used = |limits: Value| -> Vec<u8> { windows(&limits).iter().map(|w| w.used).collect() };
        assert_eq!(used(limits(99, 40, json!("rate_limit_reached"))), [100, 40]);
        assert_eq!(used(limits(12, 99, json!("rate_limit_reached"))), [12, 100]);
        // Nearly, but not yet. And a workspace without credits says nothing about the limits.
        assert_eq!(used(limits(99, 40, Value::Null)), [99, 40]);
        let other = json!("workspace_member_credits_depleted");
        assert_eq!(used(limits(99, 40, other)), [99, 40]);
        let mut known = Known::new(true);
        known.see(&limits(99, 40, json!("rate_limit_reached")));
        assert_eq!(known.is_beyond(false), Some(true));
    }

    #[test]
    fn credits_pay_when_a_limit_is_reached() {
        let limits = |used: u64, has: bool| {
            json!({ "primary": { "usedPercent": used }, "secondary": null,
                "credits": { "hasCredits": has, "unlimited": false, "balance": "12.5" } })
        };
        let found = credits(&limits(0, true)).unwrap();
        assert_eq!(
            (found.left.as_deref(), found.unlimited),
            (Some("12.5"), false)
        );
        assert_eq!(credits(&limits(100, false)), None);
        assert_eq!(credits(&Value::Null), None);
        let beyond = |used: u64, has: bool, before: bool| {
            let mut known = Known::new(false);
            known.see(&limits(used, has));
            known.is_beyond(before)
        };
        assert_eq!(beyond(100, true, false), Some(true));
        assert_eq!(beyond(100, false, false), Some(false));
        assert_eq!(beyond(40, true, false), Some(false));
        assert_eq!(beyond(40, true, true), None);
    }

    #[test]
    fn what_an_update_leaves_out_is_as_before() {
        let used = |used: u64| json!({ "primary": { "usedPercent": used } });
        // Nobody has ever said whether there are credits.
        let mut known = Known::new(false);
        known.see(&used(100));
        assert_eq!(known.is_beyond(false), None);
        // The last look knew it.
        let mut known = Known::new(true);
        known.see(&json!({ "primary": { "usedPercent": 100 }, "credits": null }));
        assert_eq!(known.is_beyond(false), Some(true));
        // The week is used up, and the next update is only about the hours.
        let mut known = Known::new(false);
        known.see(
            &json!({ "primary": { "usedPercent": 1 }, "secondary": { "usedPercent": 100 },
            "credits": { "hasCredits": true, "unlimited": false, "balance": "1" } }),
        );
        known.see(&used(2));
        assert_eq!(known.is_beyond(false), Some(true));
    }

    #[test]
    fn reads_limits_and_tokens() {
        let limits = json!({ "primary": { "usedPercent": 2, "windowDurationMins": 43200, "resetsAt": 1800679836 }, "secondary": null });
        let expected = Window {
            minutes: Some(43_200),
            scope: None,
            used: 2,
            resets_at: Some(1_800_679_836),
        };
        assert_eq!(windows(&limits), std::slice::from_ref(&expected));
        assert_eq!(all_windows(&json!({ "rateLimits": limits })), [expected]);
        let usage = json!({ "inputTokens": 100, "cachedInputTokens": 60, "cacheWriteInputTokens": 10, "outputTokens": 5 });
        assert_eq!(
            tokens(&usage),
            Tokens {
                input: 30,
                cached: 60,
                cache_write: 10,
                output: 5
            }
        );
    }
}
