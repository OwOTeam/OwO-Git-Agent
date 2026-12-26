use std::thread::{ThreadId, current};

use super::*;

const LONG: Duration = Duration::from_secs(20);

async fn place() -> Result<ThreadId> {
    Ok(current().id())
}

/// Whoever waits here for ever fails the test instead.
async fn soon<T>(work: impl Future<Output = T>) -> T {
    tokio::time::timeout(LONG, work).await.unwrap()
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn everything_runs_on_the_same_thread() {
    let one = Arc::new(OneThread::default());
    let tasks = (0..20).map(|_| {
        let one = one.clone();
        tokio::spawn(async move { one.run(place()).await.unwrap() })
    });
    let mut places = Vec::new();
    for task in tasks.collect::<Vec<_>>() {
        places.push(soon(task).await.unwrap());
    }
    places.dedup();
    assert_eq!(places.len(), 1);
    assert_ne!(places[0], current().id());
}

#[tokio::test]
async fn a_panic_ends_only_the_work_it_happens_in() {
    let one = OneThread::default();
    let before = one.run(place()).await.unwrap();
    let waits = one.run(async {
        tokio::time::sleep(Duration::from_millis(50)).await;
        Ok(7)
    });
    let breaks = one.run::<()>(async { panic!("secret words") });
    let (waited, broke) = soon(async { tokio::join!(waits, breaks) }).await;
    assert_eq!(waited, Ok(7));
    // Nothing of what it said gets out.
    assert_eq!(broke, Err(EngineError::code("unexpected")));
    assert_eq!(one.run(place()).await, Ok(before));
}

#[tokio::test]
async fn an_error_comes_back_as_it_is() {
    let one = OneThread::default();
    let error = EngineError::new("unknown_talk", "a");
    let result = one.run::<()>(std::future::ready(Err(error.clone()))).await;
    assert_eq!(result, Err(error));
}

#[tokio::test]
async fn whoever_waits_lets_the_others_go_on() {
    let one = OneThread::default();
    let (tell, told) = oneshot::channel();
    let slow = one.run(async { Ok(told.await.unwrap()) });
    // It answers the first one, which has begun before.
    let quick = one.run(async {
        tell.send("news").unwrap();
        Ok(())
    });
    let (slow, quick) = soon(async { tokio::join!(slow, quick) }).await;
    assert_eq!((slow, quick), (Ok("news"), Ok(())));
}

#[tokio::test]
async fn work_that_nobody_waits_for_ends() {
    let one = OneThread::default();
    let (held, dropped) = oneshot::channel::<()>();
    let (begin, begun) = oneshot::channel();
    let work = one.run::<()>(async move {
        let _held = held;
        begin.send(()).unwrap();
        std::future::pending().await
    });
    tokio::select! {
        _ = work => panic!("it cannot end by itself"),
        begun = begun => begun.unwrap(),
    }
    // The window was closed, and what it held is free again.
    assert!(soon(dropped).await.is_err());
    assert_eq!(soon(one.run(async { Ok(1) })).await, Ok(1));
}

#[tokio::test]
async fn a_stuck_thread_does_not_hold_up_the_others() {
    let one = Arc::new(OneThread::with_patience(Duration::from_millis(500)));
    let (free, stuck) = mpsc::channel::<()>();
    let (begin, begun) = oneshot::channel();
    let own = one.clone();
    let first = tokio::spawn(async move {
        let work = async move {
            begin.send(current().id()).unwrap();
            // Like a disk that does not answer: nothing else can run here.
            stuck.recv().unwrap();
            Ok("late")
        };
        own.run(work).await
    });
    let old = soon(begun).await.unwrap();
    let new = soon(one.run(place())).await.unwrap();
    assert_ne!(old, new);
    assert_eq!(soon(one.run(place())).await, Ok(new));
    // It is not lost if the disk comes back.
    free.send(()).unwrap();
    assert_eq!(soon(first).await.unwrap(), Ok("late"));
}

#[tokio::test]
async fn the_thread_ends_with_its_owner() {
    let one = OneThread::default();
    one.run(place()).await.unwrap();
    let handle = one.current().unwrap().handle.clone();
    drop(one);
    // From then on, it takes no more work.
    let ended = async {
        while handle.spawn(async {}).await.is_ok() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    soon(ended).await;
}
