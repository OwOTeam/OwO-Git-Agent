//! Which cards are only on other branches, for the note above the board.

use std::collections::BTreeMap;

use owo_git_domain::board::away::Away;
use serde::Serialize;

/// How many cards have their lines there. They are not on the board now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AwayView {
    pub branch: String,
    pub path: String,
    pub count: usize,
}

pub(super) fn away_view(away: &[Away]) -> Vec<AwayView> {
    let mut count: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    for task in away {
        // Without a branch, there is no place to send the user to.
        let Some(branch) = &task.branch else { continue };
        *count.entry((branch, &task.path)).or_default() += 1;
    }
    let views = count.into_iter().map(|((branch, path), count)| AwayView {
        branch: branch.to_owned(),
        path: path.to_owned(),
        count,
    });
    views.collect()
}
