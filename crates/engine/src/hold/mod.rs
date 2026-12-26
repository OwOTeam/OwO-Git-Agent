//! Holding commands of agents in the user's own terminal (ADR-0072): how the
//! program of the hook finds the service, what it does, and what ran without
//! a question.

mod gate;
mod missed;
mod program;

use std::path::{Path, PathBuf};

use owo_git_domain::git_command::{Change, InLine, git_in, parts, places};
use owo_git_domain::hold::Held;

pub use gate::Gate;
pub use missed::{Seen, forget, missed};
pub use program::{Answer, answer_hold};

use crate::git::{shared_storage, short_name};

/// In which projects, and in which files the hook is.
pub(crate) const HELD: &str = "held.json";

/// Everything in a line that changes something, and whether there is nothing
/// but certain commands of Git in it. Waits for Git if there is a short name.
pub(crate) fn changes(held: &Held) -> (Vec<Change>, bool) {
    let found = git_in(&held.line, held.shell);
    let is_certain = found.alone && found.commands.iter().all(|command| command.certain);
    let start = Path::new(&held.folder);
    let meaning = |command: &InLine, name: &str| {
        let options = parts(&command.args).map_or(&[][..], |parts| parts.options);
        short_name(&folder(start, command), &places(options), name)
    };
    let changes = found.changes(meaning);
    let is_plain = is_certain && changes.iter().all(|change| change.command.certain);
    (changes, is_plain)
}

/// Where a command begins, after every `cd` before it.
pub(crate) fn folder(start: &Path, command: &InLine) -> PathBuf {
    let mut place = start.to_path_buf();
    for folder in &command.folders {
        place.push(native(folder));
    }
    place
}

/// The repository that a folder belongs to. Only small files are read.
fn storage_around(folder: &Path) -> Option<PathBuf> {
    folder.ancestors().find_map(shared_storage)
}

/// On Windows, the shell of Git writes `/c/Users` for `C:\Users`.
fn native(folder: &str) -> PathBuf {
    let mut letters = folder.chars();
    let drive = match (letters.next(), letters.next(), letters.next()) {
        (Some('/'), Some(drive), None | Some('/')) if drive.is_ascii_alphabetic() => drive,
        _ => return folder.into(),
    };
    match cfg!(windows) {
        true => format!("{drive}:/{}", folder.get(3..).unwrap_or_default()).into(),
        false => folder.into(),
    }
}
