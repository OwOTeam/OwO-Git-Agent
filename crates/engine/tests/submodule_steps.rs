//! What a commit, a rehearsal and a push say about submodules.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use common::submodules::{PLACE, World, note, world};
use owo_git_domain::rehearsal::Rehearsal;
use owo_git_domain::submodule::{Standing, Step, Unpushed};
use owo_git_engine::git::{PushMode, Wish};
use owo_git_engine::workspace::{Forecast, Plan, Way};

fn way(world: &World, from: usize, to: usize) -> Way {
    Way {
        path: PLACE.to_owned(),
        from: world.commits[from].clone(),
        to: world.commits[to].clone(),
        task: None,
    }
}

fn step(world: &World, from: usize, to: usize) -> Step {
    Step {
        path: PLACE.to_owned(),
        from: Some(world.commits[from].clone()),
        to: Some(world.commits[to].clone()),
    }
}

async fn forecast(world: &World, plan: Plan) -> Forecast {
    world.workspace.forecast(&world.id, &plan).await.unwrap()
}

/// A branch that notes another commit. `main` stays open.
fn branch(world: &World, name: &str, commit: usize) {
    world.repo.git(&["switch", "-q", "-c", name]);
    note(&world.repo, PLACE, &world.commits[commit]);
    world.repo.git(&["commit", "-q", "-m", name]);
    world.repo.git(&["switch", "-q", "main"]);
}

fn names(rehearsal: &Rehearsal) -> Vec<&str> {
    let files = rehearsal.after.unstaged.iter();
    files.map(|file| file.path.as_str()).collect()
}

#[tokio::test]
async fn names_the_commits_between_two_states() {
    let world = World::downloaded(0).await;
    note(&world.repo, PLACE, &world.commits[2]);
    let diff = world.repo.engine().file_diff(PLACE, true, false).await;
    assert_eq!(diff.unwrap().submodule, Some(step(&world, 0, 2)));

    let look = async |from, to| {
        let way = way(&world, from, to);
        let walk = world.workspace.submodule_walk(&world.id, &way).await;
        let walk = walk.unwrap();
        let subjects = |all: Vec<owo_git_domain::history::Commit>| -> Vec<String> {
            all.into_iter().map(|commit| commit.subject).collect()
        };
        (walk.standing, subjects(walk.more), subjects(walk.gone))
    };
    let both = vec!["version 3".to_owned(), "version 2".to_owned()];
    let forward = (Standing::Newer { by: 2 }, both.clone(), Vec::new());
    assert_eq!(look(0, 2).await, forward);
    let back = (Standing::Older { by: 2 }, Vec::new(), both);
    assert_eq!(look(2, 0).await, back);

    let mut odd = way(&world, 0, 2);
    odd.path = "../elsewhere".to_owned();
    assert!(
        world
            .workspace
            .submodule_walk(&world.id, &odd)
            .await
            .is_err()
    );
}

#[tokio::test]
async fn says_so_if_the_submodule_is_not_here() {
    let world = world(0).await;
    let way = way(&world, 0, 2);
    let walk = world.workspace.submodule_walk(&world.id, &way);
    assert_eq!(walk.await.unwrap().standing, Standing::Unknown);
    assert_eq!(world.server.contacts(), 0);
}

#[tokio::test]
async fn a_rehearsal_names_submodules_apart_from_files() {
    let world = World::downloaded(0).await;
    branch(&world, "newer", 2);
    let plan = || Plan::Switch {
        name: "newer".to_owned(),
        remote: false,
    };
    let said = forecast(&world, plan()).await.rehearsal.unwrap();
    assert_eq!(said.submodules, [step(&world, 0, 2)]);
    assert!(said.files.is_empty(), "{:?}", said.files);
    // The folder stays where it is, and then differs from what is noted.
    assert_eq!(names(&said), [PLACE]);
    let preview = world.repo.engine().preview("newer").await.unwrap();
    assert_eq!(preview.submodules, [step(&world, 0, 2)]);

    let git = world.repo.engine();
    git.switch("newer", false).await.unwrap();
    let status = git.status().await.unwrap();
    assert_eq!(status.unstaged.len(), 1);
    assert_eq!(status.unstaged[0].path, PLACE);
    // It is off already, which is not the doing of what comes next.
    let plan = Plan::Branch {
        name: "third".to_owned(),
        start: None,
    };
    let said = forecast(&world, plan).await.rehearsal.unwrap();
    assert!(said.submodules.is_empty() && said.files.is_empty());
    assert_eq!(names(&said), [PLACE]);
}

