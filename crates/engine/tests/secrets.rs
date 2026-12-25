//! Secrets are found before a commit and before a push.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::secrets::{Kind, Level};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Before, Mark, Screening, WikiPlace, Workspace};

/// Put together here, so that no other scanner stops at this file.
fn token() -> String {
    format!("ghp_{}", "q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1aQe")
}

struct Setup {
    repo: TestRepo,
    workspace: Workspace,
    id: String,
    folder: std::path::PathBuf,
}

async fn setup() -> Setup {
    let repo = TestRepo::new();
    let folder = repo.path.with_file_name("owo-home");
    let workspace = Workspace::open(Home::isolated_in(&folder)).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    Setup {
        repo,
        workspace,
        id,
        folder,
    }
}

impl Setup {
    async fn look(&self, before: Before) -> Screening {
        self.workspace
            .look_for_secrets(&self.id, &before)
            .await
            .unwrap()
    }
}

fn places(screening: &Screening) -> Vec<(&str, Option<usize>, Kind)> {
    let findings = screening.findings.iter();
    findings
        .map(|one| (one.path.as_str(), one.line, one.kind))
        .collect()
}

#[tokio::test]
async fn a_commit_with_a_secret_needs_a_yes() {
    let at = setup().await;
    at.repo.write("config.yaml", "name: a\npassword: hunter2\n");
    at.repo.write("main.py", &format!("KEY = '{}'\n", token()));
    at.repo.write(".env", "A=1\n");
    assert_eq!(at.look(Before::Commit).await, Screening::default());
    at.repo.git(&["add", "--all"]);

    let seen = at.look(Before::Commit).await;
    // The ones that are certain come first.
    assert_eq!(
        places(&seen),
        [
            (".env", None, Kind::File),
            ("main.py", Some(1), Kind::Key),
            ("config.yaml", Some(2), Kind::Password),
        ]
    );
    assert_eq!(seen.findings[1].service, Some("GitHub"));
    assert_eq!(seen.findings[1].hint, "ghp_…");
    assert_eq!(seen.findings[2].hint, "•••");
    let text = serde_json::to_string(&seen).unwrap();
    assert!(!text.contains("hunter2") && !text.contains(&token()));

    let some = [seen.findings[0].id.clone()];
    let refused = at.workspace.commit(&at.id, "x", false, &some).await;
    assert_eq!(refused.unwrap_err().code, "secrets_found");
    let all: Vec<String> = seen.findings.iter().map(|one| one.id.clone()).collect();
    let done = at.workspace.commit(&at.id, "x", false, &all).await;
    done.unwrap();

    // What is there already is not reported again, but a new line is.
    at.repo.write(
        "config.yaml",
        "name: b\npassword: hunter2\npin_token: hunter3\n",
    );
    at.repo.git(&["add", "--all"]);
    let seen = at.look(Before::Commit).await;
    assert_eq!(places(&seen), [("config.yaml", Some(3), Kind::Password)]);
    // Replacing the last commit brings back everything that is in it.
    assert_eq!(at.look(Before::Amend).await.findings.len(), 4);
}

#[tokio::test]
async fn remembers_what_is_not_a_secret() {
    let at = setup().await;
    at.repo.write("a.ini", "password = hunter2\n");
    at.repo.write("b.ini", "password = hunter2\n");
    at.repo.git(&["add", "--all"]);
    let seen = at.look(Before::Commit).await;
    assert_eq!(seen.findings.len(), 2);
    let first = &seen.findings[0];
    let mark = Mark {
        id: first.id.clone(),
        path: first.path.clone(),
        kind: first.kind,
        at: String::new(),
    };
    at.workspace
        .mark_not_secret(&at.id, vec![mark])
        .await
        .unwrap();
    // Only in this file: elsewhere the same password can be a real one.
    assert_eq!(
        places(&at.look(Before::Commit).await),
        [("b.ini", Some(1), Kind::Password)]
    );
    // It is also known after a new start.
    let again = Workspace::open(Home::isolated_in(&at.folder)).unwrap();
    let marks = again.not_secret(&at.id).unwrap();
    assert_eq!(marks.len(), 1);
    let ids = [first.id.clone()];
    again.mark_secret_again(&at.id, &ids).await.unwrap();
    assert_eq!(at.look(Before::Commit).await.findings.len(), 2);
}

