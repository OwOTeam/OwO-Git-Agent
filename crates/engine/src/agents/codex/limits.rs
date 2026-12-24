//! Reads values: what a request used, and what is left of the subscription.

use owo_git_domain::plan::Window;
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
    [&limits["primary"], &limits["secondary"]]
        .into_iter()
        .filter(|window| window.is_object())
        .map(|window| Window {
            minutes: window["windowDurationMins"].as_i64(),
            scope: scope.clone(),
            used: window["usedPercent"].as_u64().unwrap_or(0).min(100) as u8,
            resets_at: window["resetsAt"].as_i64(),
        })
        .collect()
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
