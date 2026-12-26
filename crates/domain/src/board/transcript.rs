//! A conversation as it can be read again: who said what, and which tools ran.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    User,
    Agent,
}

/// How often a tool ran between two messages. What it returned is left out:
/// that is nearly all of a conversation and hard to read.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ToolUse {
    pub name: String,
    pub count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Said {
    pub role: Role,
    pub at: String,
    /// Markdown.
    pub text: String,
    /// Tools that ran after these words.
    pub tools: Vec<ToolUse>,
    /// The conversation goes on in a new file from here.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub new_file: bool,
}

/// Collects a conversation while its files are read.
#[derive(Debug, Default)]
pub struct Transcript {
    pub messages: Vec<Said>,
    /// Nothing was said in the file that is read now.
    is_new_file: bool,
}

impl Transcript {
    /// What comes next is in another file.
    pub fn turn_over(&mut self) {
        self.is_new_file = !self.messages.is_empty();
    }

    /// The last message, if the agent goes on with it.
    fn of_agent(&mut self) -> Option<&mut Said> {
        let last = self.messages.last_mut().filter(|_| !self.is_new_file);
        last.filter(|last| last.role == Role::Agent)
    }

    fn begin(&mut self, role: Role, at: &str, text: &str) {
        self.messages.push(Said {
            role,
            at: at.to_owned(),
            text: text.to_owned(),
            tools: Vec::new(),
            new_file: std::mem::take(&mut self.is_new_file),
        });
    }

    /// Words of the same side that follow each other become one message: agents
    /// say a sentence, use a tool, and go on.
    pub fn say(&mut self, role: Role, at: &str, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        if role == Role::Agent
            && let Some(last) = self.of_agent()
        {
            if !last.text.is_empty() {
                last.text.push_str("\n\n");
            }
            last.text.push_str(text);
            return;
        }
        self.begin(role, at, text);
    }

    pub fn use_tool(&mut self, at: &str, name: &str) {
        // Extensions add a prefix, as in `mcp__github__create_issue`.
        let name = name.rsplit("__").next().unwrap_or(name);
        if self.of_agent().is_none() {
            self.begin(Role::Agent, at, "");
        }
        let Some(last) = self.messages.last_mut() else {
            return;
        };
        match last.tools.iter_mut().find(|tool| tool.name == name) {
            Some(tool) => tool.count += 1,
            None => last.tools.push(ToolUse {
                name: name.to_owned(),
                count: 1,
            }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_what_belongs_together() {
        let mut talk = Transcript::default();
        talk.say(Role::User, "1", "fix it");
        talk.use_tool("2", "Read");
        talk.say(Role::Agent, "3", "Found it.");
        talk.use_tool("4", "mcp__x__Edit");
        talk.use_tool("5", "Read");
        talk.say(Role::Agent, "6", "Done.");
        talk.say(Role::User, "7", "  ");
        talk.say(Role::User, "8", "thanks");
        assert_eq!(talk.messages.len(), 3);
        let answer = &talk.messages[1];
        assert_eq!(
            (answer.at.as_str(), answer.text.as_str()),
            ("2", "Found it.\n\nDone.")
        );
        let tools: Vec<_> = answer
            .tools
            .iter()
            .map(|t| (t.name.as_str(), t.count))
            .collect();
        assert_eq!(tools, [("Read", 2), ("Edit", 1)]);
    }

    #[test]
    fn says_where_it_goes_on_in_a_new_file() {
        let mut talk = Transcript::default();
        talk.turn_over();
        talk.say(Role::User, "1", "fix it");
        talk.say(Role::Agent, "2", "Half of it.");
        // Nothing new is in this one.
        talk.turn_over();
        talk.turn_over();
        talk.say(Role::Agent, "3", "And the rest.");
        talk.use_tool("4", "Read");
        talk.say(Role::User, "5", "thanks");
        let seams: Vec<bool> = talk.messages.iter().map(|said| said.new_file).collect();
        assert_eq!(seams, [false, false, true, false]);
        assert_eq!(talk.messages[2].tools.len(), 1);
    }
}
