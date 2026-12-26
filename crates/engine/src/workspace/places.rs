//! Where a folder really is, and which repository is around it.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use owo_git_domain::work::What;
use owo_git_domain::work::places::placed;
use owo_git_domain::work::record::Record;

use crate::error::Result;
use crate::git::{Around, Git};
use crate::true_path::true_path;

/// Without links and other detours, as in the list of projects, so that both
/// can be compared. A folder that is gone stays as it is named.
pub(super) fn complete(path: &Path) -> PathBuf {
    let whole = true_path(path);
    whole.unwrap_or_else(|_| path.to_owned())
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

/// The work trees, also those that are gone.
pub(super) async fn work_trees(
    git: &Git,
    project: PathBuf,
    records: &[Record],
) -> Result<Vec<PathBuf>> {
    let mut roots = git.worktrees().await?;
    roots.push(project);
    let folders: BTreeSet<PathBuf> = records.iter().map(|one| (&one.folder).into()).collect();
    // A folder that still exists can be a part of a work tree.
    roots.extend(folders.into_iter().filter(|folder| !folder.exists()));
    let others = other_names(&roots, records);
    roots.extend(others);
    Ok(roots)
}

/// What agents call these folders if a link leads there. On macOS, `/tmp` is
/// one, and Git only reports the place behind it.
fn other_names(roots: &[PathBuf], records: &[Record]) -> BTreeSet<PathBuf> {
    let acts = records.iter().flat_map(|one| &one.log.acts);
    let unknown: BTreeSet<&Path> = acts
        .filter_map(|act| match &act.what {
            What::Edited { path, .. } if placed(path, roots).is_none() => Path::new(path).parent(),
            _ => None,
        })
        .filter(|folder| folder.is_absolute())
        .collect();
    let name = |folder: &Path| {
        let real = true_path(folder).ok()?;
        let around = roots.iter().filter(|root| real.starts_with(root));
        let root = around.max_by_key(|root| root.components().count())?;
        let inside = real.strip_prefix(root).ok()?;
        let above = folder.ancestors().nth(inside.components().count())?;
        folder.ends_with(inside).then(|| above.to_owned())
    };
    unknown.into_iter().filter_map(name).collect()
}
