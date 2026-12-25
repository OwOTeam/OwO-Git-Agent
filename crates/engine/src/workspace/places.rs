//! Where a folder really is, and which repository is around it.

use std::path::{Path, PathBuf};

use crate::error::Result;
use crate::git::{Around, Git};

/// Without links and other detours, as in the list of projects, so that both
/// can be compared. A folder that is gone stays as it is named.
pub(super) fn complete(path: &Path) -> PathBuf {
    let whole = path.canonicalize().map(without_prefix);
    whole.unwrap_or_else(|_| path.to_owned())
}

/// Windows marks absolute paths with `\\?\`, which other programs do not
/// understand.
pub(super) fn without_prefix(path: PathBuf) -> PathBuf {
    match path.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(plain) if !plain.starts_with("UNC") => plain.into(),
        _ => path,
    }
}

/// What is around `place`, which is `ground` or will be made in it. Both are
/// complete. A repository that leaves the place out does not count: many keep
/// their settings in one around everything else.
pub(super) async fn around(ground: &Path, place: &Path) -> Result<Around> {
    let root = match Git::new(ground).surroundings().await? {
        Around::Repository(root) => complete(&root),
        other => return Ok(other),
    };
    if root != place && Git::new(&root).leaves_out(place).await? {
        return Ok(Around::Nothing);
    }
    Ok(Around::Repository(root))
}
