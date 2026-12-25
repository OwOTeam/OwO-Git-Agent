//! Folders without Git become projects. All of them are temporary.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::TestRepo;
use owo_git_domain::takeover::Reason;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::Workspace;

struct World {
    folder: PathBuf,
    workspace: Workspace,
    _temporary: tempfile::TempDir,
}

/// With spaces and letters beyond ASCII, as folders have them.
fn world() -> World {
    let temporary = tempfile::tempdir().unwrap();
    let base = temporary.path().canonicalize().unwrap();
    let base = match base.to_str().and_then(|text| text.strip_prefix(r"\\?\")) {
        Some(plain) => plain.into(),
        None => base,
    };
    let folder = base.join("我的 项目 é");
    std::fs::create_dir(&folder).unwrap();
    let workspace = Workspace::open(Home::isolated_in(base.join("home"))).unwrap();
    World {
        folder,
        workspace,
        _temporary: temporary,
    }
}

impl World {
    fn write(&self, file: &str, text: &str) {
        let file = self.folder.join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, text).unwrap();
    }

    /// The code and what is in the way.
    async fn obstacle(&self, folder: &Path) -> Option<(&'static str, Vec<String>)> {
        let outlook = self.workspace.look_at_folder(folder).await.unwrap();
        let obstacle = outlook.obstacle?;
        Some((obstacle.code, obstacle.repositories))
    }
}

fn git(folder: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(args)
        .current_dir(folder)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    assert!(output.status.success(), "git {args:?}: {output:?}");
    text
}

/// Everything in a folder except for the storage of Git.
fn listing(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut waiting = vec![folder.to_owned()];
    while let Some(folder) = waiting.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            if path.file_name().unwrap() == ".git" {
                continue;
            } else if path.is_dir() {
                waiting.push(path);
            } else {
                let content = std::fs::read(&path).unwrap();
                found.push((path.display().to_string(), content));
            }
        }
    }
    found.sort();
    found
}

#[tokio::test]
async fn only_adds_the_storage_of_git() {
    let world = world();
    world.write("说明.txt", "1\n");
    world.write("a b/c.txt", "2\n");
    let before = listing(&world.folder);

    let outlook = world.workspace.look_at_folder(&world.folder).await.unwrap();
    assert_eq!(outlook.path, world.folder.display().to_string());
    assert_eq!(outlook.obstacle, None);
    assert!(!outlook.branch.is_empty());
    assert!(!world.folder.join(".git").exists(), "looking is harmless");

    let project = world
        .workspace
        .take_over(&world.folder, "trunk/一")
        .await
        .unwrap();
    assert_eq!(project.path, outlook.path);
    assert_eq!(world.workspace.repos().len(), 1);
    assert_eq!(listing(&world.folder), before);
    let status = world
        .workspace
        .git(&project.id)
        .unwrap()
        .status()
        .await
        .unwrap();
    assert_eq!(status.branch.as_deref(), Some("trunk/一"));
    assert_eq!((status.head, status.staged.len()), (None, 0));
    assert_eq!(status.unstaged.len(), 2);

    // Without the folder, everything is as it was before.
    std::fs::remove_dir_all(world.folder.join(".git")).unwrap();
    assert_eq!(world.obstacle(&world.folder).await, None);
    let again = world.workspace.take_over(&world.folder, "main").await;
    assert_eq!(again.unwrap().id, project.id);
    assert_eq!(world.workspace.repos().len(), 1);
}

#[tokio::test]
async fn takes_the_name_of_the_branch_from_git() {
    let world = world();
    let outlook = world.workspace.look_at_folder(&world.folder).await.unwrap();
    let own = Command::new("git")
        .args(["config", "--get", "init.defaultBranch"])
        .current_dir(&world.folder)
        .output()
        .unwrap();
    let own = String::from_utf8_lossy(&own.stdout).trim().to_owned();
    let expected = if own.is_empty() { "main" } else { &own };
    assert_eq!(outlook.branch, expected);
}

#[tokio::test]
async fn a_bad_name_leaves_nothing_behind() {
    let world = world();
    for name in ["", "a b", "-x", "a..b", "x.lock", "@{-1}"] {
        let result = world.workspace.take_over(&world.folder, name).await;
        assert_eq!(result.unwrap_err().code, "git_bad_name", "{name}");
    }
    assert!(!world.folder.join(".git").exists());
    assert!(world.workspace.repos().is_empty());
}

