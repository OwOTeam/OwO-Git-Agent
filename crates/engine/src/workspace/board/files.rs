//! The two files of a board. Version 0.1.0 reads the first one, so it only
//! contains what that version knows. See ADR-0033.

use std::path::{Path, PathBuf};

use owo_git_domain::board::Board;
use owo_git_domain::board::rest::Rest;

use crate::error::Result;
use crate::store::{read_json, write_json};

/// `boards/<id>.json` goes with `boards/<id>.more.json`.
fn second(first: &Path) -> PathBuf {
    first.with_extension("more.json")
}

/// An empty board if there is none. A damaged file is an error.
pub(super) fn read_board(file: &Path) -> Result<Board> {
    let first: Board = read_json(file)?.unwrap_or_default();
    let rest: Rest = read_json(&second(file))?.unwrap_or_default();
    Ok(first.join(rest))
}

/// The second file comes first: without it, a card would show the wrong
/// column, while a second file that is ahead only adds nothing.
pub(super) fn write_board(file: &Path, board: &Board) -> Result<()> {
    let (first, rest) = board.split();
    write_json(&second(file), &rest)?;
    write_json(file, &first)
}
