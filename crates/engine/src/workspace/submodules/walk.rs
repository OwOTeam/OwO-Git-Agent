//! What lies between two commits of a submodule. The project only notes the
//! commits themselves, which tells nobody anything.

use owo_git_domain::history::Commit;
use owo_git_domain::submodule::Standing;
use serde::{Deserialize, Serialize};

use crate::error::Result;
use crate::git::{Git, Home, check_revision};
use crate::workspace::Workspace;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Way {
    pub path: String,
    pub from: String,
    pub to: String,
    /// The task whose folder is meant.
    #[serde(default)]
    pub task: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Walk {
    /// Where the second commit is, seen from the first one. `Unknown` if one of
    /// them is not on this computer.
    pub standing: Standing,
    /// The newest commits that came along.
    pub more: Vec<Commit>,
    /// The newest ones that are not part of it any more.
    pub gone: Vec<Commit>,
}

impl Workspace {
    /// Contacts nobody.
    pub async fn submodule_walk(&self, id: &str, way: &Way) -> Result<Walk> {
        check_revision(&way.from)?;
        check_revision(&way.to)?;
        let mut places = Vec::new();
        if let Some(task) = &way.task {
            places.extend(self.task_tree(id, task)?.map(Git::new));
        }
        places.push(self.git(id)?);
        // A further folder often has no submodules, but the main one does.
        places.push(Git::new(self.project(id)?.path));
        for place in places {
            if place.submodule_home("", &way.path).await? != Home::Open {
                continue;
            }
            let own = Git::new(place.path().join(&way.path));
            let standing = own.standing(&way.from, &way.to).await?;
            if standing != Standing::Unknown {
                let (more, gone) = own.between(&way.from, &way.to).await?;
                return Ok(Walk {
                    standing,
                    more,
                    gone,
                });
            }
        }
        Ok(Walk {
            standing: Standing::Unknown,
            more: Vec::new(),
            gone: Vec::new(),
        })
    }
}
