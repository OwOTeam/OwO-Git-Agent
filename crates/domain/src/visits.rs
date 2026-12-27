//! What agents outside of this program used of it, such as Claude Code in a
//! terminal. Only what they did, and where, never what they asked for or got.

use std::collections::VecDeque;

use crate::git_command::Operation;
use crate::hidden::is_hidden;
use crate::requests::Ending;

/// More lines would only make the list longer, not clearer.
const MOST_LINES: usize = 200;
/// Longer names are nothing but noise, or meant to push something aside.
const MOST_LETTERS: usize = 40;
/// Seconds after the last use in which an agent still counts as being here.
const AROUND: i64 = 60;

/// Names the agents give themselves, where they are not meant for people.
/// Antigravity's was seen with agy 1.6.4 on 2026-12-27.
const KNOWN: [(&str, &str); 3] = [
    ("claude-code", "Claude Code"),
    ("codex-mcp-client", "Codex"),
    ("antigravity-client", "Antigravity"),
];

/// Who uses this program. An agent says so itself, and nobody can check it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Visitor {
    /// One run of `owo-git-agent mcp`, and so one conversation of an agent.
    pub connection: String,
    /// `None` if it did not say.
    pub name: Option<String>,
}

impl Visitor {
    pub fn new(connection: &str, name: &str, title: &str) -> Self {
        let known = KNOWN.iter().find(|(own, _)| *own == name);
        let name = match known {
            Some((_, shown)) => Some((*shown).to_owned()),
            None => tidy(title).or_else(|| tidy(name)),
        };
        Visitor {
            connection: tidy(connection).unwrap_or_default(),
            name,
        }
    }
}

/// On one line and without anything that could change how the text around it
/// looks. `None` if nothing is left.
pub(crate) fn tidy(name: &str) -> Option<String> {
    let visible: String = name
        .chars()
        .map(|letter| if letter.is_whitespace() { ' ' } else { letter })
        .filter(|letter| !letter.is_control() && !is_hidden(*letter))
        .collect();
    let words: Vec<&str> = visible.split_whitespace().collect();
    let name = words.join(" ");
    if name.chars().count() <= MOST_LETTERS {
        return (!name.is_empty()).then_some(name);
    }
    let start: String = name.chars().take(MOST_LETTERS - 1).collect();
    Some(format!("{}…", start.trim_end()))
}

/// What somebody does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Use {
    pub visitor: Visitor,
    /// Id of the project. `None` if the folder belongs to none.
    pub project: Option<String>,
    /// Only a folder that belongs to no project.
    pub elsewhere: Option<Elsewhere>,
    /// `None` for a tool that does not exist.
    pub tool: Option<&'static str>,
    /// The error with which it was turned away.
    pub refused: Option<&'static str>,
    /// Only for a request to change something with Git.
    pub operation: Option<Operation>,
}

/// Where an agent was that is in no project. It says so itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Elsewhere {
    pub folder: String,
    /// It lies in a repository, so it can be put on the list.
    pub in_repository: bool,
}

/// The same thing done once or several times in a row. Times are seconds since
/// 1970.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Visit {
    /// Never used again, so a line can be told apart from others.
    pub id: u64,
    pub what: Use,
    pub count: u32,
    pub failed: u32,
    running: u32,
    /// Only for a request.
    pub ended: Option<Ending>,
    /// Why it ended like that, if the user has to do something about it.
    pub why: Option<String>,
    pub first: i64,
    pub last: i64,
}

impl Visit {
    /// Whether it is happening, or was a moment ago.
    pub fn is_now(&self, now: i64) -> bool {
        // The clock of the computer may have been set back.
        self.running > 0 || now - self.last < AROUND
    }
}

/// The last uses, only in memory.
#[derive(Debug, Default)]
pub struct Visits {
    lines: VecDeque<Visit>,
    next: u64,
}

