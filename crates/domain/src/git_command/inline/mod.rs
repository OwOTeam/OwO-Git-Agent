//! Commands of Git in a line for the shell, as an agent is about to run it.
//!
//! `shell.rs` takes a line only if it is one single command and completely
//! certain. Agents put more into a line: `cd`, several commands, a message
//! between `<<EOF` and `EOF`. Here every command of Git is looked for, and each
//! says whether its words are certain. Only then it can be tried out. What is
//! hidden deeper, such as in a script, is not found: this reminds the user, and
//! locks nothing.

mod launches;
mod pieces;
mod quotes;
mod reader;
mod runs;
mod words;

use serde::{Deserialize, Serialize};

use super::{Effect, Operation, effect, parts};
use crate::programs::Program;
use launches::Launches;
use reader::{Manner, Reader};
use words::keeps_home;

/// A line can start a shell that gets another line.
const DEPTH: usize = 4;

/// Who reads the line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Shell {
    /// `bash`, `sh` and `zsh`.
    Posix,
    /// It has other rules, so no word is certain.
    PowerShell,
    /// The message of the agent could not be read. The line is all of it.
    Unknown,
}

/// One command of Git in a line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InLine {
    /// The words behind `git`.
    pub args: Vec<String>,
    /// What it reads, if that stands in the line.
    pub input: Option<String>,
    /// Where `cd` has gone before, one after the other.
    pub folders: Vec<String>,
    /// The shell makes exactly these words of it, and it runs unless something
    /// before it has failed.
    pub certain: bool,
    /// Only the shell knows in which folder it runs, or about which repository
    /// it is.
    pub lost: bool,
}

/// Stands for a command that nobody could read.
const UNREAD: &str = "…";

impl InLine {
    fn unread() -> Self {
        InLine {
            args: vec![UNREAD.to_owned()],
            input: None,
            folders: Vec::new(),
            certain: false,
            lost: true,
        }
    }
}

#[derive(Debug, Default, PartialEq, Eq)]
pub struct Found {
    launches: Launches,
    pub commands: Vec<InLine>,
    /// The line has nothing else in it. Whoever agrees to the commands has
    /// agreed to all of it.
    pub alone: bool,
}

/// A command that changes something, or of which nobody knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    pub command: InLine,
    pub operation: Operation,
}

/// Without knowing the folder of the user, so `~` leads somewhere unknown.
pub fn git_in(line: &str, shell: Shell) -> Found {
    git_from(line, shell, None)
}

/// `home` is the folder of the user, which `~` and `$HOME` stand for.
pub fn git_from(line: &str, shell: Shell, home: Option<&str>) -> Found {
    if shell == Shell::Unknown {
        return Found {
            launches: Launches::default(),
            commands: vec![InLine::unread()],
            alone: false,
        };
    }
    let home = home.filter(|_| keeps_home(line));
    let manner = Manner {
        shell,
        home,
        reserve: false,
    };
    let mut found = read(line, manner, DEPTH);
    if shell == Shell::PowerShell {
        found.alone = false;
        for command in &mut found.commands {
            command.certain = false;
        }
    }
    found
}

/// A launch spends the target's quota. Other commands in the same line still
/// count against the caller, except when the whole line just saves work.
/// Tasks check their own quota at turn boundaries and pass no caller here.
pub fn reserve_targets(line: &str, shell: Shell, caller: Option<Program>) -> Vec<Program> {
    if shell == Shell::Unknown {
        return caller.into_iter().collect();
    }
    let manner = Manner {
        shell,
        home: None,
        reserve: true,
    };
    let mut found = read(line, manner, DEPTH);
    if let Some(caller) = caller
        && (found.launches.targets.is_empty() || found.launches.other)
        && !only_finishing(&found)
    {
        found.launches.add(caller);
    }
    found.launches.targets
}

/// Git questions still apply to these commands.
fn only_finishing(found: &Found) -> bool {
    let allowed = |command: &InLine| {
        if !command.certain {
            return false;
        }
        let Some(parts) = parts(&command.args) else {
            return effect(&command.args) == Effect::Looks;
        };
        super::brings_nothing(parts.options)
            && (matches!(parts.name, "add" | "commit") || effect(&command.args) == Effect::Looks)
    };
    found.alone && !found.commands.is_empty() && found.commands.iter().all(allowed)
}

fn read(line: &str, manner: Manner<'_>, depth: usize) -> Found {
    let mut reader = Reader::new(line, manner, depth);
    reader.commands(None);
    let mut found = reader.found();
    for command in &mut found.commands {
        // It comes from a file or another program.
        command.certain &= command.input.is_some() || !reads_input(&command.args);
    }
    found
}

impl Found {
    /// `meaning` says what a short name stands for that the user has defined.
    pub fn changes(self, meaning: impl Fn(&InLine, &str) -> Option<String>) -> Vec<Change> {
        let changes = self.commands.into_iter().filter_map(|mut command| {
            if effect(&command.args) == Effect::Unknown {
                let name = parts(&command.args)?.name.to_owned();
                if let Some(meaning) = meaning(&command, &name) {
                    command.args = spelled_out(&command.args, &meaning);
                    // The shell gets another line, which nobody has read.
                    command.certain &= !meaning.trim().starts_with('!');
                }
            }
            let operation = match effect(&command.args) {
                Effect::Looks => return None,
                Effect::Does(operation) => operation,
                Effect::Unknown => Operation::Other,
            };
            Some(Change { command, operation })
        });
        changes.collect()
    }
}

/// Puts what a short name stands for in its place. That can be a line for the
/// shell, which begins with `!` and stays one word.
pub fn spelled_out(args: &[String], meaning: &str) -> Vec<String> {
    let Some(found) = parts(args).filter(|_| !meaning.trim().is_empty()) else {
        return args.to_vec();
    };
    let mut all = found.options.to_vec();
    let meaning = meaning.trim();
    if meaning.starts_with('!') {
        all.push(meaning.to_owned());
    } else {
        all.extend(meaning.split_whitespace().map(str::to_owned));
    }
    all.extend_from_slice(found.rest);
    all
}

/// Whether the command reads a message or a list from its input.
pub fn reads_input(args: &[String]) -> bool {
    let listed = ["-", "-F-", "--stdin", "--file=-", "--pathspec-from-file=-"];
    args.iter().any(|word| listed.contains(&word.as_str()))
        || parts(args).is_some_and(|found| found.name == "am")
}

#[cfg(test)]
mod place_tests;
#[cfg(test)]
mod tests;
