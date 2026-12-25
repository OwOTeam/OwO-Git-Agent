//! A copy in which something can be tried out, and what it looks like then.

use owo_git_domain::rehearsal::{Moment, Rehearsal, draw};
use tempfile::TempDir;

use super::MOST_FILES;
use crate::error::Result;
use crate::git::Git;

/// Goes away together with everything in it.
pub struct Stage {
    folder: TempDir,
    /// Nothing that happens here reaches the project.
    pub git: Git,
    /// The files as they were, for finding out which ones are different.
    files: String,
}

impl Stage {
    /// How the files were, as a snapshot.
    pub(super) fn files(&self) -> &str {
        &self.files
    }

    /// Where the copy has gone, from commit to commit.
    pub(super) async fn visited(&self) -> Result<Vec<(String, String)>> {
        let log = self.git.path().join(".git/logs/HEAD");
        let log = tokio::fs::read_to_string(log).await.unwrap_or_default();
        let nothing = self.git.empty_tree().await?;
        let or_nothing = |id: &str| match id.bytes().all(|byte| byte == b'0') {
            true => nothing.clone(),
            false => id.to_owned(),
        };
        let steps = log.lines().filter_map(|line| {
            let (from, rest) = line.split_once(' ')?;
            Some((or_nothing(from), or_nothing(rest.split(' ').next()?)))
        });
        Ok(steps.collect())
    }

    /// As a text, because Git writes it into its messages.
    pub fn path(&self) -> String {
        self.git.path().to_string_lossy().into_owned()
    }
}

impl Git {
    /// `None` if there are more files than anybody wants to wait for. `start`
    /// says where the branches point in the copy.
    pub async fn stage_for_trial(&self, start: &Moment) -> Result<Option<Stage>> {
        let files = self.snapshot().await?;
        let listed = self
            .run(&["ls-tree", "-r", "-z", "--name-only", &files])
            .await?;
        if listed.iter().filter(|byte| **byte == 0).count() > MOST_FILES {
            return Ok(None);
        }
        let folder = tempfile::tempdir()?;
        let place = folder.path().join("copy");
        let git = self.copy_to(&place, &files, start).await?;
        Ok(Some(Stage { folder, git, files }))
    }

    /// Both pictures. `after` comes from the stage, maybe with something it
    /// cannot know, such as where a branch on the remote will be.
    pub async fn outcome(&self, stage: Stage, before: &Moment, after: Moment) -> Result<Rehearsal> {
        let conflicts = stage.git.status().await?.conflicts;
        let files = stage.git.touched(&stage.files).await?;
        let (before, after) = stage.git.pictures(before, &after).await?;
        // Kept until here: the commits are read from the copy.
        drop(stage.folder);
        Ok(Rehearsal {
            before,
            after,
            conflicts: conflicts.into_iter().map(|one| one.path).collect(),
            ..Rehearsal::default()
        }
        .with_files(&files))
    }

    /// Nothing changes, or nobody can say what does.
    pub fn still(before: &Moment, unknown: Option<&str>) -> Rehearsal {
        let (picture, _) = draw(before, before, &[]);
        Rehearsal {
            before: picture.clone(),
            after: picture,
            unknown: unknown.map(str::to_owned),
            ..Rehearsal::default()
        }
    }
}