#[tokio::test]
async fn looks_at_every_commit_that_is_pushed() {
    let at = setup().await;
    at.repo.with_remote();
    // Committed elsewhere, and taken out again: it is still in the history.
    at.repo.write("x.py", &format!("a = '{}'\n", token()));
    at.repo.git(&["add", "--all"]);
    at.repo.git(&["commit", "--quiet", "-m", "one"]);
    let commit = at.repo.git(&["rev-parse", "HEAD"]);
    at.repo.git(&["rm", "--quiet", "x.py"]);
    at.repo.git(&["commit", "--quiet", "-m", "two"]);
    at.repo.git(&["update-ref", "refs/tags/v1", commit.trim()]);

    let seen = at.look(Before::Push).await;
    assert_eq!(places(&seen), [("x.py", Some(1), Kind::Key)]);
    assert_eq!(seen.findings[0].level, Level::Stop);
    assert_eq!(seen.findings[0].commit.as_deref(), Some(commit.trim()));
    let names = vec!["v1".to_owned()];
    let tags = at.look(Before::PushTags {
        names: names.clone(),
        remote: None,
    });
    assert_eq!(tags.await.findings, seen.findings);

    let mode = owo_git_engine::git::PushMode::Normal;
    let refused = at
        .workspace
        .push(&at.id, mode, &[], None)
        .await
        .unwrap_err();
    assert_eq!(refused.code, "secrets_found");
    let refused = at
        .workspace
        .push_tags(&at.id, &names, None, true, &[], None)
        .await;
    assert_eq!(refused.unwrap_err().code, "secrets_found");
    let accepted = [seen.findings[0].id.clone()];
    at.workspace
        .push(&at.id, mode, &accepted, None)
        .await
        .unwrap();
    assert_eq!(at.look(Before::Push).await, Screening::default());
}

#[tokio::test]
async fn a_page_with_a_secret_is_seen_before_anything_is_staged() {
    let at = setup().await;
    at.repo
        .write("wiki/Home.md", &format!("Use {} to sign in.\n", token()));
    at.repo.write("other.yaml", "password: hunter2\n");
    let place = WikiPlace::Project;
    let seen = at.look(Before::CommitWiki { place }).await;
    assert_eq!(places(&seen), [("wiki/Home.md", Some(1), Kind::Key)]);
    let refused = at
        .workspace
        .commit_wiki(&at.id, place, "x", &[], None)
        .await;
    assert_eq!(refused.unwrap_err().code, "secrets_found");
    assert_eq!(at.repo.git(&["diff", "--cached", "--name-only"]), "");
    let accepted = [seen.findings[0].id.clone()];
    let done = at
        .workspace
        .commit_wiki(&at.id, place, "x", &accepted, None);
    done.await.unwrap();
}

#[tokio::test]
async fn says_so_if_it_could_not_check() {
    let at = setup().await;
    std::fs::rename(at.repo.path.join(".git"), at.repo.path.join("gone")).unwrap();
    let seen = at.look(Before::Commit).await;
    assert!(seen.failed && seen.findings.is_empty());
}

#[cfg(unix)]
#[tokio::test]
async fn the_hook_stops_commits_from_a_terminal() {
    use owo_git_engine::git::{Git, HookState};
    use std::os::unix::fs::PermissionsExt;
    let repo = TestRepo::new();
    repo.git(&["config", "--unset", "core.hooksPath"]);
    let git = Git::new(&repo.path);
    let off = git.hook().await.unwrap();
    assert_eq!(off.state, HookState::Off);
    // Stands in for this program: it only writes down that it was asked.
    let program = repo.path.with_file_name("it's here");
    let asked = repo.path.with_file_name("asked");
    let text = format!("#!/bin/sh\necho \"$1\" > '{}'\nexit 1\n", asked.display());
    std::fs::write(&program, text).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    let on = git.set_hook(Some(&program)).await.unwrap();
    assert_eq!((on.state, &on.path), (HookState::On, &off.path));

    repo.write("a.txt", "1\n");
    repo.git(&["add", "--all"]);
    let commit = |name: &str| {
        let mut command = std::process::Command::new("git");
        command
            .current_dir(&repo.path)
            .env_remove("OWO_GIT_AGENT_CHECKED");
        command
            .args(["commit", "--quiet", "-m", name])
            .output()
            .unwrap()
    };
    assert!(!commit("one").status.success());
    assert_eq!(std::fs::read_to_string(&asked).unwrap(), "check-secrets\n");
    // Commits from here were checked already and do not ask twice.
    std::fs::remove_file(&asked).unwrap();
    git.commit("two", false).await.unwrap();
    assert!(!asked.exists());
    // The program is gone: nobody is kept from working, but it is said.
    std::fs::remove_file(&program).unwrap();
    repo.write("a.txt", "2\n");
    repo.git(&["add", "--all"]);
    let done = commit("three");
    assert!(done.status.success());
    assert!(String::from_utf8_lossy(&done.stderr).contains("Nobody looked"));

    let gone = git.set_hook(None).await.unwrap();
    assert!(gone.state == HookState::Off && !off.path.exists());
    std::fs::write(&off.path, "#!/bin/sh\nexit 0\n").unwrap();
    assert_eq!(git.hook().await.unwrap().state, HookState::Taken);
    let error = git.set_hook(Some(&program)).await.unwrap_err();
    assert_eq!(error.code, "hook_taken");
    let error = git.set_hook(None).await.unwrap_err();
    assert_eq!(error.code, "hook_taken");
    assert!(off.path.exists());
    repo.git(&["config", "core.hooksPath", "elsewhere"]);
    assert_eq!(git.hook().await.unwrap().state, HookState::Elsewhere);
}

