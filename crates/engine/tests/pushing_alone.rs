//! Pushing sends what was asked for and nothing else, whatever the settings of
//! the user say: no submodules and no tags. No preview would show them.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::TestRepo;
use owo_git_domain::pushed::Sent;
use owo_git_engine::agents::{Pushing, command};
use owo_git_engine::git::{PushMode, Wish};

/// A project with a submodule in `part`. Both have a remote, and a commit that
/// is not there yet.
struct Both {
    project: TestRepo,
    remote: PathBuf,
    part_remote: PathBuf,
    /// Has to stay until the end of the test.
    _part: TestRepo,
}

impl Both {
    fn new(setting: (&str, &str)) -> Self {
        let part = TestRepo::new();
        let part_remote = part.with_remote();
        let project = TestRepo::new();
        let address = part_remote.to_str().unwrap();
        project.git(&[
            "-c",
            "protocol.file.allow=always",
            "submodule",
            "--quiet",
            "add",
            address,
            "part",
        ]);
        for (name, value) in [
            ("user.name", "Test"),
            ("user.email", "test@example.com"),
            ("commit.gpgsign", "false"),
        ] {
            project.git(&["-C", "part", "config", name, value]);
        }
        project.commit("add the part");
        let remote = project.with_remote();
        project.write("part/file.txt", "changed\n");
        project.git(&["-C", "part", "commit", "-q", "-a", "-m", "change the part"]);
        project.commit("use the new part");
        project.git(&["config", setting.0, setting.1]);
        Both {
            project,
            remote,
            part_remote,
            _part: part,
        }
    }

    /// The names in a remote that lead to what is checked out in a folder.
    fn arrived(&self, remote: &Path, folder: &str) -> Vec<String> {
        let here = self.project.git(&["-C", folder, "rev-parse", "HEAD"]);
        let there = self.project.git(&["ls-remote", remote.to_str().unwrap()]);
        let lines = there.lines().filter_map(|line| line.split_once('\t'));
        lines
            .filter(|(commit, name)| *commit == here && *name != "HEAD")
            .map(|(_, name)| name.to_owned())
            .collect()
    }

    fn only_the_project_has(&self, name: &str) {
        assert_eq!(self.arrived(&self.remote, "."), [name]);
        assert!(self.arrived(&self.part_remote, "part").is_empty());
    }
}

/// Each of them makes Git push submodules along. With the last one, it would
/// not even push the project.
const SETTINGS: [(&str, &str); 3] = [
    ("submodule.recurse", "true"),
    ("push.recurseSubmodules", "on-demand"),
    ("push.recurseSubmodules", "only"),
];

#[tokio::test]
async fn the_program_pushes_only_the_project() {
    for setting in SETTINGS {
        let both = Both::new(setting);
        let git = both.project.engine();
        let to = git.try_push(&[]).await.unwrap();
        let sends = |sent: &Sent| sent.changes();
        assert!(to[0].refs.iter().any(sends), "{setting:?}");
        git.push(PushMode::Normal).await.unwrap();
        both.only_the_project_has("refs/heads/main");
    }
}

/// Git would look for a tag of the same name in the submodule, and give up.
#[tokio::test]
async fn a_tag_is_pushed_although_the_submodule_has_none() {
    let both = Both::new(SETTINGS[0]);
    both.project.git(&["-c", "tag.gpgsign=false", "tag", "v1"]);
    let git = both.project.engine();
    git.push_tags(&["v1".to_owned()], None, true).await.unwrap();
    both.only_the_project_has("refs/tags/v1");
}

#[tokio::test]
async fn so_does_a_command_that_a_model_proposed() {
    for setting in SETTINGS {
        let both = Both::new(setting);
        let git = both.project.engine();
        let (worked, said) = git
            .carry_out(git.path(), &["push".to_owned()])
            .await
            .unwrap();
        assert!(worked, "{said}");
        both.only_the_project_has("refs/heads/main");
    }
}

#[tokio::test]
async fn so_does_an_agent_that_may_push() {
    for setting in SETTINGS {
        let both = Both::new(setting);
        let git = both.project.engine();
        let wish = Wish {
            args: vec!["push".to_owned()],
            folder: both.project.path.clone(),
            input: Vec::new(),
            editor: false,
        };
        let shown = git.rehearse_wish(&wish).await.unwrap().unwrap();
        assert_eq!(shown.fails, None);

        let pushing = Pushing::Alone(git.submodules_on_push().await.unwrap());
        let mut push = command(Path::new("git"), &both.project.path, &pushing);
        let output = push.arg("push").output().await.unwrap();
        assert!(output.status.success(), "{output:?}");
        both.only_the_project_has("refs/heads/main");
    }
}

