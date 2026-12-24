//! What models cost, as their providers publish it.
//!
//! Prices are whole billionths of a dollar for one token, so that adding
//! thousands of tiny amounts loses nothing. $2 for a million tokens are 2000.

use serde::{Deserialize, Serialize};

use crate::usage::Tokens;

/// Day on which the prices below were compared with the pages of the providers.
pub const PRICES_CHECKED: &str = "2026-12-24";

const HOUR: i64 = 3600;
const DAY: i64 = 24 * HOUR;

/// Billionths of a dollar for one token.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Price {
    pub input: u64,
    pub cached: u64,
    pub cache_write: u64,
    pub output: u64,
}

impl Price {
    pub const FREE: Price = Price {
        input: 0,
        cached: 0,
        cache_write: 0,
        output: 0,
    };

    pub fn cost(&self, tokens: &Tokens) -> u64 {
        self.input * tokens.input
            + self.cached * tokens.cached
            + self.cache_write * tokens.cache_write
            + self.output * tokens.output
    }

    /// Input and output by these factors, divided by the last one.
    fn times(self, input: u64, output: u64, by: u64) -> Price {
        Price {
            input: self.input * input / by,
            cached: self.cached * input / by,
            cache_write: self.cache_write * input / by,
            output: self.output * output / by,
        }
    }
}

/// Writing to the cache costs a quarter more than reading input.
const fn cached(input: u64, cached: u64, output: u64) -> Price {
    Price {
        input,
        cached,
        cache_write: input + input / 4,
        output,
    }
}

/// Writing to the cache costs nothing extra.
const fn plain(input: u64, cached: u64, output: u64) -> Price {
    Price {
        input,
        cached,
        cache_write: input,
        output,
    }
}

// https://platform.claude.com/docs/en/about-claude/pricing
const ANTHROPIC: &[(&str, Price)] = &[
    ("claude-fable-5-2", cached(8000, 200, 40_000)),
    ("claude-fable-5-1", cached(10_000, 250, 50_000)),
    ("claude-fable-5", cached(10_000, 1000, 50_000)),
    ("claude-opus-5-6", cached(4000, 200, 20_000)),
    ("claude-opus-5-5", cached(4000, 200, 20_000)),
    ("claude-opus-5", cached(5000, 500, 25_000)),
    ("claude-opus-4-8", cached(5000, 500, 25_000)),
    ("claude-opus-4-7", cached(5000, 500, 25_000)),
    ("claude-opus-4-6", cached(5000, 500, 25_000)),
    ("claude-opus-4-5", cached(5000, 500, 25_000)),
    ("claude-sonnet-5-6", cached(2000, 100, 10_000)),
    ("claude-sonnet-5-5", cached(2000, 100, 10_000)),
    ("claude-sonnet-5", cached(2000, 200, 10_000)),
    ("claude-sonnet-4-6", cached(3000, 300, 15_000)),
    ("claude-haiku-5-5", cached(100, 10, 500)),
    ("claude-haiku-4-5", cached(1000, 100, 5000)),
];

// https://developers.openai.com/api/docs/pricing
const OPENAI: &[(&str, Price)] = &[
    ("gpt-6.3-astra", cached(8000, 400, 40_000)),
    ("gpt-6.2-astra", cached(8000, 400, 40_000)),
    ("gpt-6.2-sol", cached(2000, 100, 10_000)),
    ("gpt-6.1-sol", cached(2000, 100, 10_000)),
    ("gpt-6.1-terra", cached(1000, 50, 5000)),
    ("gpt-6-astra", cached(10_000, 1000, 50_000)),
    ("gpt-6-sol", cached(2000, 200, 10_000)),
    ("gpt-6-luna", cached(100, 10, 500)),
    ("gpt-5.6-sol", cached(5000, 500, 30_000)),
    ("gpt-5.6-terra", cached(2000, 200, 12_000)),
    ("gpt-5.6-luna", cached(200, 20, 1200)),
    ("gpt-5.5", plain(5000, 500, 30_000)),
    ("gpt-5.4", plain(2500, 250, 15_000)),
    ("gpt-5.4-mini", plain(750, 75, 4500)),
    ("gpt-5.4-nano", plain(200, 20, 1250)),
    ("gpt-5.2", plain(1750, 175, 14_000)),
    ("gpt-5.1", plain(1250, 125, 10_000)),
    ("gpt-4.1", plain(2000, 500, 8000)),
    ("gpt-4.1-mini", plain(400, 100, 1600)),
    ("gpt-4o", plain(2500, 1250, 10_000)),
    ("gpt-4o-mini", plain(150, 75, 600)),
];

// https://api-docs.deepseek.com/quick_start/pricing, at the busy hours. The
// other hours cost half.
const DEEPSEEK: &[(&str, Price)] = &[
    ("deepseek-flash", plain(300, 6, 1200)),
    ("deepseek-v4-flash", plain(300, 6, 1200)),
    ("deepseek-v4-pro", plain(1320, 44, 3960)),
];

/// The published price for a request of this size at that moment. `None` for
/// models that are not listed: a wrong number would be worse than none.
pub fn official_price(provider: &str, model: &str, tokens: &Tokens, at: i64) -> Option<Price> {
    let table = match provider {
        "anthropic" => ANTHROPIC,
        "openai" => OPENAI,
        "deepseek" => DEEPSEEK,
        _ => return None,
    };
    let (name, price) = table.iter().find(|(name, _)| is_model(model, name))?;
    let large = |limit| tokens.prompt() > limit;
    Some(match provider {
        "deepseek" if !deepseek_is_busy(at) => price.times(1, 1, 2),
        "anthropic" if *name == "claude-haiku-5-5" && large(100_000) => price.times(5, 5, 1),
        "openai" if has_long_price(name) && large(272_000) => price.times(4, 3, 2),
        _ => *price,
    })
}

