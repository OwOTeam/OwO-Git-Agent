//! Whether a command went on in the background. Codex has no word for it in its
//! records, but their times say so: the agent got its answer, had the word
//! again, and the command still ran.

use std::collections::HashSet;

use owo_git_domain::time::seconds;

/// Codex waits up to 0.2 seconds for the last output before it writes down that
/// a command has ended. The agent can have its answer by then.
const LATE: i64 = 1000;

/// Milliseconds since 1970 of a time in a record.
pub fn millis(at: &str) -> Option<i64> {
    let whole = seconds(at)? * 1000;
    let (_, rest) = at.split_once('.').unwrap_or_default();
    let digits = rest.chars().take_while(char::is_ascii_digit);
    let part = digits.chain("000".chars()).take(3).collect::<String>();
    Some(whole + part.parse::<i64>().ok()?)
}

/// When the agent had the word again after it had called something.
#[derive(Default, Clone)]
pub struct Word {
    /// Calls that have no answer yet.
    open: HashSet<String>,
    /// When the first of them came.
    since: String,
    /// In order.
    back: Vec<i64>,
}

impl Word {
    pub fn called(&mut self, id: &str, at: &str) {
        if self.open.is_empty() {
            at.clone_into(&mut self.since);
        }
        self.open.insert(id.to_owned());
    }

    /// It goes on once it has every answer.
    pub fn answered(&mut self, id: &str, at: &str) {
        if self.open.remove(id) && self.open.is_empty() {
            self.back.extend(millis(at));
        }
    }

    /// The turn is over, with answers or without.
    pub fn rest(&mut self, at: &str) {
        if !self.open.is_empty() {
            self.open.clear();
            self.back.extend(millis(at));
        }
    }

    /// When it called the last things.
    pub fn since(&self) -> &str {
        &self.since
    }

    /// Whether the agent had the word again while this ran.
    pub fn was_back(&self, from: i64, to: i64) -> bool {
        let first = self.back.partition_point(|back| *back <= from);
        self.back.get(first).is_some_and(|back| back + LATE < to)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_command_is_in_the_background_once_the_agent_has_the_word_again() {
        let at = |second: i64, part: i64| format!("2026-12-27T10:00:{second:02}.{part:03}Z");
        let time = |second, part| millis(&at(second, part)).unwrap();
        assert_eq!(time(1, 250) - time(0, 0), 1250);
        assert_eq!(millis("2026-12-27T10:00:01Z"), Some(time(1, 0)));
        assert_eq!(millis("2026-12-27T10:00:01.5Z"), Some(time(1, 500)));
        assert_eq!(millis("1"), None);

        let mut word = Word::default();
        word.called("a", &at(1, 0));
        word.called("b", &at(1, 100));
        word.answered("a", &at(5, 0));
        // It still waits for the other one.
        assert!(!word.was_back(time(1, 0), time(9, 0)));
        word.answered("b", &at(10, 0));
        word.answered("b", &at(11, 0));
        assert_eq!(word.since(), at(1, 0));
        let ran = |from, to| word.was_back(from, to);
        assert!(ran(time(1, 0), time(30, 0)));
        // The end is only written down a little later.
        assert!(!ran(time(1, 0), time(10, 200)));
        assert!(!ran(time(12, 0), time(30, 0)));
        // A turn that was stopped has no answer.
        word.called("c", &at(40, 0));
        word.rest(&at(45, 0));
        word.rest(&at(46, 0));
        assert!(word.was_back(time(40, 0), time(50, 0)));
        assert!(!word.was_back(time(45, 500), time(50, 0)));
    }
}