#[tokio::test]
async fn a_rehearsal_knows_which_submodules_are_not_downloaded() {
    let world = world(0).await;
    branch(&world, "newer", 2);
    let plan = Plan::Switch {
        name: "newer".to_owned(),
        remote: false,
    };
    let said = forecast(&world, plan).await.rehearsal.unwrap();
    assert_eq!(said.submodules, [step(&world, 0, 2)]);
    assert!(names(&said).is_empty() && said.files.is_empty());
    world.repo.engine().switch("newer", false).await.unwrap();
    let status = world.repo.engine().status().await.unwrap();
    assert!(status.unstaged.is_empty());
}

/// Git decides it then, depending on what is in the submodule.
#[tokio::test]
async fn nothing_is_promised_where_both_sides_changed_one() {
    let world = World::downloaded(0).await;
    branch(&world, "newer", 2);
    note(&world.repo, PLACE, &world.commits[1]);
    world.repo.git(&["commit", "-q", "-m", "ours"]);
    let preview = world.repo.engine().preview("newer").await.unwrap();
    assert!(preview.submodules.is_empty());
}

#[tokio::test]
async fn warns_before_a_push_that_others_cannot_use() {
    let world = World::downloaded(2).await;
    let remote = world.repo.path.with_file_name("shop.git");
    let remote = remote.to_str().unwrap();
    world.repo.git(&["clone", "-q", "--bare", ".", remote]);
    world.repo.git(&["remote", "set-url", "origin", remote]);
    world
        .repo
        .git(&["fetch", "-q", "origin", "--no-recurse-submodules"]);
    world
        .repo
        .git(&["branch", "-q", "--set-upstream-to=origin/main", "main"]);
    let asked = world.server.contacts();

    let inside = world.inside();
    inside.git(&["switch", "-q", "-c", "mine"]);
    for subject in ["one", "two"] {
        inside.git(&["commit", "-q", "--allow-empty", "-m", subject]);
    }
    world.repo.git(&["add", PLACE]);
    world.repo.git(&["commit", "-q", "-m", "use mine"]);
    // Later, the project does not need them any more. But the history does.
    note(&world.repo, PLACE, &world.commits[2]);
    world.repo.git(&["commit", "-q", "-m", "and back"]);
    let expected = [Unpushed {
        path: PLACE.to_owned(),
        commits: 2,
    }];

    let push = || Plan::Push {
        mode: PushMode::Normal,
    };
    let said = forecast(&world, push()).await;
    assert!(!said.nothing);
    assert_eq!(said.rehearsal.unwrap().unpushed, expected);
    let wish = Wish {
        args: vec!["push".to_owned()],
        folder: world.repo.path.clone(),
        input: Vec::new(),
        editor: false,
    };
    let said = world.repo.engine().rehearse_wish(&wish).await.unwrap();
    assert_eq!(said.unwrap().unpushed, expected);

    // Also for those who do not want to see pictures of a push.
    let mut settings = world.workspace.settings();
    settings.rehearse.on = false;
    world.workspace.save_settings(settings).unwrap();
    let said = forecast(&world, push()).await.rehearsal.unwrap();
    assert_eq!(said.unpushed, expected);
    assert_eq!(world.server.contacts(), asked, "nobody was asked");

    let place = world.server.folder.join("ann/lib.git");
    inside.git(&["push", "-q", place.to_str().unwrap(), "mine"]);
    inside.git(&["fetch", "-q"]);
    let said = forecast(&world, push()).await;
    assert_eq!((said.nothing, said.rehearsal), (false, None));
}
