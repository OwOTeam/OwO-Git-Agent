//! What an operation of the user will do is known before it happens. It is the
//! same that happens later, and refused if something else is there by then.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use owo_git_domain::advice::Strategy;
use owo_git_domain::rehearsal::Picture;
use owo_git_engine::git::PushMode;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Forecast, Plan, Workspace};
use serde_json::{Value, json};

struct World {
    repo: TestRepo,
    workspace: Workspace,
    id: String,
    _home: tempfile::TempDir,
}

impl World {
    async fn of(repo: TestRepo) -> Self {
        let home = tempfile::tempdir().unwrap();
        let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let id = workspace.add(&repo.path).await.unwrap().id;
        World {
            repo,
            workspace,
            id,
            _home: home,
        }
    }

    fn state(&self) -> (String, String, String, String) {
        let git = |args: &[&str]| self.repo.git(args);
        (
            git(&["status", "--porcelain=v2"]),
            // News from the remote may come in. They change nothing here.
            git(&["for-each-ref", "refs/heads", "refs/tags", "refs/owo-backup"]),
            git(&["stash", "list"]),
            git(&["rev-parse", "HEAD"]),
        )
    }

    async fn look(&self, plan: Value) -> owo_git_engine::Result<Forecast> {
        let before = self.state();
        let name = plan.to_string();
        let plan: Plan = serde_json::from_value(plan).unwrap();
        let found = self.workspace.forecast(&self.id, &plan).await;
        assert_eq!(self.state(), before, "{name}");
        found
    }

    /// Looks, does it, and compares what came with what was shown.
    async fn compare(&self, plan: Value, act: AsyncAct<'_>) -> Forecast {
        let found = self.look(plan.clone()).await.unwrap();
        self.repo
            .engine()
            .is_still(Some(&found.seen))
            .await
            .unwrap();
        act.await;
        let shown = &found.rehearsal.as_ref().unwrap().after;
        let now = self.repo.engine().moment().await.unwrap();
        assert_eq!(shown.branch, now.branch, "{plan}");
        assert_eq!(
            (&shown.staged, &shown.unstaged),
            (&now.staged, &now.unstaged),
            "{plan}"
        );
        let subject = self.repo.git(&["log", "-1", "--format=%s"]);
        let head = shown
            .dots
            .iter()
            .find(|dot| Some(&dot.id) == shown.head.as_ref());
        assert_eq!(head.map(|dot| &dot.subject), Some(&subject), "{plan}");
        for pointer in &shown.pointers {
            let there = now.pointers.iter().any(|p| p.name == pointer.name);
            assert!(there, "{plan}: {}", pointer.name);
        }
        let old = self.repo.engine().is_still(Some(&found.seen)).await;
        assert_eq!(old.unwrap_err().code, "git_state_changed", "{plan}");
        found
    }
}

type AsyncAct<'a> = std::pin::Pin<Box<dyn Future<Output = ()> + 'a>>;

fn place<'a>(picture: &'a Picture, name: &str) -> Option<&'a str> {
    let pointer = picture.pointers.iter().find(|p| p.name.ends_with(name))?;
    let dot = picture.dots.iter().find(|dot| dot.id == pointer.commit)?;
    Some(&dot.subject)
}

