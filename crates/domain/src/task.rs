//! Work that is handed to an agent on this computer (ADR-0023).

use serde::{Deserialize, Serialize};

pub mod command;
pub mod route;

use crate::git_command::Operation;
use crate::rehearsal::Rehearsal;

const TITLE_CHARS: usize = 60;
const SLUG_CHARS: usize = 32;

/// How much the agent may do without asking. Both programs have these modes;
/// the engine translates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Permission {
    /// Looks and proposes, and changes nothing.
    Plan,
    /// The user answers every request.
    Manual,
    /// On routed tasks only the user decides requests outside the workspace.
    #[default]
    Auto,
    /// Nobody is asked.
    Full,
}

/// A command that says whether the work is good, such as the tests.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Check {
    pub command: String,
    /// How often the agent may try again after a failure.
    pub rounds: u32,
}

impl Check {
    pub const MOST_ROUNDS: u32 = 5;

    pub fn is_valid(&self) -> bool {
        let command = self.command.trim();
        !command.is_empty() && command.len() <= 1_000 && self.rounds <= Check::MOST_ROUNDS
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Working,
    /// The agent waits for a permission.
    Asking,
    /// It has finished its turn, and the user may look at the result.
    Ready,
    Stopped,
    Failed,
    /// The user took the result over.
    Accepted,
    /// The user threw the result away.
    Discarded,
}

impl State {
    /// A process is running for it.
    pub fn is_active(self) -> bool {
        matches!(self, State::Working | State::Asking)
    }

