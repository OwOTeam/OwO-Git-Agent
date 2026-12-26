//! The three files of a board. Version 0.1.0 reads the first one and version
//! 1.0.0 the second one, so they only contain what those know. See ADR-0033 and
//! ADR-0068.

use std::path::{Path, PathBuf};

use owo_git_domain::board::Board;
use owo_git_domain::board::beyond::Beyond;
use owo_git_domain::board::rest::Rest;
use owo_git_domain::diff::fingerprint;

use crate::error::{EngineError, Result};
use crate::store::{read_json, second, write_json};

/// A board as it is saved.
pub(super) struct Saved {
    pub(super) board: Board,
    /// Stands for its first file.
    first: String,
    /// What the third file says. `None` if there is none.
    beyond: Option<Beyond>,
}

fn third(file: &Path) -> PathBuf {
    file.with_extension("beyond.json")
}

/// An empty board if there is none. A damaged file is an error.
pub(super) fn read_board(file: &Path) -> Result<Saved> {
    let content: Option<Board> = read_json(file)?;
    let first = content.as_ref().map(stamp).transpose()?.unwrap_or_default();
    let rest: Rest = read_json(&second(file))?.unwrap_or_default();
    let beyond: Option<Beyond> = read_json(&third(file))?;
    let board = content.unwrap_or_default().join(rest.of(&first));
    Ok(Saved {
        board: board.know_beyond(beyond.clone()),
        first,
        beyond,
    })
}

/// The second file comes before the first one, and keeps what it said before. If
/// the program is stopped in between, both files say what they said before the
/// change. The third one needs none of that: each of its entries names what it
/// belongs to, and the next scan writes them again.
pub(super) fn write_board(file: &Path, before: &Saved, board: &Board) -> Result<()> {
    let (first, mut rest) = board.split();
    let mut old = before.board.split().1;
    old.first.clone_from(&before.first);
    rest.first = stamp(&first)?;
    rest.before = Some(Box::new(old));
    let beyond = Some(board.beyond());
    // Also if it is empty: without it, nothing in the trash would be new.
    if beyond != before.beyond {
        write_json(&third(file), &beyond)?;
    }
    write_json(&second(file), &rest)?;
    write_json(file, &first)
}

fn stamp(first: &Board) -> Result<String> {
    let bytes = serde_json::to_vec(first);
    let bytes = bytes.map_err(|error| EngineError::new("bad_file", error.to_string()))?;
    Ok(fingerprint(&bytes))
}