#[tokio::test]
async fn says_why_a_folder_is_left_alone() {
    let world = world();
    let path = |folder: &Path| folder.display().to_string();

    let known = world.folder.join("known");
    std::fs::create_dir(&known).unwrap();
    git(&known, &["init", "-q"]);
    let inside = known.join("a/b");
    std::fs::create_dir_all(&inside).unwrap();
    let bare = world.folder.join("bare.git");
    git(&world.folder, &["init", "-q", "--bare", "bare.git"]);
    let broken = world.folder.join("broken");
    std::fs::create_dir(&broken).unwrap();
    std::fs::write(broken.join(".git"), "gitdir: /nowhere/at/all\n").unwrap();

    let expected = [
        (known.clone(), "takeover_known", vec![path(&known)]),
        (inside.clone(), "takeover_inside", vec![path(&known)]),
        (known.join(".git"), "takeover_git_folder", vec![]),
        (bare, "takeover_git_folder", vec![]),
        (broken.clone(), "takeover_broken", vec![]),
        (
            world.folder.clone(),
            "takeover_contains",
            vec![path(&broken), path(&known)],
        ),
        (
            world.folder.ancestors().last().unwrap().to_owned(),
            "takeover_too_wide",
            vec![],
        ),
    ];
    for (folder, code, repositories) in expected {
        let found = world.obstacle(&folder).await;
        assert_eq!(found, Some((code, repositories)), "{folder:?}");
        let refused = world.workspace.take_over(&folder, "main").await;
        assert_eq!(refused.unwrap_err().code, code);
    }
    assert!(!world.folder.join(".git").exists() && !inside.join(".git").exists());
    assert!(world.workspace.repos().is_empty());

    let missing = world
        .workspace
        .look_at_folder(&world.folder.join("no"))
        .await;
    assert_eq!(missing.unwrap_err().code, "folder_missing");
    let relative = world.workspace.look_at_folder(Path::new("src")).await;
    assert_eq!(relative.unwrap_err().code, "folder_missing");
}

/// Many people keep their settings in a repository around everything else.
#[tokio::test]
async fn a_folder_that_the_outer_repository_ignores_is_free() {
    let world = world();
    git(&world.folder, &["init", "-q"]);
    world.write(".gitignore", "/projects/\n");
    let free = world.folder.join("projects/new one");
    let taken = world.folder.join("settings");
    std::fs::create_dir_all(&free).unwrap();
    std::fs::create_dir_all(&taken).unwrap();
    assert_eq!(world.obstacle(&free).await, None);
    assert_eq!(world.obstacle(&taken).await.unwrap().0, "takeover_inside");
    let project = world.workspace.take_over(&free, "main").await.unwrap();
    assert_eq!(project.path, free.display().to_string());
}

#[cfg(unix)]
#[tokio::test]
async fn a_folder_without_the_right_to_write() {
    use std::os::unix::fs::PermissionsExt;
    let world = world();
    let allow = |mode| {
        let rights = std::fs::Permissions::from_mode(mode);
        std::fs::set_permissions(&world.folder, rights).unwrap();
    };
    allow(0o555);
    // Nothing stops an administrator.
    let refused = std::fs::write(world.folder.join("x"), "").is_err();
    let found = world.obstacle(&world.folder).await;
    let result = world.workspace.take_over(&world.folder, "main").await;
    allow(0o755);
    if refused {
        assert_eq!(found, Some(("takeover_read_only", vec![])));
        assert_eq!(result.unwrap_err().code, "takeover_read_only");
        assert!(listing(&world.folder).is_empty());
    }
}

#[cfg(unix)]
#[tokio::test]
async fn follows_a_link_to_the_real_folder() {
    let world = world();
    let link = world.folder.with_file_name("link");
    std::os::unix::fs::symlink(&world.folder, &link).unwrap();
    let project = world.workspace.take_over(&link, "main").await.unwrap();
    assert_eq!(project.path, world.folder.display().to_string());
}

#[tokio::test]
async fn prepares_the_first_commit() {
    let repo = TestRepo::empty();
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    repo.write(".gitignore", "*.log\n");
    repo.write("网页/package.json", "{}\n");
    repo.write("网页/node_modules/a/index.js", "12345");
    repo.write("网页/dist/app.js", "1");
    repo.write("old.log", "1\n");
    repo.write(".env", "A=1\n");
    let other = repo.path.join("other");
    std::fs::create_dir(&other).unwrap();
    git(&other, &["init", "-q"]);
    std::fs::write(other.join("x"), "x").unwrap();

    let found = workspace.prepare_commit(&id).await.unwrap();
    assert_eq!(found.rules, "*.log\n");
    assert_eq!(found.files, 5);
    assert_eq!(found.repositories, ["other/"]);
    let suggested: Vec<_> = found
        .suggestions
        .iter()
        .map(|found| (found.reason, found.name.as_str(), found.rules[0].as_str()))
        .collect();
    assert_eq!(
        suggested,
        [
            (Reason::Dependencies, "node_modules/", "node_modules/"),
            (Reason::Output, "dist/", "/网页/dist/"),
            (Reason::Private, ".env", ".env"),
        ]
    );
    assert_eq!(
        (found.suggestions[0].files, found.suggestions[0].size),
        (1, 5)
    );

    // The rules do what they promise.
    let rules: String = found
        .suggestions
        .iter()
        .flat_map(|found| found.rules.iter().map(|rule| format!("{rule}\n")))
        .collect();
    repo.write(".gitignore", &format!("*.log\n{rules}"));
    // A sign that is staged already still counts.
    repo.git(&["add", "网页/package.json"]);
    let left = workspace.prepare_commit(&id).await.unwrap();
    assert_eq!((left.files, left.suggestions.len()), (2, 0));
}
