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
}

/// Collects a conversation while its file is read.
#[derive(Debug, Default)]
pub struct Transcript {
    pub messages: Vec<Said>,
}

impl Transcript {
    /// Words of the same side that follow each other become one message: agents
    /// say a sentence, use a tool, and go on.
    pub fn say(&mut self, role: Role, at: &str, text: &str) {
        let text = text.trim();
        if text.is_empty() {
            return;
        }
        if let Some(last) = self.messages.last_mut()
            && last.role == role
            && role == Role::Agent
        {
            if !last.text.is_empty() {
                last.text.push_str("\n\n");
            }
            last.text.push_str(text);
            return;
        }
        self.messages.push(Said {
            role,
            at: at.to_owned(),
            text: text.to_owned(),
            tools: Vec::new(),
        });
    }

    pub fn use_tool(&mut self, at: &str, name: &str) {
        // Extensions add a prefix, as in `mcp__github__create_issue`.
        let name = name.rsplit("__").next().unwrap_or(name);
        if !matches!(self.messages.last(), Some(last) if last.role == Role::Agent) {
            self.messages.push(Said {
                role: Role::Agent,
                at: at.to_owned(),
                text: String::new(),
                tools: Vec::new(),
            });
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
}
