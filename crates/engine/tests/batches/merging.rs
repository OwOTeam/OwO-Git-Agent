//! Accepting puts the work on a branch. The next item waits until the project
//! has it, however it gets there.

use owo_git_domain::batch::Obstacle;

use super::*;

/// Longer than the pause between two looks at HEAD.
const A_LOOK: Duration = Duration::from_secs(6);

fn two() -> Vec<Item> {
    vec![item(1, "make one", &[]), item(2, "wait", &[1])]
}

#[tokio::test]
async fn the_next_item_begins_from_what_was_merged() {
    let world = World::new().await;
    let view = world.begin(two()).await;
    let view = world.until(&view.id, 1, &LOOK_AT_IT).await;
    assert_eq!(standing(&view, 2), &Standing::Waits { on: vec![1] });
    let task = world.accept(&view, 1).await;
    // On its branch only.
    let merge = Standing::Merge { on: vec![1] };
    let view = world.stays(&view.id, 2, &merge).await;
    assert_eq!(standing(&view, 1), &Standing::Taken);
    assert_eq!(world.tasks(), 1);
    let commit = view.items[0].commit.clone().unwrap();

    // In a terminal, where nobody tells us, and the branch goes at once.
    world.merge(&task);
    let branch = &task.tree.as_ref().unwrap().branch;
    world.repo.git(&["branch", "-q", "-d", branch]);
    let view = world.until(&view.id, 2, &Standing::Working).await;
    assert_eq!(standing(&view, 1), &Standing::Done);
    let view = world.until_task(&view.id, 2).await;
    let next = world.ws.task(&world.id, &task_of(&view, 2)).unwrap();
    assert_eq!(next.beginning.head, Some(world.repo.head()));
    assert_eq!(world.repo.head(), commit);
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
}

#[tokio::test]
async fn a_squashed_merge_is_not_guessed() {
    let world = World::new().await;
    let view = world.begin(two()).await;
    let view = world.until(&view.id, 1, &LOOK_AT_IT).await;
    let task = world.accept(&view, 1).await;
    let branch = &task.tree.as_ref().unwrap().branch;
    world.repo.git(&["merge", "-q", "--squash", branch]);
    world.repo.commit("feat: all in one");
    world.repo.git(&["branch", "-q", "-D", branch]);
    tokio::time::sleep(A_LOOK).await;
    let merge = Standing::Merge { on: vec![1] };
    let view = world.stays(&view.id, 2, &merge).await;
    assert_eq!(world.tasks(), 1);
    // The user knows better.
    world.start(&view, Some(2)).await.unwrap();
    world.until(&view.id, 2, &Standing::Working).await;
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
}

#[tokio::test]
async fn a_commit_that_git_has_cleaned_away_is_not_in_the_project() {
    let world = World::new().await;
    world.repo.git(&["switch", "-q", "-c", "side"]);
    world.repo.write("side.txt", "x");
    world.repo.commit("side");
    let side = world.repo.head();
    world.repo.git(&["switch", "-q", "main"]);
    let git = world.repo.engine();
    assert!(!git.is_in_head(&side).await.unwrap());
    assert!(git.is_in_head(&world.repo.head()).await.unwrap());
    let gone = "0123456789".repeat(4);
    assert!(!git.is_in_head(&gone).await.unwrap());
    assert!(git.is_in_head("--all").await.is_err());
}

#[tokio::test]
async fn without_changes_there_is_nothing_to_merge() {
    let world = World::new().await;
    // This one writes no file.
    let first = item(1, "show command results again", &[]);
    let view = world.begin(vec![first, item(2, "wait", &[1])]).await;
    let view = world.until(&view.id, 1, &LOOK_AT_IT).await;
    world.accept(&view, 1).await;
    let view = world.until(&view.id, 2, &Standing::Working).await;
    assert_eq!(standing(&view, 1), &Standing::Done);
    assert_eq!(view.items[0].commit, None);
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
}

