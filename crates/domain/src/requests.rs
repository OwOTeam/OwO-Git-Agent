//! An agent outside of this program asks for a Git command: how long it waits,
//! what the user is warned about, and how it can end.

use serde::Serialize;

use crate::git_command::{Operation, Parts, parts};
use crate::model::Language;

/// Nobody has to sit in front of the screen, but an answer that comes much
/// later is about something the agent has forgotten.
const LONGEST: u64 = 600;
/// If an agent does not say how long it waits for a tool.
const USUAL: u64 = 60;
/// The agent has to hear that nobody answered before it gives up by itself.
const MARGIN: u64 = 10;
/// How long a command is held for the user in the terminal of an agent.
pub const HELD: u64 = LONGEST;

/// What an agent is set to, so that a request can wait as long as possible.
pub const WANTED_LIMIT: u64 = LONGEST;

/// Seconds until a request is over. `limit` is how long the agent waits.
pub fn patience(limit: Option<u64>) -> u64 {
    let limit = limit.unwrap_or(USUAL);
    limit.saturating_sub(MARGIN).clamp(1, LONGEST)
}

/// What cannot be seen in a picture of the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Warning {
    /// Others will see it.
    Published,
    /// Takes away commits on the remote.
    Overwrites,
    /// Deletes a branch or tag on the remote.
    DeletesThere,
    /// Throws away changes or commits. A backup is kept.
    Discards,
    /// Nothing is kept.
    Final,
}

pub fn warnings(operation: Operation, args: &[String]) -> Vec<Warning> {
    let words = parts(args).map_or(&[][..], |Parts { rest, .. }| rest);
    let has = |options: &[&str]| words.iter().any(|word| options.contains(&word.as_str()));
    let begins = |start: &str| words.iter().any(|word| word.starts_with(start));
    let forces = begins("--force")
        || words.iter().any(|word| {
            let letters = word.strip_prefix('-').unwrap_or_default();
            letters.contains('f') && letters.bytes().all(|byte| byte.is_ascii_alphabetic())
        });
    let mut found = Vec::new();
    let mut warn = |applies: bool, warning| found.extend(applies.then_some(warning));
    match operation {
        Operation::Push => {
            warn(true, Warning::Published);
            let overwrites = forces || begins("+") || has(&["--mirror"]);
            warn(overwrites, Warning::Overwrites);
            warn(
                has(&["--delete", "-d", "--prune", "--mirror"]) || begins(":"),
                Warning::DeletesThere,
            );
        }
        Operation::Reset => warn(has(&["--hard"]), Warning::Discards),
        Operation::Restore => {
            let only_staged = has(&["--staged", "-S"]) && !has(&["--worktree", "-W"]);
            warn(!only_staged, Warning::Discards);
        }
        Operation::Clean => warn(true, Warning::Discards),
        Operation::Switch => {
            let discards = forces || has(&["--discard-changes"]);
            warn(discards, Warning::Discards);
        }
        Operation::Branch => warn(has(&["-D"]), Warning::Discards),
        Operation::Tag => warn(has(&["-d", "--delete"]), Warning::Final),
        Operation::Stash => warn(has(&["drop", "clear"]), Warning::Final),
        _ => {}
    }
    found
}

/// What the system shows if there is no window. It can be read on a locked
/// screen, so it names the kind of command and not the command. `kind` is
/// something like `git push`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    pub title: String,
    pub text: String,
}

pub fn notice(name: Option<&str>, project: &str, kind: &str, language: Language) -> Notice {
    let (nameless, asks, open) = match language {
        Language::Chinese => ("一个智能体", "在等你同意", "打开 OwO! Git Agent 来决定。"),
        Language::German => (
            "Ein Agent",
            "wartet auf deine Zustimmung",
            "Öffne OwO! Git Agent, um zu entscheiden.",
        ),
        Language::English => (
            "An agent",
            "is waiting for your consent",
            "Open OwO! Git Agent to decide.",
        ),
    };
    let space = if language == Language::Chinese && name.is_none() {
        ""
    } else {
        " "
    };
    Notice {
        title: format!("{}{space}{asks}", name.unwrap_or(nameless)),
        text: format!("{kind} · {project}\n{open}"),
    }
}

/// How a request stands, for the list of what agents did.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Ending {
    /// The user has not decided yet, or it is being carried out.
    Waiting,
    Done,
    /// The user agreed, and the agent carries it out in its own terminal. How
    /// that ends is not known here.
    Allowed,
    /// The user agreed, but there would have been no backup. The agent was told
    /// not to run it.
    Unsaved,
    /// The user agreed, but Git could not do it.
    Failed,
    Refused,
    /// Nobody answered in time.
    Expired,
    /// The agent has gone, or the user paused all of them.
    Withdrawn,
    /// Not one of the commands that can be asked for. The user was not bothered.
    NotPossible,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::git_command::{Effect, effect};

    #[test]
    fn is_over_before_the_agent_gives_up() {
        assert_eq!(patience(None), 50);
        assert_eq!(patience(Some(60)), 50);
        assert_eq!(patience(Some(600)), 590);
        assert_eq!(patience(Some(1800)), 600);
        assert_eq!(patience(Some(3)), 1);
        assert_eq!(patience(Some(u64::MAX)), 600);
    }

    #[test]
    fn says_little_on_a_locked_screen() {
        let said = notice(Some("Codex"), "shop", "git commit", Language::English);
        assert_eq!(said.title, "Codex is waiting for your consent");
        assert_eq!(
            said.text,
            "git commit · shop\nOpen OwO! Git Agent to decide."
        );
        let said = notice(None, "shop", "git push", Language::Chinese);
        assert_eq!(said.title, "一个智能体在等你同意");
    }

    #[test]
    fn warns_about_what_leaves_and_what_is_lost() {
        use Warning::{DeletesThere, Discards, Final, Overwrites, Published};
        for (line, expected) in [
            ("push", &[Published][..]),
            (
                "push --force-with-lease origin main",
                &[Published, Overwrites],
            ),
            ("push --force-with-lease=main:abc", &[Published, Overwrites]),
            ("push origin --delete old", &[Published, DeletesThere]),
            ("push origin :old", &[Published, DeletesThere]),
            ("push -uf origin main", &[Published, Overwrites]),
            ("-C web push origin +main", &[Published, Overwrites]),
            ("push --mirror", &[Published, Overwrites, DeletesThere]),
            ("clean -fd", &[Discards]),
            ("switch -f main", &[Discards]),
            ("switch topic", &[]),
            ("push --follow-tags", &[Published]),
            ("commit -m push", &[]),
            ("merge topic", &[]),
            ("reset --hard HEAD~1", &[Discards]),
            ("reset HEAD~1", &[]),
            ("restore a.txt", &[Discards]),
            ("checkout -- a.txt", &[Discards]),
            ("restore --staged a.txt", &[]),
            ("restore --staged --worktree a.txt", &[Discards]),
            ("branch -D old", &[Discards]),
            ("branch -d old", &[]),
            ("tag -d v1", &[Final]),
            ("stash drop", &[Final]),
            ("stash push -u", &[]),
        ] {
            let args: Vec<String> = line.split(' ').map(str::to_owned).collect();
            let Effect::Does(operation) = effect(&args) else {
                panic!("{line}");
            };
            assert_eq!(warnings(operation, &args), expected, "{line}");
        }
    }
}