#[tokio::test]
async fn looks_at_what_git_puts_together_for_one_commit() {
    let at = setup().await;
    at.repo.write("file.txt", "a\n");
    let other = at.repo.path.with_file_name("other-index");
    std::fs::copy(at.repo.path.join(".git/index"), &other).unwrap();
    at.repo.write("a.ini", "password = hunter2\n");
    let added = std::process::Command::new("git")
        .current_dir(&at.repo.path)
        .env("GIT_INDEX_FILE", &other)
        .args(["add", "a.ini"])
        .status();
    assert!(added.unwrap().success());
    let look = |index| at.workspace.secrets_in_index(&at.repo.path, index);
    assert!(look(None).await.unwrap().is_empty());
    assert_eq!(look(Some(other.as_path())).await.unwrap().len(), 1);
}

/// What a command of an agent would bring into the history, as path and line.
#[tokio::test]
async fn looks_at_what_a_command_would_commit_or_push() {
    use owo_git_engine::git::{Git, Wish};
    let at = setup().await;
    let git = Git::new(&at.repo.path);
    at.repo.write("sub/a.ini", "x = 1\n");
    at.repo.write("b.ini", "x = 1\n");
    at.repo.commit("feat: settings");
    let look = async |folder: &str, line: &str| {
        let wish = Wish {
            args: line.split(' ').map(str::to_owned).collect(),
            folder: at.repo.path.join(folder),
            input: Vec::new(),
            editor: false,
        };
        let report = git.screen_wish(&wish).await.unwrap();
        let mut paths: Vec<String> = report.found.into_iter().map(|one| one.path).collect();
        paths.sort();
        paths.join(" ")
    };
    at.repo.write("sub/a.ini", "password = hunter2\n");
    at.repo.write("b.ini", "password = hunter3\n");
    // Nothing is staged, so only what the command names itself.
    assert_eq!(look("", "commit -m x").await, "");
    assert_eq!(look("", "commit -am x").await, "b.ini sub/a.ini");
    assert_eq!(
        look("", "commit --all --amend --no-edit").await,
        "b.ini sub/a.ini"
    );
    assert_eq!(look("", "commit -m x b.ini").await, "b.ini");
    assert_eq!(look("sub", "commit -m x -- a.ini").await, "sub/a.ini");
    assert_eq!(look("", "commit -m x -- *.ini").await, "b.ini sub/a.ini");
    assert_eq!(look("", "commit --unknown-option").await, "b.ini sub/a.ini");
    assert_eq!(look("", "add b.ini").await, "");
    at.repo.git(&["add", "b.ini"]);
    assert_eq!(look("", "commit -m a").await, "b.ini");

    at.repo.git(&["switch", "-q", "-c", "topic"]);
    at.repo.git(&["commit", "-q", "-m", "feat: b"]);
    at.repo.git(&["update-ref", "refs/tags/v1", "HEAD"]);
    at.repo.git(&["switch", "-q", "main"]);
    assert_eq!(look("", "push").await, "");
    assert_eq!(look("", "push origin main").await, "");
    assert_eq!(look("", "push origin :topic").await, "");
    for line in ["topic", "+topic:other", "v1", "--all", "--tags"] {
        assert_eq!(
            look("", &format!("push origin {line}")).await,
            "b.ini",
            "{line}"
        );
    }
}