#[tokio::test]
async fn what_is_shown_is_what_happens() {
    let world = World::of(TestRepo::diverged()).await;
    let git = world.repo.engine();
    let main = world.repo.git(&["rev-parse", "main"]);
    let topic = world.repo.git(&["rev-parse", "topic"]);
    let reset = json!({ "does": "reset", "commit": "topic~1", "mode": "mixed" });
    let act = Box::pin(async {
        let mode = owo_git_engine::git::ResetMode::Mixed;
        git.reset("topic~1", mode).await.unwrap();
    });
    let shown = world.compare(reset, act).await.rehearsal.unwrap();
    assert_eq!((shown.before.dots.len(), shown.after.dots.len()), (2, 1));

    let stash = json!({ "does": "stash", "message": "later" });
    let act = Box::pin(async { git.stash("later").await.unwrap() });
    world.compare(stash, act).await;
    let pick = json!({ "does": "pick", "commit": topic });
    let act = Box::pin(async {
        let _ = git.pick(&topic).await.unwrap();
    });
    world.compare(pick, act).await;
    let revert = json!({ "does": "revert", "commit": "HEAD~1" });
    let act = Box::pin(async {
        let _ = git.revert("HEAD~1").await.unwrap();
    });
    world.compare(revert, act).await;
    let branch = json!({ "does": "branch", "name": "side", "start": main });
    let act = Box::pin(async { git.create_branch("side", Some(&main)).await.unwrap() });
    world.compare(branch, act).await;
    let switch = json!({ "does": "switch", "name": "main" });
    let act = Box::pin(async { git.switch("main", false).await.unwrap() });
    world.compare(switch, act).await;
    let delete = json!({ "does": "delete_branch", "name": "topic" });
    let act = Box::pin(async { git.delete_branch("topic", true).await.unwrap() });
    let shown = world.compare(delete, act).await.rehearsal.unwrap();
    assert!(place(&shown.before, "topic").is_some());
    assert_eq!(place(&shown.after, "topic"), None);

    // Bringing the stash back is in the way of what `main` changed.
    world.repo.write("file.txt", "a\nMINE\nc\n");
    world.repo.git(&["stash", "-q"]);
    world.repo.write("file.txt", "a\nMAIN 2\nc\n");
    world.repo.commit("main: change b again");
    let shown = world.look(json!({ "does": "unstash", "index": 0 })).await;
    assert_eq!(shown.unwrap().rehearsal.unwrap().conflicts, ["file.txt"]);
}

#[tokio::test]
async fn an_unfinished_merge_is_finished_in_the_copy() {
    let world = World::of(TestRepo::diverged()).await;
    let git = world.repo.engine();
    git.integrate("main", Strategy::Merge, false).await.unwrap();
    let step = |name: &str| json!({ "does": "step", "step": name });
    let left = world.look(step("continue")).await.unwrap_err();
    assert_eq!(left.code, "conflicts_left");
    let back = world.look(step("abort")).await.unwrap().rehearsal.unwrap();
    assert!(back.conflicts.is_empty() && back.after.staged.is_empty());
    world.repo.write("file.txt", "a\nBOTH\nc\n");
    world.repo.git(&["add", "file.txt"]);
    let act = Box::pin(async {
        let go = owo_git_engine::git::OperationStep::Continue;
        git.step_operation(go).await.unwrap();
    });
    let shown = world.compare(step("continue"), act).await;
    assert_eq!(shown.rehearsal.unwrap().after.dots[0].parents.len(), 2);
}

#[tokio::test]
async fn pulls_exactly_what_was_shown() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let world = World::of(repo).await;
    let pull = json!({ "does": "pull" });
    assert!(world.look(pull.clone()).await.unwrap().nothing);

    world
        .repo
        .colleague_pushes(&remote, "new.txt", "1\n", "feat: one");
    let found = world.look(pull.clone()).await.unwrap();
    let shown = found.rehearsal.unwrap();
    assert!(!found.nothing);
    assert_eq!(place(&shown.after, "heads/main"), Some("feat: one"));
    assert_eq!(shown.files[0].path, "new.txt");
    // Somebody pushes once more while the user reads.
    world
        .repo
        .colleague_pushes(&remote, "more.txt", "2\n", "feat: two");
    world
        .workspace
        .pull(&world.id, Some(&found.seen))
        .await
        .unwrap();
    assert_eq!(world.repo.git(&["log", "-1", "--format=%s"]), "feat: one");

    let found = world.look(pull.clone()).await.unwrap();
    world.repo.write("mine.txt", "x\n");
    let late = world.workspace.pull(&world.id, Some(&found.seen)).await;
    assert_eq!(late.unwrap_err().code, "git_state_changed");
    world.repo.commit("feat: mine");
    assert_eq!(world.look(pull).await.unwrap_err().code, "git_diverged");
}

