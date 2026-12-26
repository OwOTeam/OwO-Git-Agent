//! What answers used. Writing to the cache for an hour costs more than writing
//! for five minutes, so the two are never added up here.

use serde::Serialize;

use crate::board::Agent;
use crate::prices::official_price;
use crate::usage::Tokens;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Spent {
    /// Without the three below.
    pub input: u64,
    pub output: u64,
    pub cache_read: u64,
    /// Kept for five minutes.
    pub cache_short: u64,
    /// Kept for an hour.
    pub cache_long: u64,
    /// The record does not say how long something is kept. It counts as five
    /// minutes, which is the default.
    pub estimated: bool,
    /// The price in the list does not hold: it was answered faster or cheaper
    /// than usual, or nobody says whether it was.
    #[serde(skip)]
    pub unpriced: bool,
}

impl Spent {
    pub fn add(&mut self, other: &Spent) {
        self.input += other.input;
        self.output += other.output;
        self.cache_read += other.cache_read;
        self.cache_short += other.cache_short;
        self.cache_long += other.cache_long;
        self.estimated |= other.estimated;
        self.unpriced |= other.unpriced;
    }

    /// Not a single token.
    pub fn is_nothing(&self) -> bool {
        let read = self.input + self.cache_read;
        read + self.output + self.cache_short + self.cache_long == 0
    }

    /// The numbers of one answer grow while it is written, and every record
    /// repeats them.
    pub(super) fn max(&self, other: &Spent) -> Spent {
        Spent {
            input: self.input.max(other.input),
            output: self.output.max(other.output),
            cache_read: self.cache_read.max(other.cache_read),
            cache_short: self.cache_short.max(other.cache_short),
            cache_long: self.cache_long.max(other.cache_long),
            estimated: self.estimated || other.estimated,
            unpriced: self.unpriced || other.unpriced,
        }
    }

    /// At the published price of one answer, in billionths of a dollar. `None`
    /// for a model or a speed without one: it is unknown and not free. Whoever
    /// shows what an answer costs asks here, so that all of them say the same.
    pub fn cost(&self, agent: Agent, model: &str, at: i64) -> Option<u64> {
        if self.unpriced {
            return None;
        }
        let provider = match agent {
            Agent::Claude => "anthropic",
            Agent::Codex => "openai",
        };
        let tokens = Tokens {
            input: self.input,
            cached: self.cache_read,
            cache_write: self.cache_short + self.cache_long,
            output: self.output,
        };
        let price = official_price(provider, model, &tokens, at)?;
        // https://platform.claude.com/docs/en/build-with-claude/prompt-caching:
        // an hour costs twice the input, five minutes are in the price.
        let short = Tokens {
            cache_write: self.cache_short,
            ..tokens
        };
        Some(price.cost(&short) + 2 * price.input * self.cache_long)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_hour_in_the_cache_costs_more_than_five_minutes() {
        let cost = |spent: Spent| spent.cost(Agent::Claude, "claude-opus-5-6", 0);
        let million = 1_000_000;
        let short = Spent {
            cache_short: million,
            ..Spent::default()
        };
        let long = Spent {
            cache_long: million,
            ..Spent::default()
        };
        let dollar = 1_000_000_000;
        assert_eq!(cost(short), Some(5 * dollar));
        assert_eq!(cost(long), Some(8 * dollar));
        let mut both = short;
        both.add(&long);
        assert_eq!(cost(both), Some(13 * dollar));
    }

    #[test]
    fn a_model_without_a_price_is_unknown() {
        let spent = Spent {
            input: 1,
            ..Spent::default()
        };
        assert_eq!(spent.cost(Agent::Claude, "claude-new", 0), None);
        assert_eq!(spent.cost(Agent::Codex, "claude-opus-5-6", 0), None);
        let known = |spent: Spent| spent.cost(Agent::Claude, "claude-opus-5-6", 0).is_some();
        let fast = Spent {
            unpriced: true,
            ..spent
        };
        assert_eq!((known(spent), known(fast)), (true, false));
    }
}
