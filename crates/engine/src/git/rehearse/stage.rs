//! A copy in which something can be tried out, and what it looks like then.

use owo_git_domain::rehearsal::{Moment, Rehearsal, Touched, draw};
use owo_git_domain::submodule::{Step, steps_between};
use tempfile::TempDir;

use super::MOST_FILES;
use crate::error::Result;
use crate::git::{Git, Home};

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
        if self.is_too_large().await? {
            return Ok(None);
        }
        let files = self.snapshot().await?;
        let folder = tempfile::tempdir()?;
        let place = folder.path().join("copy");
        let git = self.copy_to(&place, &files, start).await?;
        Ok(Some(Stage { folder, git, files }))
    }

    /// Whether a copy of all files takes too long.
    pub(super) async fn is_too_large(&self) -> Result<bool> {
        let args = ["ls-files", "-z", "--cached", "--others"];
        let listed = self
            .run(&[&args[..], &["--exclude-standard"]].concat())
            .await?;
        Ok(listed.iter().filter(|byte| **byte == 0).count() > MOST_FILES)
    }

    /// Both pictures. `after` comes from the stage, maybe with something it
    /// cannot know, such as where a branch on the remote will be.
    pub async fn outcome(
        &self,
        stage: Stage,
        before: &Moment,
        mut after: Moment,
    ) -> Result<Rehearsal> {
        let conflicts = stage.git.status().await?.conflicts;
        let mut files = stage.git.touched(&stage.files).await?;
        let submodules = self.moved_submodules(&stage.git, before, &mut after, &mut files);
        let submodules = submodules.await?;
        let (before, after) = stage.git.pictures(before, &after).await?;
        // Kept until here: the commits are read from the copy.
        drop(stage.folder);
        Ok(Rehearsal {
            before,
            after,
            conflicts: conflicts.into_iter().map(|one| one.path).collect(),
            submodules,
            ..Rehearsal::default()
        }
        .with_files(&files))
    }

    /// Submodules that the project notes at another commit afterwards. The copy
    /// has only empty folders for them, while the real ones stay at the commit
    /// that is open now, so what it says about them is put right.
    async fn moved_submodules(
        &self,
        copy: &Git,
        before: &Moment,
        after: &mut Moment,
        files: &mut Vec<Touched>,
    ) -> Result<Vec<Step>> {
        if !self.declares_submodules() && !copy.declares_submodules() {
            return Ok(Vec::new());
        }
        let (old, new) = (
            self.noted_submodules().await?,
            copy.noted_submodules().await?,
        );
        let known = |path: &str| old.iter().chain(&new).any(|one| one.path == path);
        files.retain(|file| !known(&file.path));
        for one in &new {
            if self.submodule_home("", &one.path).await? != Home::Open {
                continue;
            }
            let open = Git::new(self.path().join(&one.path)).head().await;
            // Work inside of it is still there, too.
            let was = before.unstaged.iter().find(|file| file.path == one.path);
            let stays = was.filter(|_| old.contains(one)).cloned();
            let differs = (open != one.commit).then(|| Touched {
                kind: 'M',
                path: one.path.clone(),
            });
            after.unstaged.extend(stays.or(differs));
        }
        Ok(steps_between(&old, &new))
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