#[tokio::test]
async fn pushes_say_where_to_and_what_is_replaced() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    let world = World::of(repo).await;
    let push = |mode: &str| json!({ "does": "push", "mode": mode });
    assert!(world.look(push("normal")).await.unwrap().nothing);
    world.repo.write("mine.txt", "x\n");
    world.repo.commit("feat: mine");
    let found = world.look(push("normal")).await.unwrap();
    let to = found.to.unwrap();
    assert_eq!(
        (to.remote.as_str(), to.branch.as_deref()),
        ("origin", Some("main"))
    );
    assert_eq!((to.github, to.public), (false, None));
    let shown = found.rehearsal.unwrap();
    assert_eq!(place(&shown.before, "origin/main"), Some("base"));
    assert_eq!(place(&shown.after, "origin/main"), Some("feat: mine"));

    world
        .repo
        .colleague_pushes(&remote, "other.txt", "1\n", "feat: other");
    let refused = world.look(push("normal")).await.unwrap_err();
    assert_eq!(refused.code, "git_push_rejected");
    world.repo.git(&["fetch", "-q"]);
    // With force, the commit of the other person disappears there. It stays
    // here as a backup.
    world
        .repo
        .git(&["config", "push.useForceIfIncludes", "false"]);
    world
        .repo
        .git(&["merge", "-q", "-s", "ours", "--no-edit", "origin/main"]);
    world.repo.git(&["reset", "-q", "--hard", "HEAD~1"]);
    // As in every clone. It is no branch of its own.
    let main = "refs/remotes/origin/main";
    world
        .repo
        .git(&["symbolic-ref", "refs/remotes/origin/HEAD", main]);
    let found = world.look(push("force_with_lease")).await.unwrap();
    let shown = found.rehearsal.unwrap();
    let says = |dots: &[owo_git_domain::rehearsal::Dot]| {
        dots.iter().any(|dot| dot.subject == "feat: other")
    };
    assert!(says(&shown.before.dots) && !says(&shown.after.dots));
    assert_eq!(place(&shown.before, "origin/main"), Some("feat: other"));
    assert_eq!(place(&shown.after, "origin/main"), Some("feat: mine"));
    let force = PushMode::ForceWithLease;
    let done = world
        .workspace
        .push(&world.id, force, &[], Some(&found.seen));
    done.await.unwrap();
    let backups = world.repo.engine().backups().await.unwrap();
    let kept = (backups[0].action.as_str(), backups[0].subject.as_str());
    assert_eq!(kept, ("push", "feat: other"));
    let git = world.repo.engine();
    git.restore_backup(&backups[0].id).await.unwrap();
    let back = world
        .repo
        .git(&["log", "-1", "--format=%s", "main-from-remote"]);
    assert_eq!(back, "feat: other");
    assert_eq!(world.repo.git(&["log", "-1", "--format=%s"]), "feat: mine");
}

#[tokio::test]
async fn tags_branches_and_old_names_on_the_remote() {
    let repo = TestRepo::new();
    repo.git(&["branch", "old"]);
    let remote = repo.with_remote();
    let world = World::of(repo).await;
    let tag = json!({ "does": "tag", "name": "v1", "target": null, "message": "First" });
    let shown = world.look(tag).await.unwrap().rehearsal.unwrap();
    // The tag is an object of its own, and still stands at the commit.
    assert_eq!(place(&shown.after, "tags/v1"), Some("base"));
    world
        .repo
        .git(&["-c", "tag.gpgSign=false", "tag", "-m", "First", "v1"]);
    let sign = world
        .look(json!({ "does": "sign_tag", "name": "v1" }))
        .await;
    assert!(!sign.unwrap().nothing);
    let push = json!({ "does": "push_tags", "names": ["v1"] });
    assert!(!world.look(push.clone()).await.unwrap().nothing);
    world.repo.git(&["push", "-q", "origin", "v1"]);
    assert!(world.look(push).await.unwrap().nothing);

    let fetch = json!({ "does": "fetch_tags", "names": ["v1"] });
    assert!(world.look(fetch.clone()).await.unwrap().nothing);
    world.repo.git(&["tag", "-d", "v1"]);
    let git = world.repo.engine();
    let act = Box::pin(async { git.fetch_tags(&["v1".to_owned()], None).await.unwrap() });
    let shown = world.compare(fetch, act).await.rehearsal.unwrap();
    assert_eq!(place(&shown.before, "tags/v1"), None);
    assert_eq!(place(&shown.after, "tags/v1"), Some("base"));

    let prune = json!({ "does": "prune", "name": "origin" });
    assert!(world.look(prune.clone()).await.unwrap().nothing);
    let delete = json!({ "does": "delete_remote_branch", "name": "origin/old" });
    let shown = world.look(delete).await.unwrap().rehearsal.unwrap();
    assert_eq!(place(&shown.after, "origin/old"), None);
    let there = remote.to_str().unwrap();
    world
        .repo
        .git(&["--git-dir", there, "branch", "-q", "-D", "old"]);
    let shown = world.look(prune).await.unwrap().rehearsal.unwrap();
    assert_eq!(place(&shown.before, "origin/old"), Some("base"));
    assert_eq!(place(&shown.after, "origin/old"), None);
}