    /// Nothing more can be said to it.
    pub fn is_closed(self) -> bool {
        matches!(self, State::Accepted | State::Discarded)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Running,
    Done,
    Failed,
    /// The user, a rule or the second model said no.
    Refused,
}

/// One entry of the course of a task, in the order in which it happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Step {
    User {
        text: String,
    },
    Agent {
        text: String,
    },
    /// A command, a changed file, or another tool.
    Tool {
        id: String,
        name: String,
        /// The command or the path. Never the output.
        about: String,
        outcome: Outcome,
    },
    /// A request for permission. `allowed` is `None` until it is answered.
    Request {
        id: String,
        name: String,
        about: String,
        allowed: Option<bool>,
        /// The task ended first, so it was not the user who refused.
        #[serde(default)]
        unanswered: bool,
    },
    /// A change with Git, shown before it happens.
    Git {
        id: String,
        operation: Operation,
        command: String,
        rehearsal: Box<Rehearsal>,
        allowed: Option<bool>,
        #[serde(default)]
        unanswered: bool,
    },
    /// The check of the project, after the agent said that it is done.
    Check {
        command: String,
        /// The end of it, if it failed.
        output: String,
        outcome: Outcome,
    },
    /// Why it ended, as an error code.
    Problem {
        code: String,
        detail: String,
    },
}

/// Leaves the folder of the project out of a path or a command. Whoever looks
/// at the project knows where it is.
pub fn without_folder(about: &str, folder: &str) -> String {
    let folder = folder.trim_end_matches(['/', '\\']);
    if folder.is_empty() {
        return about.to_owned();
    }
    about
        .replace(&format!("{folder}/"), "")
        .replace(&format!("{folder}\\"), "")
}

/// Marks a tool as finished. Reports may come twice or for an unknown tool.
pub fn finish(steps: &mut [Step], wanted: &str, result: Outcome) -> Option<usize> {
    let found = steps
        .iter_mut()
        .enumerate()
        .rev()
        .find_map(|(at, step)| match step {
            Step::Tool { id, outcome, .. } if id == wanted => Some((at, outcome)),
            _ => None,
        });
    let (at, outcome) = found?;
    if *outcome != Outcome::Running {
        return None;
    }
    *outcome = result;
    Some(at)
}

/// After the process has ended, nothing runs and nobody waits any more.
pub fn settle(steps: &mut [Step]) {
    for step in steps {
        match step {
            Step::Tool { outcome, .. } | Step::Check { outcome, .. }
                if *outcome == Outcome::Running =>
            {
                *outcome = Outcome::Failed;
            }
            Step::Request {
                allowed,
                unanswered,
                ..
            }
            | Step::Git {
                allowed,
                unanswered,
                ..
            } if allowed.is_none() => {
                *allowed = Some(false);
                *unanswered = true;
            }
            _ => {}
        }
    }
}

/// The program was closed while the agent worked. The course says so, because
/// otherwise it looks as if the user had stopped it.
pub fn cut_off(steps: &mut Vec<Step>) {
    settle(steps);
    steps.push(Step::Problem {
        code: "task_cut_off".to_owned(),
        detail: String::new(),
    });
}

/// What the agent hears when the check failed. The output comes from programs
/// of the project, so it is marked as such.
pub fn check_failed(command: &str, output: &str) -> String {
    format!(
        "The check of this project failed. Find the cause and fix it. Do not change or skip the \
         check to make it pass; if the check itself is wrong, say why.\n\n\
         Command: {command}\n\n<output>\n{output}\n</output>"
    )
}

/// The first line of what the user asked for.
pub fn title(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or_default().trim();
    if line.chars().count() <= TITLE_CHARS {
        return line.to_owned();
    }
    let start: String = line.chars().take(TITLE_CHARS - 1).collect();
    format!("{}…", start.trim_end())
}

/// Whether a branch looks like one that was made for a task.
pub fn is_task_branch(name: &str) -> bool {
    name.starts_with("task/")
}

/// A name for the branch of a task. Letters outside of ASCII are left out,
/// because some servers and scripts cannot handle them.
pub fn branch(title: &str, id: &str) -> String {
    let mut slug = String::new();
    for letter in title.chars() {
        if slug.len() >= SLUG_CHARS {
            break;
        }
        if letter.is_ascii_alphanumeric() {
            slug.push(letter.to_ascii_lowercase());
        } else if !slug.is_empty() && !slug.ends_with('-') {
            slug.push('-');
        }
    }
    let slug = slug.trim_matches('-');
    let id: String = id.chars().take(8).collect();
    if slug.is_empty() {
        format!("task/{id}")
    } else {
        format!("task/{slug}-{id}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tool(id: &str) -> Step {
        Step::Tool {
            id: id.to_owned(),
            name: "Bash".to_owned(),
            about: "ls".to_owned(),
            outcome: Outcome::Running,
        }
    }

    fn outcome(step: &Step) -> Option<Outcome> {
        match step {
            Step::Tool { outcome, .. } => Some(*outcome),
            _ => None,
        }
    }

    #[test]
    fn names_branches_so_that_every_server_accepts_them() {
        assert_eq!(
            branch("Fix: the login (again)", "0123456789"),
            "task/fix-the-login-again-01234567"
        );
        assert_eq!(branch("修复登录", "0123456789"), "task/01234567");
        assert_eq!(branch("../..", "ab"), "task/ab");
        let long = branch(&"word ".repeat(40), "ab");
        assert!(long.len() < 48 && !long.contains("--"), "{long}");
    }

    #[test]
    fn the_first_line_is_the_title() {
        assert_eq!(title("\n Fix it \nplease"), "Fix it");
        assert_eq!(title(&"长".repeat(80)).chars().count(), TITLE_CHARS);
    }

    #[test]
    fn paths_are_shown_without_the_folder() {
        let short = |about: &str| without_folder(about, "/home/ann/shop/");
        assert_eq!(short("/home/ann/shop/src/a.rs"), "src/a.rs");
        assert_eq!(short("cat /home/ann/shop/a /etc/b"), "cat a /etc/b");
        assert_eq!(short("/home/ann/shopping/a"), "/home/ann/shopping/a");
        assert_eq!(without_folder(r"C:\shop\a", r"C:\shop"), "a");
    }

    #[test]
    fn a_tool_ends_once() {
        let mut steps = vec![tool("a"), tool("b")];
        assert_eq!(finish(&mut steps, "a", Outcome::Refused), Some(0));
        assert_eq!(finish(&mut steps, "a", Outcome::Done), None);
        assert_eq!(finish(&mut steps, "unknown", Outcome::Done), None);
        assert_eq!(outcome(&steps[0]), Some(Outcome::Refused));
        assert_eq!(outcome(&steps[1]), Some(Outcome::Running));
    }

    #[test]
    fn nothing_stays_open_after_the_end() {
        let mut steps = vec![
            tool("a"),
            Step::Request {
                id: "r".to_owned(),
                name: "Write".to_owned(),
                about: "x.txt".to_owned(),
                allowed: None,
                unanswered: false,
            },
        ];
        cut_off(&mut steps);
        assert_eq!(outcome(&steps[0]), Some(Outcome::Failed));
        assert!(matches!(
            steps[1],
            Step::Request {
                allowed: Some(false),
                unanswered: true,
                ..
            }
        ));
        assert!(matches!(&steps[2], Step::Problem { code, .. } if code == "task_cut_off"));
    }

    #[test]
    fn only_a_running_task_is_active() {
        assert!(State::Asking.is_active() && !State::Ready.is_active());
        assert!(State::Accepted.is_closed() && !State::Stopped.is_closed());
    }
}