/// With this setting, Git refuses when a commit of a submodule is missing on
/// its remote. Somebody chose that, so it still counts.
#[tokio::test]
async fn the_check_of_the_user_still_counts() {
    let both = Both::new(("push.recurseSubmodules", "check"));
    let git = both.project.engine();
    assert!(git.push(PushMode::Normal).await.is_err());
    let (worked, _) = git
        .carry_out(git.path(), &["push".to_owned()])
        .await
        .unwrap();
    assert!(!worked);
    let pushing = Pushing::Alone(git.submodules_on_push().await.unwrap());
    let mut push = command(Path::new("git"), &both.project.path, &pushing);
    assert!(!push.arg("push").output().await.unwrap().status.success());
    assert!(both.arrived(&both.remote, ".").is_empty());

    both.project.git(&["-C", "part", "push", "-q"]);
    git.push(PushMode::Normal).await.unwrap();
    assert_eq!(both.arrived(&both.remote, "."), ["refs/heads/main"]);
}

/// Two tags with a text lead to a commit that is not on the remote yet. The
/// user wants Git to send such tags along.
fn with_tags() -> (TestRepo, PathBuf) {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    repo.write("file.txt", "changed\n");
    repo.commit("change something");
    for name in ["v1", "v2"] {
        repo.git(&["-c", "tag.gpgsign=false", "tag", "-a", "-m", name, name]);
    }
    repo.git(&["config", "push.followTags", "true"]);
    (repo, remote)
}

fn names_in(repo: &TestRepo, remote: &Path) -> Vec<String> {
    let there = repo.git(&["ls-remote", "--refs", remote.to_str().unwrap()]);
    let names = there.lines().filter_map(|line| line.split_once('\t'));
    names.map(|(_, name)| name.to_owned()).collect()
}

fn wish(repo: &TestRepo, args: &[&str]) -> Wish {
    Wish {
        args: args.iter().map(|&word| word.to_owned()).collect(),
        folder: repo.path.clone(),
        input: Vec::new(),
        editor: false,
    }
}

#[tokio::test]
async fn no_tag_goes_along_that_nobody_mentioned() {
    let (repo, remote) = with_tags();
    let git = repo.engine();
    git.push(PushMode::Normal).await.unwrap();
    assert_eq!(names_in(&repo, &remote), ["refs/heads/main"]);
    git.push_tags(&["v1".to_owned()], None, true).await.unwrap();
    let both = ["refs/heads/main", "refs/tags/v1"];
    assert_eq!(names_in(&repo, &remote), both);

    let (repo, remote) = with_tags();
    let push = repo
        .engine()
        .carry_out(&repo.path, &["push".to_owned()])
        .await
        .unwrap();
    assert!(push.0, "{}", push.1);
    assert_eq!(names_in(&repo, &remote), ["refs/heads/main"]);
}

#[tokio::test]
async fn an_agent_sends_tags_only_if_the_rehearsal_says_so() {
    let (repo, remote) = with_tags();
    let git = repo.engine();
    let shown = async |args: &[&str]| {
        let shown = git.rehearse_wish(&wish(&repo, args)).await;
        let shown = shown.unwrap().unwrap();
        assert_eq!((&shown.fails, &shown.unknown), (&None, &None), "{args:?}");
        let tags = shown.tags.iter();
        tags.map(|tag| format!("{} {}", tag.kind, tag.path))
            .collect::<Vec<_>>()
    };
    let carried_out = async |args: &[&str]| {
        let pushing = Pushing::Alone(git.submodules_on_push().await.unwrap());
        let mut push = command(Path::new("git"), &repo.path, &pushing);
        let output = push.args(args).output().await.unwrap();
        assert!(output.status.success(), "{output:?}");
        names_in(&repo, &remote)
    };
    assert!(shown(&["push"]).await.is_empty());
    assert_eq!(carried_out(&["push"]).await, ["refs/heads/main"]);

    // Whoever writes it gets it, and everybody sees it before.
    let along = ["push", "--follow-tags"];
    assert_eq!(shown(&along).await, ["A v1", "A v2"]);
    let all = ["refs/heads/main", "refs/tags/v1", "refs/tags/v2"];
    assert_eq!(carried_out(&along).await, all);
    assert_eq!(shown(&["push", "--delete", "origin", "v2"]).await, ["D v2"]);
}
