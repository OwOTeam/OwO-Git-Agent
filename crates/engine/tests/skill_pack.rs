//! The skill that comes with the program, in a temporary home folder.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::TestRepo;
use owo_git_domain::skill_pack::CopyState;
use owo_git_engine::skills::{PackOrder, PackPlace};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;
use tempfile::TempDir;

const NAME: &str = "work-with-owo-git-agent";
const CLAUDE: &str = ".claude/skills";
const COMMON: &str = ".agents/skills";

struct World {
    folder: TempDir,
    repo: TestRepo,
    workspace: Workspace,
    project: String,
}

impl World {
    /// With these agents on the computer.
    async fn new(agents: &[&str]) -> Self {
        let folder = tempfile::tempdir().unwrap();
        for sign in agents {
            std::fs::create_dir_all(folder.path().join("user").join(sign)).unwrap();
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

    fn user(&self, folder: &str) -> PathBuf {
        self.folder.path().join("user").join(folder).join(NAME)
    }

    fn here(&self, folder: &str) -> PathBuf {
        self.repo.path.join(folder).join(NAME)
    }

    async fn install(&self, here: bool, folders: &[&str]) {
        let project = here.then_some(self.project.as_str());
        let done = self
            .workspace
            .install_skill_pack(project, order(folders, false));
        assert!(done.await.unwrap().kept.is_empty());
    }

    async fn places(&self, here: bool) -> Vec<PackPlace> {
        let pack = self
            .workspace
            .skill_pack(Some(&self.project))
            .await
            .unwrap();
        if here { pack.project } else { pack.user }
    }

    async fn state(&self, folder: &str) -> CopyState {
        let places = self.places(true).await;
        let mut places = places.iter();
        places.find(|place| place.folder == folder).unwrap().state
    }

    async fn asks(&self) -> bool {
        self.workspace
            .check_skill_pack(&self.project)
            .await
            .unwrap()
            .ask
    }
}

fn order(folders: &[&str], replace: bool) -> PackOrder {
    PackOrder {
        folders: folders.iter().map(|&folder| folder.to_owned()).collect(),
        replace,
    }
}

fn main_file(copy: &Path) -> String {
    std::fs::read_to_string(copy.join("SKILL.md")).unwrap()
}

/// Turns a copy into one that an older version of the program has written.
fn age(copy: &Path) {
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

#[tokio::test]
async fn agents_that_read_the_same_folder_share_one_copy() {
    let world = World::new(&[".claude", ".codex", ".cursor", ".gemini"]).await;
    let places = world.places(true).await;
    let found: Vec<_> = places
        .iter()
        .map(|place| (place.folder, place.agents.clone(), place.state))
        .collect();
    let others = vec!["Codex", "Gemini CLI", "Cursor"];
    assert_eq!(
        found,
        [
            (CLAUDE, vec!["Claude Code"], CopyState::Missing),
            (COMMON, others, CopyState::Missing)
        ]
    );

    world.install(true, &[CLAUDE, COMMON]).await;
    for folder in [CLAUDE, COMMON] {
        assert_eq!(world.state(folder).await, CopyState::Current);
        assert!(world.here(folder).join("references/board.md").is_file());
        assert!(!main_file(&world.here(folder)).contains("checksum: none"));
    }
    // The page with all skills shows it like any other.
    let list = world.workspace.skills(Some(&world.project)).await.unwrap();
    let mut skills = list.skills.iter();
    let skill = skills.find(|skill| skill.folder == NAME).unwrap();
    assert_eq!(skill.info.author.as_deref(), Some("OwOTeam"));
    assert_eq!(
        skill.info.version.as_deref(),
        Some(env!("CARGO_PKG_VERSION"))
    );
}

#[tokio::test]
async fn asks_once_for_each_project() {
    let world = World::new(&[".claude"]).await;
    assert!(world.asks().await);
    // Closing the question is no answer.
    assert!(world.asks().await);

    let mut entry = world.workspace.repo(&world.project).unwrap();
    entry.skill_pack = Some(false);
    world.workspace.update(entry.clone()).unwrap();
    assert!(!world.asks().await);

    entry.skill_pack = None;
    world.workspace.update(entry).unwrap();
    world.install(false, &[CLAUDE]).await;
    assert!(!world.asks().await, "it is there for all projects");
    let folders = vec![CLAUDE.to_owned()];
    world
        .workspace
        .remove_skill_pack(None, folders)
        .await
        .unwrap();
    assert!(world.asks().await);

    let mut settings = world.workspace.settings();
    settings.offer_skill_pack = false;
    world.workspace.save_settings(settings).unwrap();
    assert!(!world.asks().await);

    // Without an agent there is nobody to ask for.
    assert!(!World::new(&[]).await.asks().await);
}

#[tokio::test]
async fn copies_follow_the_version_of_the_program() {
    let world = World::new(&[".claude"]).await;
    world.install(true, &[CLAUDE]).await;
    world.install(false, &[CLAUDE]).await;
    age(&world.here(CLAUDE));
    age(&world.user(CLAUDE));
    assert_eq!(world.state(CLAUDE).await, CopyState::Older);

    let check = world.workspace.check_skill_pack(&world.project);
    let check = check.await.unwrap();
    assert_eq!((check.updated_user, check.updated_project), (true, true));
    assert_eq!(world.state(CLAUDE).await, CopyState::Current);
    assert!(!main_file(&world.here(CLAUDE)).contains("An old line."));
    assert!(world.here(CLAUDE).join("references/git.md").is_file());
    let check = world.workspace.check_skill_pack(&world.project);
    let check = check.await.unwrap();
    assert_eq!((check.updated_user, check.updated_project), (false, false));
}

#[tokio::test]
async fn a_copy_of_somebody_else_is_left_alone() {
    let world = World::new(&[".claude"]).await;
    world.install(true, &[CLAUDE]).await;
    age(&world.here(CLAUDE));
    // As if the project had been cloned with it.
    let mut entry = world.workspace.repo(&world.project).unwrap();
    entry.skill_pack = None;
    world.workspace.update(entry).unwrap();
    let check = world.workspace.check_skill_pack(&world.project);
    let check = check.await.unwrap();
    assert!(!check.ask && !check.updated_project);
    assert_eq!(world.state(CLAUDE).await, CopyState::Older);
    // Whoever asks for it gets the new one.
    world.install(true, &[CLAUDE]).await;
    assert_eq!(world.state(CLAUDE).await, CopyState::Current);
}

#[tokio::test]
async fn waits_until_a_merge_is_finished() {
    let world = World::new(&[".claude"]).await;
    world.install(true, &[CLAUDE]).await;
    age(&world.here(CLAUDE));
    let head = world.repo.git(&["rev-parse", "HEAD"]);
    let mark = world.repo.path.join(".git/MERGE_HEAD");
    std::fs::write(&mark, format!("{}\n", head.trim())).unwrap();
    let check = world.workspace.check_skill_pack(&world.project);
    assert!(!check.await.unwrap().updated_project);
    std::fs::remove_file(mark).unwrap();
    let check = world.workspace.check_skill_pack(&world.project);
    assert!(check.await.unwrap().updated_project);
}

#[tokio::test]
async fn what_the_user_wrote_is_never_lost() {
    let world = World::new(&[".claude"]).await;
    world.install(true, &[CLAUDE]).await;
    age(&world.here(CLAUDE));
    let own = main_file(&world.here(CLAUDE)) + "My own rule.\n";
    std::fs::write(world.here(CLAUDE).join("SKILL.md"), &own).unwrap();
    assert_eq!(world.state(CLAUDE).await, CopyState::Edited);

    let check = world.workspace.check_skill_pack(&world.project);
    assert!(!check.await.unwrap().updated_project);
    let project = Some(world.project.as_str());
    let refused = world
        .workspace
        .install_skill_pack(project, order(&[CLAUDE], false));
    assert_eq!(refused.await.unwrap_err().code, "skill_exists");
    assert_eq!(main_file(&world.here(CLAUDE)), own);

    let done = world
        .workspace
        .install_skill_pack(project, order(&[CLAUDE], true));
    let kept = done.await.unwrap().kept;
    assert_eq!(main_file(Path::new(&kept[0])), own);
    assert_eq!(world.state(CLAUDE).await, CopyState::Current);

    std::fs::write(world.here(CLAUDE).join("SKILL.md"), &own).unwrap();
    let removed = world
        .workspace
        .remove_skill_pack(project, vec![CLAUDE.to_owned()]);
    let kept = removed.await.unwrap().kept;
    assert_eq!(main_file(Path::new(&kept[0])), own);
    assert_eq!(world.state(CLAUDE).await, CopyState::Missing);
}

#[tokio::test]
async fn taking_it_away_leaves_no_trace_and_everything_else() {
    let world = World::new(&[".claude", ".codex"]).await;
    let other = world.repo.path.join(CLAUDE).join("mine/SKILL.md");
    std::fs::create_dir_all(other.parent().unwrap()).unwrap();
    std::fs::write(&other, "mine").unwrap();
    world.install(true, &[CLAUDE, COMMON]).await;
    let folders = vec![CLAUDE.to_owned(), COMMON.to_owned()];
    let done = world
        .workspace
        .remove_skill_pack(Some(&world.project), folders);
    assert!(done.await.unwrap().kept.is_empty());
    assert!(other.is_file());
    assert!(!world.here(CLAUDE).exists());
    assert!(!world.repo.path.join(".agents").exists());
    let entry = world.workspace.repo(&world.project).unwrap();
    assert_eq!(entry.skill_pack, Some(false));
}

#[tokio::test]
async fn only_folders_that_were_offered() {
    let world = World::new(&[".claude"]).await;
    for folder in ["../outside", ".git/hooks", COMMON, ""] {
        let done = world
            .workspace
            .install_skill_pack(Some(&world.project), order(&[folder], false));
        assert_eq!(done.await.unwrap_err().code, "bad_request", "{folder}");
    }
}

#[cfg(unix)]
#[tokio::test]
async fn a_link_does_not_lead_out_of_the_project() {
    use std::os::unix::fs::symlink;
    let world = World::new(&[".claude", ".codex"]).await;
    let outside = world.folder.path().join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    symlink(&outside, world.repo.path.join(".claude")).unwrap();
    let project = Some(world.project.as_str());
    let both = order(&[COMMON, CLAUDE], false);
    let refused = world.workspace.install_skill_pack(project, both);
    assert_eq!(refused.await.unwrap_err().code, "bad_path");
    assert_eq!(std::fs::read_dir(&outside).unwrap().count(), 0);
    assert!(!world.here(COMMON).exists(), "either all or none");

    // A link to another folder of the project is fine, and is one copy.
    std::fs::remove_file(world.repo.path.join(".claude")).unwrap();
    symlink(".agents", world.repo.path.join(".claude")).unwrap();
    world.install(true, &[COMMON]).await;
    assert_eq!(world.state(CLAUDE).await, CopyState::Current);

    // Somebody works on the skill itself and linked it. Only the link goes.
    let linked = world.user(CLAUDE);
    std::fs::create_dir_all(linked.parent().unwrap()).unwrap();
    symlink(world.here(COMMON), &linked).unwrap();
    age(&world.here(COMMON));
    let places = world.places(false).await;
    assert_eq!(places[0].state, CopyState::Edited);
    let removed = world
        .workspace
        .remove_skill_pack(None, vec![CLAUDE.to_owned()]);
    removed.await.unwrap();
    assert!(!linked.exists() && world.here(COMMON).join("SKILL.md").is_file());
}
