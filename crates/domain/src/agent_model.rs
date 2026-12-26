//! Which model an agent works with, and how hard it thinks: decided for one
//! task, for a project, or for everything.

use serde::{Deserialize, Serialize};

use crate::board::Agent;

/// Both belong together, because each model has levels of its own. Without a
/// value, the agent decides that part, as it does in a terminal.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentModel {
    pub model: Option<String>,
    pub effort: Option<String>,
}

/// One decision for each agent. `None` leaves it to the next level.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct AgentModels {
    pub claude: Option<AgentModel>,
    pub codex: Option<AgentModel>,
}

/// Where a decision comes from. The first one that says something counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Task,
    Project,
    Settings,
    /// The agent uses its own settings.
    Agent,
}

impl AgentModel {
    /// Both become arguments of a program. One that begins with a dash would be
    /// an option there, such as one that switches off every question.
    pub fn is_valid(&self) -> bool {
        const MOST: usize = 200;
        let is_model = |name: &str| {
            let known = |c: char| c.is_ascii_alphanumeric() || "-._:/@[]".contains(c);
            name.len() <= MOST
                && name.starts_with(|c: char| c.is_ascii_alphanumeric())
                && name.chars().all(known)
        };
        let is_effort = |name: &str| {
            (1..=20).contains(&name.len()) && name.chars().all(|c| c.is_ascii_lowercase())
        };
        self.model.as_deref().is_none_or(is_model) && self.effort.as_deref().is_none_or(is_effort)
    }

    /// Without the spaces around. An empty name stays, and is not valid: who
    /// wanted to type one did not mean "whatever the agent takes".
    pub fn tidy(self) -> Self {
        let tidy = |text: Option<String>| text.map(|text| text.trim().to_owned());
        AgentModel {
            model: tidy(self.model),
            effort: tidy(self.effort),
        }
    }
}

impl AgentModels {
    /// Nothing is decided for any agent.
    pub fn is_empty(&self) -> bool {
        self.claude.is_none() && self.codex.is_none()
    }

    pub fn of(&self, agent: Agent) -> Option<&AgentModel> {
        match agent {
            Agent::Claude => self.claude.as_ref(),
            Agent::Codex => self.codex.as_ref(),
        }
    }

    pub fn is_valid(&self) -> bool {
        let mut all = [&self.claude, &self.codex].into_iter().flatten();
        all.all(AgentModel::is_valid)
    }
}

/// What counts for a task, and which level says so.
pub fn decide(
    agent: Agent,
    task: Option<AgentModel>,
    project: &AgentModels,
    settings: &AgentModels,
) -> (AgentModel, Level) {
    let task = task.map(|chosen| (chosen, Level::Task));
    let of = |models: &AgentModels, level| models.of(agent).cloned().map(|model| (model, level));
    task.or_else(|| of(project, Level::Project))
        .or_else(|| of(settings, Level::Settings))
        .unwrap_or((AgentModel::default(), Level::Agent))
}

/// Whether Claude Code works with another model than the one that was asked
/// for. It says so only in a warning when an organisation does not allow one.
/// `false` also stands for "cannot be told", such as for names of a gateway.
pub fn was_replaced(wanted: &str, used: &str) -> bool {
    const FAMILIES: [&str; 4] = ["fable", "opus", "sonnet", "haiku"];
    let plain = |name: &str| {
        let name = name.split('[').next().unwrap_or_default();
        name.to_ascii_lowercase()
    };
    let (wanted, used) = (plain(wanted), plain(used));
    if !used.starts_with("claude-") {
        return false;
    }
    if FAMILIES.contains(&wanted.as_str()) {
        return !used.contains(&wanted);
    }
    // One of them can have the date of its version at the end.
    let same = used.starts_with(&wanted) || wanted.starts_with(&used);
    wanted.starts_with("claude-") && !(same && is_dated(&wanted, &used))
}

/// Whether a text is about this name. A part of a word does not count: "low" is
/// not in "not allowed", and "gpt-5.5" is not in "gpt-5.5-mini".
pub fn is_named(text: &str, name: &str) -> bool {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || "-_".contains(c));
    !name.is_empty()
        && text.match_indices(name).any(|(at, _)| {
            let mut after = text[at + name.len()..].chars();
            let next = after.next();
            // A dot ends a sentence, or goes on with the name.
            let goes_on = part(next) || (next == Some('.') && part(after.next()));
            !goes_on && !part(text[..at].chars().next_back())
        })
}