#[tokio::test]
async fn commits_that_only_a_pruned_branch_had_are_kept() {
    let repo = TestRepo::new();
    let remote = repo.with_remote();
    repo.git(&["switch", "-q", "-c", "side"]);
    repo.write("side.txt", "x\n");
    repo.commit("feat: side");
    repo.git(&["push", "-q", "origin", "side"]);
    repo.git(&["switch", "-q", "main"]);
    repo.git(&["branch", "-q", "-D", "side"]);
    let there = remote.to_str().unwrap();
    repo.git(&["--git-dir", there, "branch", "-q", "-D", "side"]);
    let git = repo.engine();
    git.prune_remote("origin").await.unwrap();
    let backups = git.backups().await.unwrap();
    assert_eq!(backups[0].subject, "feat: side");
    // The next time there is nothing left to keep.
    git.prune_remote("origin").await.unwrap();
    assert_eq!(git.backups().await.unwrap().len(), backups.len());
}

#[tokio::test]
async fn without_previews_the_state_is_still_compared() {
    let world = World::of(TestRepo::diverged()).await;
    let mut settings = world.workspace.settings();
    settings.rehearse.on = false;
    world.workspace.save_settings(settings).unwrap();
    let switch = json!({ "does": "switch", "name": "main" });
    let found = world.look(switch).await.unwrap();
    assert_eq!((found.rehearsal, found.nothing), (None, false));
    world.repo.write("new.txt", "x\n");
    let changed = world.repo.engine().is_still(Some(&found.seen)).await;
    assert_eq!(changed.unwrap_err().code, "git_state_changed");
}

/// The branch follows one remote, and tags go to another.
#[tokio::test]
async fn every_push_names_the_remote_it_goes_to() {
    let repo = TestRepo::new();
    let origin = repo.with_remote();
    let fork = repo.path.with_file_name("fork.git");
    let (from, to) = (origin.to_str().unwrap(), fork.to_str().unwrap());
    repo.git(&["clone", "-q", "--bare", from, to]);
    repo.git(&["remote", "add", "fork", to]);
    repo.git(&["push", "-q", "origin", "main:old"]);
    repo.git(&["fetch", "-q", "--all"]);
    repo.git(&["branch", "-q", "--set-upstream-to=fork/main", "main"]);
    repo.write("mine.txt", "x\n");
    repo.commit("feat: mine");
    repo.git(&["-c", "tag.gpgsign=false", "tag", "v1"]);
    let world = World::of(repo).await;
    for (plan, remote, url) in [
        (json!({ "does": "push", "mode": "normal" }), "fork", to),
        (
            json!({ "does": "push_tags", "names": ["v1"] }),
            "origin",
            from,
        ),
        (
            json!({ "does": "push_tags", "names": ["v1"], "remote": "fork" }),
            "fork",
            to,
        ),
        (
            json!({ "does": "delete_remote_branch", "name": "origin/old" }),
            "origin",
            from,
        ),
    ] {
        let goes = world.look(plan.clone()).await.unwrap().to.unwrap();
        assert_eq!(
            (goes.remote.as_str(), goes.url.as_str()),
            (remote, url),
            "{plan}"
        );
    }
}
