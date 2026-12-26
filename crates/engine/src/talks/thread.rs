//! What two ways through the records of Codex have to agree on: what an answer
//! used, and whether the list has a price for it. One adds up all conversations
//! (`used.rs`), the other tells what was done in one (`log/codex.rs`).

use owo_git_domain::work::spent::Spent;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// A conversation as far as its lines were read. A part of it is kept on the
/// disk by `used.rs`, so the names stay as they are.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Thread {
    /// Empty until a line names it.
    pub talk: String,
    /// The one whose beginning it repeats, or itself.
    pub source: String,
    /// An answer was given, so that beginning is over.
    is_under_way: bool,
    /// Somebody has chosen the usual speed, which is the one with a price.
    is_usual: bool,
}

impl Thread {
    /// A copy begins with a line of its own, and then repeats what it was
    /// copied from, with the first line of that. So the last of them names the
    /// conversation in which the repeated answers were given. Returns whether
    /// this is its own.
    pub fn begins(&mut self, meta: &Value) -> bool {
        let text = |value: &Value| value.as_str().map(str::to_owned);
        let Some(id) = text(&meta["id"]) else {
            return false;
        };
        if !self.is_under_way {
            let copied = text(&meta["forked_from_id"]);
            self.source = copied.unwrap_or_else(|| id.clone());
        }
        let is_own = self.talk.is_empty();
        if is_own {
            self.talk = id;
        }
        is_own
    }

    /// The only line that names the speed, and it is only written when somebody
    /// changes a setting (`thread_settings.rs` of Codex, 2026-12-26). Without a
    /// name, the model can have another speed of its own.
    pub fn settles(&mut self, payload: &Value) {
        let whose = payload["thread_id"].as_str().unwrap_or(&self.source);
        if whose == self.talk {
            let speed = &payload["thread_settings"]["service_tier"];
            self.is_usual = speed.as_str() == Some("default");
        }
    }

    /// What an answer used, by `last_token_usage`.
    pub fn answers(&mut self, last: &Value) -> Spent {
        let count = |name: &str| last[name].as_u64().unwrap_or(0);
        // The input includes what came from the cache and what was written to it.
        let cached = count("cached_input_tokens");
        let written = count("cache_write_input_tokens");
        let spent = Spent {
            input: count("input_tokens").saturating_sub(cached + written),
            cache_read: cached,
            cache_short: written,
            output: count("output_tokens"),
            unpriced: !self.is_usual,
            ..Spent::default()
        };
        self.is_under_way |= !spent.is_nothing();
        spent
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn counts_what_was_written_to_the_cache_apart() {
        let last = json!({ "input_tokens": 100, "cached_input_tokens": 60,
            "cache_write_input_tokens": 10, "output_tokens": 5 });
        let expected = Spent {
            input: 30,
            cache_read: 60,
            cache_short: 10,
            output: 5,
            unpriced: true,
            ..Spent::default()
        };
        assert_eq!(Thread::default().answers(&last), expected);
    }

    #[test]
    fn only_a_conversation_itself_says_how_fast_it_goes() {
        let settled = |whose: &str, speed: Option<&str>| json!({ "thread_id": whose, "thread_settings": { "service_tier": speed } });
        let last = json!({ "output_tokens": 5 });
        let mut thread = Thread::default();
        assert!(thread.begins(&json!({ "id": "b", "forked_from_id": "a" })));
        // What follows was said in the other one.
        assert!(!thread.begins(&json!({ "id": "a" })));
        assert_eq!((&*thread.talk, &*thread.source), ("b", "a"));
        thread.settles(&settled("a", Some("default")));
        assert!(thread.answers(&last).unpriced);
        for (speed, unpriced) in [
            (Some("default"), false),
            (Some("priority"), true),
            (Some("default"), false),
            (None, true),
        ] {
            thread.settles(&settled("b", speed));
            assert_eq!(thread.answers(&last).unpriced, unpriced, "{speed:?}");
        }
    }
}