/// Whether two names are the same apart from a date such as `-20260112`.
fn is_dated(one: &str, other: &str) -> bool {
    let (short, long) = if one.len() <= other.len() {
        (one, other)
    } else {
        (other, one)
    };
    let rest = long.strip_prefix(short).unwrap_or(long);
    let date = rest.strip_prefix('-').unwrap_or(rest);
    rest.is_empty() || (date.len() == 8 && date.chars().all(|c| c.is_ascii_digit()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chosen(model: &str, effort: &str) -> AgentModel {
        let some = |text: &str| (!text.is_empty()).then(|| text.to_owned());
        AgentModel {
            model: some(model),
            effort: some(effort),
        }
    }

    #[test]
    fn the_nearest_level_decides_about_both() {
        let one = |model| AgentModels {
            codex: Some(model),
            ..AgentModels::default()
        };
        let (project, settings) = (one(chosen("a", "")), one(chosen("b", "high")));
        let none = AgentModels::default();
        let decided = |task, project: &AgentModels, settings: &AgentModels| {
            decide(Agent::Codex, task, project, settings)
        };
        // An empty choice is one, too: the agent decides.
        let own = Some(AgentModel::default());
        assert_eq!(
            decided(own, &project, &settings),
            (AgentModel::default(), Level::Task)
        );
        // The effort of the settings was meant for another model.
        assert_eq!(
            decided(None, &project, &settings),
            (chosen("a", ""), Level::Project)
        );
        assert_eq!(
            decided(None, &none, &settings),
            (chosen("b", "high"), Level::Settings)
        );
        assert_eq!(decided(None, &none, &none).1, Level::Agent);
        assert_eq!(
            decide(Agent::Claude, None, &project, &settings).1,
            Level::Agent
        );
    }

    #[test]
    fn a_name_cannot_be_an_option() {
        for good in ["opus", "opus[1m]", "gpt-5.5", "arn:aws:x/y", "gemma4:cloud"] {
            assert!(chosen(good, "xhigh").is_valid(), "{good}");
        }
        for bad in [
            "--dangerously-skip-permissions",
            "-c",
            "a b",
            "a\nb",
            "模型",
        ] {
            assert!(!chosen(bad, "").is_valid(), "{bad}");
        }
        for bad in ["-x", "High", "very high"] {
            assert!(!chosen("", bad).is_valid(), "{bad}");
        }
        assert_eq!(chosen(" opus ", "").tidy(), chosen("opus", ""));
        // Nothing was typed, which is not the same as no choice.
        let empty = AgentModel {
            model: Some(" ".into()),
            effort: None,
        };
        assert!(!empty.tidy().is_valid());
    }

    #[test]
    fn a_part_of_a_word_is_not_a_name() {
        for (text, name) in [
            ("The level low is not supported", "low"),
            ("'low'", "low"),
            ("no access to gpt-5.5.", "gpt-5.5"),
            ("gpt-5.5-mini, but not gpt-5.5", "gpt-5.5"),
        ] {
            assert!(is_named(text, name), "{text}");
        }
        for (text, name) in [
            ("this is not allowed", "low"),
            ("lower", "low"),
            ("gpt-5.5-mini is not there", "gpt-5.5"),
            ("gpt-5.5 is not there", "gpt-5"),
            ("anything", ""),
        ] {
            assert!(!is_named(text, name), "{text}");
        }
    }

    #[test]
    fn notices_that_another_model_works() {
        for (wanted, used) in [
            ("opus", "claude-opus-5-6"),
            ("opus[1m]", "claude-opus-5-6[1m]"),
            ("claude-haiku-4-5", "claude-haiku-4-5-20251001"),
            ("claude-opus-5-6", "claude-opus-5-6"),
            // Nobody can tell.
            ("best", "claude-opus-5-6"),
            ("opus", "glm-5"),
            ("arn:aws:x", "claude-opus-5-6"),
        ] {
            assert!(!was_replaced(wanted, used), "{wanted} {used}");
        }
        for (wanted, used) in [
            ("opus", "claude-sonnet-5-6"),
            ("claude-opus-5-6", "claude-opus-5-5"),
            ("claude-opus-5", "claude-opus-5-6"),
        ] {
            assert!(was_replaced(wanted, used), "{wanted} {used}");
        }
    }
}