#[tokio::test]
async fn what_was_thrown_away_holds_up_only_what_waits_for_it() {
    let world = World::new().await;
    let items = || {
        vec![
            item(1, "make one", &[]),
            item(2, "make two", &[]),
            item(3, "make three", &[1, 2]),
        ]
    };
    let view = world.begin(items()).await;
    world.until(&view.id, 1, &LOOK_AT_IT).await;
    let view = world.until(&view.id, 2, &LOOK_AT_IT).await;
    let second = task_of(&view, 2);
    let agreed = Agreed::default();
    let discarded = world.ws.discard_task(&world.id, &second, &agreed);
    discarded.await.unwrap();
    let task = world.accept(&view, 1).await;
    world.merge(&task);
    let how = End::Discarded;
    let why = Why::Before { item: 2, how };
    let view = world.until(&view.id, 3, &Standing::Held { why }).await;
    assert_eq!(standing(&view, 1), &Standing::Done);
    assert_eq!(world.tasks(), 2);

    // Without the second one, the third has all it needs.
    let mut left = items();
    left[1].chosen = false;
    let change = BatchChange {
        version: view.version,
        batch: draft(left),
    };
    let (ws, id) = (&world.ws, &world.id);
    ws.change_batch(id, &view.id, change).await.unwrap();
    let view = world.until(&view.id, 3, &LOOK_AT_IT).await;
    assert_eq!(standing(&view, 2), &Standing::Left);
    assert_eq!(view.phase, Phase::Going);
}

#[tokio::test]
async fn nothing_begins_by_itself_from_a_branch_that_is_only_visited() {
    let world = World::new().await;
    let view = world.begin(two()).await;
    let view = world.until(&view.id, 1, &LOOK_AT_IT).await;
    let task = world.accept(&view, 1).await;
    let branch = &task.tree.as_ref().unwrap().branch;
    // To look at the result. The commit is in HEAD now, but not in `main`.
    world.repo.git(&["switch", "-q", branch]);
    let by = Obstacle::TaskBranch;
    world.until(&view.id, 2, &Standing::Paused { by }).await;
    tokio::time::sleep(A_LOOK).await;
    world.repo.git(&["switch", "-q", "main"]);
    let merge = Standing::Merge { on: vec![1] };
    world.stays(&view.id, 2, &merge).await;
    assert_eq!(world.tasks(), 1);

    // In the middle of a merge that ends in a conflict.
    world.repo.write("made.txt", "mine\n");
    world.repo.commit("mine");
    assert!(!world.repo.try_git(&["merge", "-q", branch]).0);
    world.stays(&view.id, 2, &merge).await;
    world.repo.write("made.txt", "both\n");
    world.repo.commit("merged");
    world.until_task(&view.id, 2).await;
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
}

#[tokio::test]
async fn an_unfinished_merge_holds_up_what_could_begin() {
    let world = World::new().await;
    world.repo.git(&["switch", "-q", "-c", "side"]);
    world.repo.write("file.txt", "side\n");
    world.repo.commit("side");
    world.repo.git(&["switch", "-q", "main"]);
    world.repo.write("file.txt", "main\n");
    world.repo.commit("main");
    assert!(!world.repo.try_git(&["merge", "-q", "side"]).0);
    let view = world
        .begin(vec![item(1, "wait", &[]), item(2, "wait too", &[])])
        .await;
    let paused = Standing::Paused {
        by: Obstacle::Operation,
    };
    let view = world.stays(&view.id, 1, &paused).await;
    assert_eq!(world.tasks(), 0);
    // The user knows what they do.
    world.start(&view, Some(1)).await.unwrap();
    world.until_task(&view.id, 1).await;
    world.stays(&view.id, 2, &paused).await;
    world.repo.git(&["merge", "--abort"]);
    world.until_task(&view.id, 2).await;
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
}

#[tokio::test]
async fn an_order_by_files_counts_when_the_folder_is_made() {
    let world = World::new().await;
    let with_file = |id, title| Item {
        files: vec!["made.txt".to_owned()],
        ..item(id, title, &[])
    };
    // The second one of the list is done first, by hand.
    let view = world
        .add(vec![with_file(2, "wait"), with_file(1, "make one")])
        .await;
    world.start(&view, Some(1)).await.unwrap();
    let ready = world.until(&view.id, 1, &LOOK_AT_IT).await;
    let task = world.accept(&ready, 1).await;
    let view = world.start(&view, None).await.unwrap();
    assert_eq!(standing(&view, 2), &Standing::Merge { on: vec![1] });
    world.merge(&task);
    let view = world.until_task(&view.id, 2).await;
    let next = world.ws.task(&world.id, &task_of(&view, 2)).unwrap();
    assert_eq!(next.beginning.head, Some(world.repo.head()));
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
}
