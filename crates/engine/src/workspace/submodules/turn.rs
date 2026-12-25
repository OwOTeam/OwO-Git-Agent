//! Asks before a commit moves a submodule away from commits that the project
//! notes now. That happens by accident: after a pull, the folder is still at the
//! old commit and looks like a change of the user.

use owo_git_domain::submodule::{Moved, Standing};
use serde::Serialize;

use crate::error::{EngineError, Result};
use crate::git::{Git, Home};
use crate::workspace::Workspace;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Turn {
    /// The same submodule at the same commit has the same id.
    pub id: String,
    pub path: String,
    pub from: String,
    pub to: String,
    /// Where the new commit is, seen from the old one.
    pub standing: Standing,
}

impl Workspace {
    /// What the user should see before a commit.
    pub async fn turns(&self, id: &str) -> Result<Vec<Turn>> {
        let git = self.git(id)?;
        let mut turns = Vec::new();
        for moved in git.staged_moves().await? {
            // A merge only takes over what the other branch says.
            if git.is_from_merge(&moved).await {
                continue;
            }
            let standing = standing_of(&git, &moved).await?;
            if standing.loses_commits() {
                turns.push(Turn {
                    id: format!("{} {}", moved.to, moved.path),
                    path: moved.path,
                    from: moved.from,
                    to: moved.to,
                    standing,
                });
            }
        }
        Ok(turns)
    }

    /// Refuses to go on with anything the user has not seen and accepted.
    pub(in crate::workspace) async fn stop_turns(
        &self,
        id: &str,
        accepted: &[String],
    ) -> Result<()> {
        let turns = self.turns(id).await?;
        let open: Vec<String> = turns
            .into_iter()
            .filter(|turn| !accepted.contains(&turn.id))
            .map(|turn| turn.path)
            .collect();
        if open.is_empty() {
            return Ok(());
        }
        Err(EngineError::new("submodule_goes_back", open.join("\n")))
    }
}

async fn standing_of(git: &Git, moved: &Moved) -> Result<Standing> {
    // The name is only needed if the folder is empty, and then nobody can tell.
    if git.submodule_home("", &moved.path).await? != Home::Open {
        return Ok(Standing::Unknown);
    }
    let own = Git::new(git.path().join(&moved.path));
    own.standing(&moved.from, &moved.to).await
}
