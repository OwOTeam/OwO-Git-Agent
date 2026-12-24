//! Who worked on a project. Counting a long history takes seconds, so the
//! answer is kept until there is a new commit.

use owo_git_domain::contributors::Contributors;

use super::{Workspace, lock};
use crate::error::Result;

/// The commit that was counted up to, and what came out.
pub(super) type Counted = (String, Contributors);

impl Workspace {
    pub async fn contributors(&self, id: &str) -> Result<Contributors> {
        let git = self.git(id)?;
        let Some(head) = git.status().await?.head else {
            return Ok(Contributors::default());
        };
        if let Some((counted, people)) = lock(&self.people).get(id)
            && *counted == head
        {
            return Ok(people.clone());
        }
        let people = git.contributors().await?;
        lock(&self.people).insert(id.to_owned(), (head, people.clone()));
        Ok(people)
    }
}
