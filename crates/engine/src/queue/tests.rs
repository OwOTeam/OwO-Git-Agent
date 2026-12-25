//! What needs less patience than usual, or a look inside.
#![allow(clippy::unwrap_used)]

use std::sync::{Arc, Mutex};

use owo_git_domain::queue::{Importance, Who};
use tokio::process::Command;
use tokio::sync::Notify;

use super::room::Room;
use super::wait::{Over, Waiting};
use super::*;

const SHORT: Patience = Patience {
    holds: Duration::from_millis(600),
    look_for_space: Duration::from_millis(50),
    space: Duration::from_millis(900),
    space_alone: Duration::from_millis(300),
};

struct World {
    folder: tempfile::TempDir,
    line: Line,
    said: Mutex<Vec<String>>,
}

impl World {
    fn new() -> Self {
        let folder = tempfile::tempdir().unwrap();
        World {
            line: Line {
                folder: folder.path().join("queue"),
                patience: SHORT,
            },
            folder,
            said: Mutex::default(),
        }
    }

    fn request(&self, script: &str) -> Request {
        Request {
            words: ["sh", "-c", script].map(Into::into).into(),
            folder: self.folder.path().to_owned(),
            importance: Importance::Normal,
            who: Who::Terminal,
            name: None,
        }
    }

    async fn run(&self, script: &str, stop: &Arc<Notify>) -> Ending {
        let request = self.request(script);
        let wishes = Wishes {
            limit: None,
            reuse: Reuse::Never,
            repeat: false,
            space: Some(0),
        };
        let command = || {
            let mut command = Command::new("sh");
            command.args(["-c", script]).current_dir(self.folder.path());
            command
        };
        let caller = Caller::program(Arc::clone(stop));
        let tell = |notice: Notice<'_>| self.hear(&notice);
        let run = self.line.run(&request, wishes, caller, command, tell);
        run.await.unwrap()
    }

    fn hear(&self, notice: &Notice) {
        self.said.lock().unwrap().push(format!("{notice:?}"));
    }

    fn heard(&self, what: &str) -> usize {
        let said = self.said.lock().unwrap();
        said.iter().filter(|one| one.starts_with(what)).count()
    }

    fn has(&self, name: &str) -> bool {
        self.folder.path().join(name).exists()
    }
}

#[tokio::test]
async fn a_long_one_gives_way_and_goes_on() {
    let world = World::new();
    let stop = Arc::default();
    let long = world.run("touch long; while [ ! -e next ]; do sleep 0.1; done", &stop);
    let next = async {
        while !world.has("long") {
            tokio::time::sleep(LOOK).await;
        }
        world.run("touch next", &stop).await
    };
    let (long, next) = tokio::join!(long, next);
    assert_eq!((long.code, next.code), (0, 0));
    assert_eq!(world.heard("GaveWay"), 1);
}

/// It was halted with Ctrl+Z, so it cannot say so by itself.
#[tokio::test]
async fn the_others_notice_that_a_halted_one_runs_for_too_long() {
    let world = World::new();
    let room = Room::of(world.folder.path());
    let request = world.request("true");
    let work = world.line.work(&request, &room, None).await.unwrap();
    let halted = world.line.enter(work.ticket).unwrap();
    assert_eq!(world.line.visit(&halted).unwrap().turn, Turn::Go);
    let next = world.run("true", &Arc::default()).await;
    assert_eq!(next.code, 0);
    let (queue, _) = world.line.look().unwrap();
    assert!(queue.find(halted.id).unwrap().gave_way);
}

/// Between two looks at the line, nobody listens.
#[tokio::test]
async fn what_was_stopped_before_it_began_does_not_begin() {
    let world = World::new();
    let stop: Arc<Notify> = Arc::default();
    stop.notify_one();
    let ending = world.run("touch began", &stop).await;
    assert_eq!((ending.code, ending.end), (137, None));
    assert!(!world.has("began"));
}

#[tokio::test]
async fn only_what_the_user_has_said_about_space_is_final() {
    let world = World::new();
    let room = Room::of(world.folder.path());
    let request = world.request("true");
    // More than any computer has.
    let work = world.line.work(&request, &room, Some(u64::MAX / 4));
    let ticket = work.await.unwrap().ticket;
    for must_fit in [false, true] {
        let mut held = world.line.enter(ticket.clone()).unwrap();
        let waiting = Waiting {
            request: &request,
            ticket: &ticket,
            may_reuse: false,
            must_fit,
        };
        let mut caller = Caller::program(Arc::default());
        let tell = |notice: Notice<'_>| world.hear(&notice);
        let over = world.line.wait(&mut held, waiting, &mut caller, &tell);
        assert_eq!(matches!(over.await, Over::Turn), !must_fit);
    }
    let heard = ["LacksSpace", "TriesWithout", "NoSpaceCame"].map(|what| world.heard(what));
    assert_eq!(heard, [2, 1, 1]);
}

/// The task looks for its check by this name.
#[tokio::test]
async fn a_check_keeps_the_name_of_its_folder() {
    let world = World::new();
    let link = world.folder.path().join("link");
    std::os::unix::fs::symlink(world.folder.path(), &link).unwrap();
    let mut request = world.request("true");
    request.folder = link.clone();
    let room = Room::of(&link);
    for (who, is_same) in [(Who::Check, true), (Who::Terminal, false)] {
        request.who = who;
        let work = world.line.work(&request, &room, None).await.unwrap();
        assert_eq!(Path::new(&work.ticket.folder) == link, is_same);
    }
}