/// Newer models of OpenAI cost more once a request is very long.
fn has_long_price(model: &str) -> bool {
    let newer = ["gpt-6", "gpt-5.6", "gpt-5.5"];
    newer.iter().any(|name| model.starts_with(name)) || model == "gpt-5.4"
}

/// Names can end in the date of the version: `claude-haiku-4-5-20251001`.
pub fn is_model(model: &str, name: &str) -> bool {
    match model.strip_prefix(name) {
        Some("") => true,
        // A shorter number is another model: `claude-opus-5-6`.
        Some(rest) => {
            let digits = rest.chars().filter(char::is_ascii_digit).count();
            rest.starts_with('-')
                && digits == 8
                && rest.chars().all(|c| c == '-' || c.is_ascii_digit())
        }
        None => false,
    }
}

/// Monday to Friday, 1 to 4 and 6 to 10 o'clock UTC. Chinese holidays are cheaper
/// as well, but there is no calendar for them here.
fn deepseek_is_busy(at: i64) -> bool {
    // 1970 began on a Thursday.
    let weekday = (at.div_euclid(DAY) + 3).rem_euclid(7);
    let hour = at.rem_euclid(DAY) / HOUR;
    weekday < 5 && ((1..4).contains(&hour) || (6..10).contains(&hour))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2026-12-24, a Thursday, at midnight UTC.
    const THURSDAY: i64 = 1_798_070_400;

    #[test]
    fn a_million_tokens_cost_what_the_page_says() {
        let million = |input, output| Tokens {
            input,
            output,
            ..Tokens::default()
        };
        let dollars = |provider, model, tokens| {
            let price = official_price(provider, model, &Tokens::default(), THURSDAY).unwrap();
            price.cost(&tokens) as f64 / 1e9
        };
        let one = 1_000_000;
        assert_eq!(
            dollars("anthropic", "claude-opus-5-6", million(one, 0)),
            4.0
        );
        assert_eq!(
            dollars("anthropic", "claude-sonnet-5-6", million(0, one)),
            10.0
        );
        assert_eq!(dollars("openai", "gpt-6-luna", million(one, one)), 0.6);
        let cache = Tokens {
            cached: one,
            cache_write: one,
            ..Tokens::default()
        };
        assert_eq!(dollars("anthropic", "claude-opus-5-6", cache), 0.2 + 5.0);
        // Older models of OpenAI do not charge for writing.
        assert_eq!(dollars("openai", "gpt-5.4", cache), 0.25 + 2.5);
    }

    #[test]
    fn similar_names_are_other_models() {
        let price = |model| official_price("anthropic", model, &Tokens::default(), 0);
        assert_eq!(
            price("claude-haiku-4-5-20251001"),
            price("claude-haiku-4-5")
        );
        assert_ne!(price("claude-opus-5-6"), price("claude-opus-5"));
        assert_eq!(price("claude-opus-5-9"), None);
        assert_eq!(
            official_price("openai", "gpt-5.4-mini-2026-03-05", &Tokens::default(), 0)
                .unwrap()
                .input,
            750
        );
        assert_eq!(
            official_price("openai", "gpt-5.4-pro", &Tokens::default(), 0),
            None
        );
        assert_eq!(
            official_price("custom", "claude-opus-5-6", &Tokens::default(), 0),
            None
        );
    }

    #[test]
    fn deepseek_is_cheaper_outside_of_busy_hours() {
        let input = |at| {
            official_price("deepseek", "deepseek-flash", &Tokens::default(), at)
                .unwrap()
                .input
        };
        assert_eq!(input(THURSDAY), 150);
        assert_eq!(input(THURSDAY + HOUR), 300);
        assert_eq!(input(THURSDAY + 4 * HOUR), 150);
        assert_eq!(input(THURSDAY + 9 * HOUR), 300);
        // Saturday
        assert_eq!(input(THURSDAY + 2 * DAY + 9 * HOUR), 150);
        // Monday
        assert_eq!(input(THURSDAY + 4 * DAY + 9 * HOUR), 300);
    }

    #[test]
    fn very_long_requests_cost_more() {
        let price = |provider, model, prompt| {
            let tokens = Tokens {
                cached: prompt,
                ..Tokens::default()
            };
            let price = official_price(provider, model, &tokens, THURSDAY).unwrap();
            (price.input, price.cached, price.output)
        };
        let haiku = "claude-haiku-4-5";
        assert_eq!(price("anthropic", haiku, 150_000), (1000, 100, 5000));
        let haiku = "claude-haiku-5-5";
        assert_eq!(price("anthropic", haiku, 100_000), (100, 10, 500));
        assert_eq!(price("anthropic", haiku, 100_001), (500, 50, 2500));
        assert_eq!(price("openai", "gpt-6.1-terra", 272_001), (2000, 100, 7500));
        assert_eq!(price("openai", "gpt-5.4", 272_001), (5000, 500, 22_500));
        assert_eq!(price("openai", "gpt-5.4-mini", 272_001), (750, 75, 4500));
    }
}
