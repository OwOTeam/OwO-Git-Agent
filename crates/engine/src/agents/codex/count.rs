//! What Codex used.

use std::collections::HashMap;

use owo_git_domain::usage::Tokens;
use serde_json::Value;

use super::super::Event;
use super::limits::tokens;

#[derive(Default)]
pub struct Counter {
    thread: String,
    model: String,
    /// What each conversation has used in total. Helpers have their own.
    counted: HashMap<String, Tokens>,
}

impl Counter {
    /// `counted` is what was already written down of this conversation.
    pub fn new(thread: &str, model: &str, counted: Option<Tokens>) -> Self {
        let counted = counted.map(|tokens| (thread.to_owned(), tokens));
        Counter {
            thread: thread.to_owned(),
            model: model.to_owned(),
            counted: counted.into_iter().collect(),
        }
    }

    /// The same report comes again whenever the limits change, also before the
    /// first request of a turn. So the difference of the total counts.
    pub fn count(&mut self, params: &Value) -> Option<Event> {
        let usage = &params["tokenUsage"];
        let thread = params["threadId"].as_str().unwrap_or(&self.thread);
        let own = thread == self.thread;
        let last = tokens(&usage["last"]);
        let total = usage["total"].is_object().then(|| tokens(&usage["total"]));
        let before = total.and_then(|total| self.counted.insert(thread.to_owned(), total));
        let more = total.zip(before).and_then(|(now, old)| now.since(&old));
        let tokens = more.unwrap_or(last);
        (tokens != Tokens::default()).then(|| Event::Used {
            model: self.model.clone(),
            tokens,
            total: total.filter(|_| own),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn used(counter: &mut Counter, thread: &str, total: u64, last: u64) -> Option<(u64, bool)> {
        let params = json!({ "threadId": thread, "turnId": "t", "tokenUsage": {
            "total": { "inputTokens": total, "outputTokens": 0 },
            "last": { "inputTokens": last, "outputTokens": 0 },
        } });
        match counter.count(&params)? {
            Event::Used { tokens, total, .. } => Some((tokens.input, total.is_some())),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn counts_a_report_that_comes_twice_only_once() {
        let mut new = Counter::new("a", "m", None);
        assert_eq!(used(&mut new, "a", 100, 100), Some((100, true)));
        assert_eq!(used(&mut new, "a", 100, 100), None);
        assert_eq!(used(&mut new, "a", 130, 30), Some((30, true)));
        // One got lost.
        assert_eq!(used(&mut new, "a", 180, 20), Some((50, true)));
        // A helper counts for itself, and does not change the total to keep.
        assert_eq!(used(&mut new, "b", 7, 7), Some((7, false)));
        assert_eq!(used(&mut new, "a", 190, 10), Some((10, true)));
    }

    #[test]
    fn goes_on_where_the_last_turn_ended() {
        let counted = Tokens {
            input: 100,
            ..Tokens::default()
        };
        let mut later = Counter::new("a", "m", Some(counted));
        // The old report comes again as soon as the new turn hears of a limit.
        assert_eq!(used(&mut later, "a", 100, 40), None);
        assert_eq!(used(&mut later, "a", 125, 25), Some((25, true)));
        // The conversation began anew.
        assert_eq!(used(&mut later, "a", 9, 9), Some((9, true)));
    }
}
