//! A project with room for further folders next to it.

use std::path::{Path, PathBuf};

use owo_git_domain::model::RepoEntry;
use owo_git_engine::git::Start;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{NewTree, TreeView, Workspace};

use super::TestRepo;

pub struct World {
    pub repo: TestRepo,
    pub workspace: Workspace,
    pub id: String,
    pub home: tempfile::TempDir,
}

pub async fn world() -> World {
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let repo = TestRepo::new();
    let id = workspace.add(&repo.path).await.unwrap().id;
    World {
        repo,
        workspace,
        id,
        home,
    }
}

pub fn new_branch(name: &str) -> Start {
    Start::New {
        name: name.to_owned(),
        start: None,
    }
}

impl World {
    /// With spaces and letters beyond ASCII, as folders have them.
    pub fn beside(&self, name: &str) -> PathBuf {
        self.repo.path.with_file_name(format!("{name} 副本 é"))
    }

    pub async fn try_add(&self, folder: &Path, start: Start) -> Result<RepoEntry, &'static str> {
        let folder = folder.display().to_string();
        let new = NewTree { folder, start };
        let made = self.workspace.add_tree(&self.id, &new).await;
        made.map_err(|error| error.code)
    }

    pub async fn add(&self, name: &str, start: Start) -> RepoEntry {
        self.try_add(&self.beside(name), start).await.unwrap()
    }

    pub async fn tree(&self, id: &str) -> Option<TreeView> {
        let all = self.workspace.trees(&self.id).await.unwrap();
        all.into_iter().find(|tree| tree.id == id)
    }

    pub async fn refusal(&self, tree: &str) -> &'static str {
        let look = self.workspace.before_removing(&self.id, tree).await;
        let done = self.workspace.remove_tree(&self.id, tree, None).await;
        let code = done.unwrap_err().code;
        assert_eq!(look.unwrap_err().code, code);
        code
    }
}
