//! The program can be closed at any moment. Afterwards the user decides.

use serde_json::{Value, json};

use super::*;

impl World {
    fn file(&self) -> std::path::PathBuf {
        let folder = self.home.path().join("batches");
        folder.join(format!("{}.json", self.id))
    }

    fn saved(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.file()).unwrap()).unwrap()
    }
}

const INTERRUPTED: Standing = Standing::Held {
    why: Why::Interrupted,
};

#[tokio::test]
async fn what_works_ends_and_nothing_new_begins() {
    let mut world = World::new().await;
    let view = world
        .begin(vec![item(1, "wait", &[]), item(2, "make", &[])])
        .await;
    world.until(&view.id, 2, &LOOK_AT_IT).await;
    let more = BatchChange {
        version: view.version,
        batch: draft(vec![
            item(1, "wait", &[]),
            item(2, "make", &[]),
            item(3, "make three", &[1]),
        ]),
    };
    let (ws, id) = (&world.ws, &world.id);
    let view = ws.change_batch(id, &view.id, more).await.unwrap();
    // What was added after the start begins with the next one.
    assert_eq!(standing(&view, 3), &Standing::Open);
    let view = world.start(&view, None).await.unwrap();
    assert_eq!(standing(&view, 3), &Standing::Waits { on: vec![1] });

    world.reopen();
    let view = world.stays(&view.id, 3, &INTERRUPTED).await;
    assert_eq!(view.phase, Phase::Interrupted);
    let how = End::Stopped;
    let own = Standing::Held {
        why: Why::Own { how },
    };
    assert_eq!(standing(&view, 1), &own);
    assert_eq!(standing(&view, 2), &LOOK_AT_IT);
    assert_eq!(world.tasks(), 2);
    let view = world.start(&view, None).await.unwrap();
    let why = Why::Before { item: 1, how };
    assert_eq!(standing(&view, 3), &Standing::Held { why });
}

#[tokio::test]
async fn nobody_guesses_whether_a_task_was_made() {
    let mut world = World::new().await;
    let view = world
        .add(vec![item(1, "make one", &[]), item(2, "make two", &[])])
        .await;
    let mut saved = world.saved();
    let course = |starting: bool| {
        json!({
            "asked": false, "starting": starting, "task": null, "taken": null, "problem": null,
            "fixed": { "model": { "model": null, "effort": null }, "receipts": [] },
        })
    };
    let one = &mut saved["content"]["batches"][0];
    one["phase"] = json!("going");
    one["courses"] = json!({ "1": course(true), "2": course(false) });
    std::fs::write(world.file(), saved.to_string()).unwrap();

    world.reopen();
    let view = world.stays(&view.id, 2, &INTERRUPTED).await;
    assert_eq!(code_of(&view, 1), "batch_start_unknown");
    assert_eq!(world.tasks(), 0);
    // It is written down as well, so another start of the program knows it.
    assert_eq!(
        world.saved()["content"]["batches"][0]["phase"],
        "interrupted"
    );
    // Everything else goes on. This one may have a task that nobody knows.
    world.start(&view, None).await.unwrap();
    let view = world.until(&view.id, 2, &LOOK_AT_IT).await;
    assert_eq!(code_of(&view, 1), "batch_start_unknown");
    assert_eq!(world.tasks(), 1);
    world.start(&view, Some(1)).await.unwrap();
    world.until(&view.id, 1, &LOOK_AT_IT).await;
    assert_eq!(world.tasks(), 2);
}

#[tokio::test]
async fn an_accepted_commit_is_still_known_later() {
    let mut world = World::new().await;
    let view = world
        .begin(vec![item(1, "make one", &[]), item(2, "make two", &[1])])
        .await;
    let view = world.until(&view.id, 1, &LOOK_AT_IT).await;
    let task = world.accept(&view, 1).await;
    // Not even the task has to be there any more.
    world.ws.remove_task(&world.id, &task.id).unwrap();
    world.reopen();
    let view = world.stays(&view.id, 1, &Standing::Taken).await;
    world.merge(&task);
    let view = world.stays(&view.id, 1, &Standing::Done).await;
    assert_eq!(standing(&view, 2), &INTERRUPTED);
    world.start(&view, None).await.unwrap();
    world.until(&view.id, 2, &LOOK_AT_IT).await;
}

#[tokio::test]
async fn a_file_that_nobody_can_read_stays_as_it_is() {
    let world = World::new().await;
    let newer = json!({ "schema_version": 2, "content": { "lists": [] } });
    let more = json!({ "schema_version": 1, "content": { "batches": [], "more": 1 } });
    for (content, code) in [(newer, "newer_file"), (more, "bad_file")] {
        std::fs::create_dir_all(world.file().parent().unwrap()).unwrap();
        std::fs::write(world.file(), content.to_string()).unwrap();
        let read = world.ws.batches(&world.id).await;
        assert_eq!(read.unwrap_err().code, code);
        let added = draft(vec![item(1, "make", &[])]);
        let added = world.ws.new_batch(&world.id, added).await;
        assert_eq!(added.unwrap_err().code, code);
        assert_eq!(world.saved(), content);
    }
}
