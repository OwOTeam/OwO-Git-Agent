//! A project and agents, for tests of the skill that comes with the program.

use std::path::{Path, PathBuf};

use owo_git_domain::skill_pack::CopyState;
use owo_git_engine::skills::{PackOrder, PackPlace};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use tempfile::TempDir;

use super::TestRepo;

pub const NAME: &str = "work-with-owo-git-agent";
pub const CLAUDE: &str = ".claude/skills";
pub const COMMON: &str = ".agents/skills";

pub struct World {
    pub folder: TempDir,
    pub repo: TestRepo,
    pub workspace: Workspace,
    pub project: String,
}

impl World {
    /// With these agents on the computer.
    pub async fn new(agents: &[&str]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        for sign in agents {
            let path = folder.path().join("user").join(sign);
            if sign.ends_with(".json") {
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, "{}").unwrap();
            } else {
                std::fs::create_dir_all(path).unwrap();
            }
        }
        let repo = TestRepo::new();
        let workspace = Workspace::open(Home::isolated_in(folder.path())).unwrap();
        let project = workspace.add(&repo.path).await.unwrap().id;
        World {
            folder,
            repo,
            workspace,
            project,
        }
    }

    pub fn user(&self, folder: &str) -> PathBuf {
        self.folder.path().join("user").join(folder).join(NAME)
    }

    pub fn here(&self, folder: &str) -> PathBuf {
        self.repo.path.join(folder).join(NAME)
    }

    pub async fn install(&self, here: bool, folders: &[&str]) {
        let project = here.then_some(self.project.as_str());
        let done = self
            .workspace
            .install_skill_pack(project, order(folders, false));
        assert!(done.await.unwrap().kept.is_empty());
    }

    pub async fn places(&self, here: bool) -> Vec<PackPlace> {
        let pack = self
            .workspace
            .skill_pack(Some(&self.project))
            .await
            .unwrap();
        if here { pack.project } else { pack.user }
    }

    pub async fn state(&self, folder: &str) -> CopyState {
        let places = self.places(true).await;
        let mut places = places.iter();
        places.find(|place| place.folder == folder).unwrap().state
    }

    /// What the program itself has, and all links lead to.
    pub fn source(&self) -> PathBuf {
        self.folder.path().join("skills").join(NAME)
    }

    /// As in a project that somebody prepared who committed the files.
    pub async fn install_copy(&self, folder: &str) {
        self.install(true, &[folder]).await;
        let place = self.here(folder);
        // Windows has links of two kinds.
        std::fs::remove_file(&place)
            .or_else(|_| std::fs::remove_dir(&place))
            .unwrap();
        std::fs::create_dir_all(place.join("references")).unwrap();
        for name in [
            "SKILL.md",
            "references/board.md",
            "references/git.md",
            "references/quota.md",
        ] {
            std::fs::copy(self.source().join(name), place.join(name)).unwrap();
        }
    }

    pub async fn updated(&self) -> bool {
        let check = self.workspace.check_skill_pack(&self.project);
        check.await.unwrap().updated
    }

    pub async fn asks(&self) -> bool {
        self.workspace
            .check_skill_pack(&self.project)
            .await
            .unwrap()
            .ask
    }
}

pub fn order(folders: &[&str], replace: bool) -> PackOrder {
    PackOrder {
        folders: folders.iter().map(|&folder| folder.to_owned()).collect(),
        replace,
    }
}

pub fn main_file(copy: &Path) -> String {
    std::fs::read_to_string(copy.join("SKILL.md")).unwrap()
}

/// Turns a copy into one that an older version of the program has written.
pub fn age(copy: &Path) {
    use owo_git_domain::skill_pack::{PackFile, seal};
    let text = main_file(copy);
    let version = text
        .lines()
        .find(|line| line.trim().starts_with("version:"))
        .unwrap();
    let text = text.replace(version, "  version: \"0.0.1\"") + "An old line.\n";
    let file = PackFile {
        path: "SKILL.md".into(),
        text,
    };
    std::fs::remove_dir_all(copy.join("references")).unwrap();
    std::fs::write(copy.join("SKILL.md"), &seal(&[file])[0].text).unwrap();
}