impl Visits {
    /// Somebody begins to use a tool, or was refused. Returns the line it is in.
    pub fn begin(&mut self, what: Use, now: i64) -> u64 {
        let connection = &what.visitor.connection;
        let own = |line: &&mut Visit| line.what.visitor.connection == *connection;
        // Others may have done something in between.
        let last = self.lines.iter_mut().rev().find(own);
        let running = u32::from(what.refused.is_none());
        if let Some(line) = last.filter(|line| line.what == what && line.ended.is_none()) {
            line.count += 1;
            line.running += running;
            line.last = now;
            return line.id;
        }
        self.add(what, now)
    }

    fn add(&mut self, what: Use, now: i64) -> u64 {
        let running = u32::from(what.refused.is_none());
        if self.lines.len() == MOST_LINES {
            self.lines.pop_front();
        }
        let id = self.next;
        self.next += 1;
        self.lines.push_back(Visit {
            id,
            what,
            count: 1,
            failed: 0,
            running,
            ended: None,
            why: None,
            first: now,
            last: now,
        });
        id
    }

    /// A request to change something. Each one has a line of its own.
    pub fn request(&mut self, what: Use, ended: Ending, now: i64) -> u64 {
        let id = self.add(what, now);
        if let Some(line) = self.lines.back_mut() {
            line.running = u32::from(ended == Ending::Waiting);
            line.ended = Some(ended);
        }
        id
    }

    /// How a request ended. The agent may have gone while Git was at work, and
    /// what Git did counts more.
    pub fn settle(&mut self, id: u64, ending: Ending, now: i64) {
        let Some(line) = self.lines.iter_mut().find(|line| line.id == id) else {
            return;
        };
        let by_git = matches!(ending, Ending::Done | Ending::Failed);
        let open = match line.ended {
            Some(Ending::Waiting) => true,
            Some(Ending::Withdrawn) => by_git,
            _ => false,
        };
        if open {
            line.ended = Some(ending);
            line.running = 0;
            line.last = now;
        }
    }

    pub fn explain(&mut self, id: u64, why: String) {
        if let Some(line) = self.lines.iter_mut().find(|line| line.id == id) {
            line.why = Some(why);
        }
    }

    /// It has an answer. The line can be gone by now.
    pub fn end(&mut self, id: u64, failed: bool, now: i64) {
        if let Some(line) = self.lines.iter_mut().find(|line| line.id == id) {
            line.running = line.running.saturating_sub(1);
            line.failed += u32::from(failed);
            line.last = now;
        }
    }

