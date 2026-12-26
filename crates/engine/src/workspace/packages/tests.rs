#![allow(clippy::unwrap_used)]

use std::sync::atomic::{AtomicUsize, Ordering};
use std::thread::sleep;

use tokio::task::yield_now;

use super::*;
use crate::store::Home;

/// The page waits for 6 s. The rest is for Git and a computer with much to do.
const LONGEST: Duration = Duration::from_secs(7);

fn soon() -> Instant {
    Instant::now() + Duration::from_secs(20)
}

/// Another reader sleeps in the thread and does not look at the flag.
#[tokio::test]
async fn nobody_waits_long_for_a_reader_that_does_not_end() {
    let home = tempfile::tempdir().unwrap();
    let project = home.path().join("project");
    std::fs::create_dir(&project).unwrap();
    std::fs::write(project.join("go.mod"), "require a.b/c v1.0.0\n").unwrap();
    Git::new(&project).init("main").await.unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let id = workspace.add(&project).await.unwrap().id;

    let short = Instant::now() + Duration::from_millis(50);
    let asleep = |_: &Arc<AtomicBool>| sleep(LONGEST + Duration::from_secs(1));
    let sleeper = workspace.packages.run(short, asleep).await;
    assert_eq!(sleeper.unwrap_err().code, "packages_tangled");
    let start = Instant::now();
    let answer = workspace.packages(&id).await;
    assert_eq!(answer.unwrap_err().code, "packages_tangled");
    assert!(start.elapsed() < LONGEST, "{:?}", start.elapsed());
    // As soon as that one has ended, everything is as before.
    let view = workspace.packages(&id).await.unwrap();
    assert_eq!(view.groups[0].packages.len(), 1);
}

#[tokio::test]
async fn there_is_never_a_second_thread() {
    let lane = Lane::default();
    let at_work = Arc::new(AtomicUsize::new(0));
    let work = || {
        let at_work = Arc::clone(&at_work);
        move |_: &Arc<AtomicBool>| {
            let before = at_work.fetch_add(1, Ordering::SeqCst);
            sleep(Duration::from_millis(50));
            at_work.fetch_sub(1, Ordering::SeqCst);
            before
        }
    };
    // Nobody waits for the first one any more, but it is still at work.
    let short = Instant::now() + Duration::from_millis(10);
    assert!(lane.run(short, work()).await.is_err());
    let (one, two, three) = tokio::join!(
        lane.run(soon(), work()),
        lane.run(soon(), work()),
        lane.run(soon(), work()),
    );
    assert_eq!([one, two, three].map(Result::unwrap), [0, 0, 0]);
}

#[tokio::test]
async fn work_ends_with_its_request() {
    let lane = Lane::default();
    let ended = Arc::new(AtomicBool::new(false));
    let tell = Arc::clone(&ended);
    let request = lane.run(soon(), move |stop| {
        while !stop.load(Ordering::Relaxed) {
            sleep(Duration::from_millis(1));
        }
        tell.store(true, Ordering::Relaxed);
    });
    // The page is closed.
    assert!(timeout_at(Instant::now(), request).await.is_err());
    while !ended.load(Ordering::Relaxed) {
        yield_now().await;
    }
    // An error of the program ends only its own request.
    let broken = lane
        .run(soon(), |_| -> usize { panic!("on purpose") })
        .await;
    assert_eq!(broken.unwrap_err().code, "io_failed");
    assert_eq!(lane.run(soon(), |_| 5).await.unwrap(), 5);
}
