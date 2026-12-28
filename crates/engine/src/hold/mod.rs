//! Holding commands of agents in the user's own terminal (ADR-0072): how the
//! program of the hook finds the service, what it does, and what ran without
//! a question.

mod gate;
mod missed;
mod program;
mod reserve;
mod service;
mod spot;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use owo_git_domain::git_command::{Change, InLine, git_from, parts, places};
use owo_git_domain::hold::Held;

pub use gate::Gate;
pub(crate) use missed::note_lost;
pub use missed::{Seen, forget, missed};
pub use program::answer_hold;
pub(crate) use reserve::ReserveGates;
pub use service::{Answer, Proof};
pub(crate) use spot::{Spot, around, spot};

use crate::git::{short_name, straight};

/// In which projects, and in which files the hook is.
pub(crate) const HELD: &str = "held.json";
/// A task started here stops at the end of its turn, not in this hook. The
/// Git stand-in has its own marker and might not have been installed.
pub(crate) const TASK_TURN: &str = "OWO_GIT_AGENT_TASK_TURN";
/// For asking Git about all short names in a line. One without an answer is
/// taken for a command that changes something.
const SHORT_NAMES: Duration = Duration::from_secs(3);

/// Everything in a line that changes something, and whether there is nothing
/// but certain commands of Git in it. Waits for Git if there is a short name.
pub(crate) fn changes(held: &Held) -> (Vec<Change>, bool) {
    let home = folder_of_user();
    let found = git_from(&held.line, held.shell, home.as_deref());
    let is_certain = found.alone && found.commands.iter().all(|command| command.certain);
    let (start, until) = (Path::new(&held.folder), Instant::now() + SHORT_NAMES);
    let meaning = |command: &InLine, name: &str| {
        let is_name = |byte: u8| byte.is_ascii_alphanumeric() || byte == b'-';
        if !name.bytes().all(is_name) {
            return None;
        }
        let place = folder(start, command);
        if command.lost || !place.is_dir() {
            // Most of them are the same everywhere.
            return short_name(start, &[], name, until);
        }
        let options = parts(&command.args).map_or(&[][..], |parts| parts.options);
        short_name(&place, &places(options), name, until)
    };
    let changes = found.changes(meaning);
    let is_plain = is_certain && changes.iter().all(|change| change.command.certain);
    (changes, is_plain)
}

/// What `~` stands for in the shell of an agent.
fn folder_of_user() -> Option<String> {
    let own = std::env::var("HOME").ok();
    let own = own.filter(|home| Path::new(home).is_absolute());
    own.or_else(|| {
        let folders = directories::BaseDirs::new()?;
        folders.home_dir().to_str().map(str::to_owned)
    })
}

/// Where a command begins, after every `cd` before it. A shell takes `..` back
/// by the words, also behind a link.
pub(crate) fn folder(start: &Path, command: &InLine) -> PathBuf {
    let folders = command.folders.iter().map(|folder| native(folder));
    folders.fold(start.to_path_buf(), |place, folder| {
        straight(&place.join(folder))
    })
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