    /// The latest first.
    pub fn latest(&self) -> Vec<&Visit> {
        let mut lines: Vec<&Visit> = self.lines.iter().collect();
        lines.sort_by_key(|line| std::cmp::Reverse((line.last, line.id)));
        lines
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(name: &str, title: &str) -> Option<String> {
        Visitor::new("a", name, title).name
    }

    fn board(connection: &str) -> Use {
        Use {
            visitor: Visitor::new(connection, "claude-code", ""),
            project: Some("shop".into()),
            elsewhere: None,
            tool: Some("board"),
            refused: None,
            operation: None,
        }
    }

    #[test]
    fn shows_the_name_an_agent_gives_itself() {
        assert_eq!(name("claude-code", "").unwrap(), "Claude Code");
        assert_eq!(name("codex-mcp-client", "Codex").unwrap(), "Codex");
        assert_eq!(name("antigravity-client", "").unwrap(), "Antigravity");
        assert_eq!(name("some-tool", "Some Tool").unwrap(), "Some Tool");
        assert_eq!(name("some-tool", " ").unwrap(), "some-tool");
        assert_eq!(name("", ""), None);
        assert_eq!(name(" \u{200b}\n\t", "\u{7}"), None);
    }

    #[test]
    fn a_name_cannot_change_what_is_around_it() {
        assert_eq!(name("a\nb\u{1b}[31m\u{202e}c", "").unwrap(), "a b[31mc");
        assert_eq!(name("a\u{2028}\u{2066}b\u{0}", "").unwrap(), "a b");
        let long = name(&"长".repeat(500), "").unwrap();
        assert_eq!(long.chars().count(), MOST_LETTERS);
        assert!(long.ends_with('…'));
        // The connection is only compared, but it comes from outside as well.
        let long = Visitor::new(&"x".repeat(500), "", "").connection;
        assert_eq!(long.chars().count(), MOST_LETTERS);
    }

    #[test]
    fn the_same_in_a_row_is_one_line() {
        let mut visits = Visits::default();
        for now in 0..12 {
            let id = visits.begin(board("a"), now);
            // Another conversation does not interrupt the row.
            let other = visits.begin(board("b"), now);
            visits.end(id, now == 3, now);
            visits.end(other, false, now);
        }
        let lines = visits.latest();
        assert_eq!(lines.len(), 2);
        assert_eq!((lines[1].count, lines[1].failed), (12, 1));
        assert_eq!((lines[1].first, lines[1].last), (0, 11));

        let status = Use {
            tool: Some("project_status"),
            ..board("a")
        };
        visits.begin(status, 20);
        visits.begin(board("a"), 21);
        assert_eq!(visits.latest().len(), 4);
        assert_eq!(visits.latest()[0].count, 1);
    }

    #[test]
    fn what_was_refused_has_a_line_of_its_own() {
        let mut visits = Visits::default();
        let done = visits.begin(board("a"), 0);
        visits.end(done, false, 0);
        let refused = Use {
            refused: Some("agents_paused"),
            ..board("a")
        };
        visits.begin(refused.clone(), 1);
        visits.begin(refused, 2);
        let lines = visits.latest();
        assert_eq!((lines.len(), lines[0].count), (2, 2));
        // Nothing is going on, so it only stays for a moment.
        assert!(lines[0].is_now(30) && !lines[0].is_now(62));
    }

    #[test]
    fn an_agent_is_here_until_a_minute_after_its_last_use() {
        let mut visits = Visits::default();
        let id = visits.begin(board("a"), 100);
        // A log from GitHub can take a while.
        assert!(visits.latest()[0].is_now(1000));
        visits.end(id, false, 1000);
        assert!(visits.latest()[0].is_now(1059));
        assert!(!visits.latest()[0].is_now(1060));
        assert!(visits.latest()[0].is_now(900));
    }

    #[test]
    fn forgets_the_oldest_lines() {
        let mut visits = Visits::default();
        let first = visits.begin(board("first"), 0);
        for number in 0..MOST_LINES {
            visits.begin(board(&number.to_string()), 1);
        }
        assert_eq!(visits.latest().len(), MOST_LINES);
        visits.end(first, true, 2);
        assert!(visits.latest().iter().all(|line| line.failed == 0));
    }

    #[test]
    fn every_request_has_a_line_and_one_ending() {
        let mut visits = Visits::default();
        let request = || Use {
            operation: Some(Operation::Push),
            ..board("one")
        };
        let first = visits.request(request(), Ending::Waiting, 0);
        let second = visits.request(request(), Ending::Waiting, 1);
        assert_ne!(first, second);
        visits.settle(first, Ending::Refused, 2);
        // Whatever comes later does not change it.
        visits.settle(first, Ending::Withdrawn, 3);
        // The agent goes, and then Git is ready.
        visits.settle(second, Ending::Withdrawn, 3);
        visits.settle(second, Ending::Done, 4);
        visits.settle(second, Ending::Withdrawn, 5);
        let ended: Vec<_> = visits.latest().iter().map(|line| line.ended).collect();
        assert_eq!(ended, [Some(Ending::Done), Some(Ending::Refused)]);
        assert!(!visits.latest()[0].is_now(100));
        // What it looks at next is not part of the request.
        visits.begin(board("one"), 6);
        assert_eq!(visits.latest().len(), 3);
    }
}
