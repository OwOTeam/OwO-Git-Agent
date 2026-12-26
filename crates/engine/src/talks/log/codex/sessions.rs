//! Commands of Codex that go on while the agent does something else. Codex
//! gives each of them a number, and names that number in three places: in the
//! answer to a call without a script, before each step of the model (from 0.176
//! on), and once the command is over (from 0.162 on).

use std::collections::{HashMap, HashSet};

use owo_git_domain::work::{End, What};
use serde_json::Value;

use super::super::Acts;

/// A command that a script called, and that was not over with the script.
#[derive(Clone)]
pub struct Left {
    /// What stands for it in the acts, if there is something.
    pub act: Option<String>,
    pub what: What,
    pub from: String,
}

#[derive(Clone)]
struct Session {
    act: String,
    /// The state of Codex named it, so it will also say when it is gone.
    listed: bool,
}

#[derive(Default, Clone)]
pub struct Sessions {
    running: HashMap<String, Session>,
    /// Codex forgot them. Their end can be told a moment later.
    gone: HashMap<String, String>,
    over: HashSet<String>,
    /// Calls that ask how one of them goes on, with its number.
    polls: HashMap<String, String>,
}

impl Sessions {
    /// The answer to a call without a script has named the number.
    pub fn begin(&mut self, number: String, call: &str) {
        let act = call.to_owned();
        let listed = false;
        // After a new start, Codex can give a number once more.
        self.over.remove(&number);
        self.running.insert(number, Session { act, listed });
    }

    pub fn poll(&mut self, call: &str, number: String) {
        self.polls.insert(call.to_owned(), number);
    }

    /// The command that this call has asked about.
    pub fn polled(&mut self, call: &str) -> Option<String> {
        self.polls.remove(call)
    }

    /// It is over. Returns what stands for it in the acts.
    pub fn end(&mut self, number: String) -> Option<String> {
        let known = self.running.remove(&number).map(|session| session.act);
        let known = known.or_else(|| self.gone.remove(&number));
        self.over.insert(number);
        known
    }

    /// Before each step, Codex tells the model which commands still run, and
    /// writes down what is different from the last time. Commands have no words
    /// there. `left` is what the scripts since the last step left running, and
    /// `since` is when that step began.
    pub fn state(
        &mut self,
        acts: &mut Acts,
        payload: &Value,
        left: &mut Vec<Left>,
        since: &str,
        at: &str,
    ) {
        let told = payload["state"].get("command_sessions");
        // Without a word about them, a whole state says that there are none.
        let is_whole = payload["full"].as_bool() == Some(true);
        let forgets = is_whole || told.is_some_and(Value::is_null);
        let told = told.and_then(|told| told["sessions"].as_object());
        let status = |one: &Value| one["status"].as_str().map(|word| word == "Running");
        let still_runs = |number: &String| match told.and_then(|told| told.get(number)) {
            Some(Value::Null) => false,
            // Only what is different is repeated.
            Some(one) => status(one) != Some(false),
            None => !forgets,
        };
        let is_gone =
            |number: &String, session: &mut Session| session.listed && !still_runs(number);
        for (number, session) in self.running.extract_if(is_gone) {
            acts.end(&session.act, at, End::Unclear);
            self.gone.insert(number, session.act);
        }

        let mut new = Vec::new();
        for (number, one) in told.into_iter().flatten() {
            if let Some(session) = self.running.get_mut(number) {
                session.listed = true;
            } else if status(one) == Some(true) && !self.over.contains(number) {
                new.push(number);
            }
        }
        // With more than one, nobody can say which is which.
        let is_clear = new.len() == 1 && left.len() == 1;
        let mut only = if is_clear { left.pop() } else { None };
        for number in new {
            let left = only.take().unwrap_or_else(|| Left {
                act: None,
                what: What::ran("", "", true),
                from: since.to_owned(),
            });
            let act = left.act.unwrap_or_else(|| format!("session:{number}:{at}"));
            acts.begin(&act, &left.from, left.what);
            acts.go_on(&act);
            let listed = true;
            self.running.insert(number.clone(), Session { act, listed });
        }
    }
}
