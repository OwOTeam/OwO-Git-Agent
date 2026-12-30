//! Whatever keeps a task from beginning also keeps an item from it.

use owo_git_domain::agent_model::AgentModel;
use owo_git_engine::workspace::{PlanChange, Program};

use super::*;

impl World {
    async fn until_held(&self, batch: &str, item: u32) -> BatchView {
        for _ in 0..1500 {
            let view = self.now(batch).await;
            if matches!(standing(&view, item), Standing::Held { .. }) {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{:#?}", self.now(batch).await);
    }
}

#[tokio::test]
async fn the_reserve_of_the_user_stays_untouched() {
    let world = World::new().await;
    std::fs::write(world.home.path().join("credits-codex"), "95").unwrap();
    let view = world
        .begin(vec![item(1, "make one", &[]), item(2, "make two", &[1])])
        .await;
    let view = world.until_held(&view.id, 1).await;
    assert_eq!(code_of(&view, 1), "agent_reserve_reached");
    // Nobody tries it over and over, and nothing is left of the attempt.
    let waits = Standing::Waits { on: vec![1] };
    let view = world.stays(&view.id, 2, &waits).await;
    assert_eq!(code_of(&view, 1), "agent_reserve_reached");
    assert_eq!(world.tasks(), 0);
    assert_eq!(world.repo.git(&["branch", "--list", "task/*"]), "");

    let only_remind = PlanChange {
        stop_at_reserve: Some(false),
        ..PlanChange::default()
    };
    let changed = world.ws.change_plan(Program::Codex, &only_remind);
    changed.await.unwrap();
    let waits = world.stays(&view.id, 2, &waits).await;
    assert_eq!(world.tasks(), 0);
    world.start(&waits, None).await.unwrap();
    world.until(&view.id, 1, &LOOK_AT_IT).await;
}

#[tokio::test]
async fn nothing_begins_by_itself_while_the_limits_are_unknown() {
    let world = World::new().await;
    // The stand-in breaks down when it is asked.
    std::fs::write(world.home.path().join("credits-codex"), "?").unwrap();
    let view = world.begin(vec![item(1, "make one", &[])]).await;
    let view = world.until_held(&view.id, 1).await;
    assert_eq!(code_of(&view, 1), "batch_quota_unknown");
    assert_eq!(world.tasks(), 0);
    // By hand it is a task like any other.
    world.start(&view, Some(1)).await.unwrap();
    world.until(&view.id, 1, &LOOK_AT_IT).await;
}

#[tokio::test]
async fn a_withdrawn_consent_counts_for_what_comes_later() {
    let world = World::new().await;
    let view = world
        .begin(vec![item(1, "make one", &[]), item(2, "make two", &[1])])
        .await;
    let view = world.until(&view.id, 1, &LOOK_AT_IT).await;
    let mut entry = world.ws.repo(&world.id).unwrap();
    entry.agent_policy = AgentPolicy::Ask;
    world.ws.update(entry.clone()).unwrap();
    let task = world.accept(&view, 1).await;
    world.merge(&task);
    let view = world.until_held(&view.id, 2).await;
    assert_eq!(code_of(&view, 2), "agent_consent_needed");
    assert_eq!(world.tasks(), 1);
    entry.agent_policy = AgentPolicy::Allow;
    world.ws.update(entry).unwrap();
    world.start(&view, None).await.unwrap();
    world.until(&view.id, 2, &LOOK_AT_IT).await;
}

#[tokio::test]
async fn the_model_is_the_one_of_the_start() {
    let world = World::new().await;
    let choose = |model: &str| {
        let mut entry = world.ws.repo(&world.id).unwrap();
        entry.agent_models.codex = Some(AgentModel {
            model: Some(model.to_owned()),
            effort: Some("low".to_owned()),
        });
        world.ws.update(entry).unwrap();
    };
    choose("gpt-5.5-mini");
    let view = world
        .begin(vec![item(1, "make one", &[]), item(2, "make two", &[1])])
        .await;
    choose("gpt-5.5");
    let view = world.until(&view.id, 1, &LOOK_AT_IT).await;
    let task = world.accept(&view, 1).await;
    world.merge(&task);
    let view = world.until(&view.id, 2, &LOOK_AT_IT).await;
    let next = world.ws.task(&world.id, &task_of(&view, 2)).unwrap();
    assert_eq!(next.model.as_deref(), Some("gpt-5.5-mini"));
    assert_eq!(next.effort.as_deref(), Some("low"));
}

#[tokio::test]
async fn another_model_than_the_one_on_screen_holds_only_its_item() {
    let world = World::new().await;
    let view = world
        .add(vec![item(1, "make one", &[]), item(2, "make two", &[])])
        .await;
    let start = BatchStart {
        version: view.version,
        item: None,
        seen: vec![SeenItem {
            item: 1,
            model: Some(AgentModel {
                model: Some("gpt-5.5".to_owned()),
                effort: None,
            }),
            ..SeenItem::default()
        }],
    };
    let started = world.ws.start_batch(&world.id, &view.id, start).await;
    assert_eq!(code_of(&started.unwrap(), 1), "agent_model_changed");
    world.until(&view.id, 2, &LOOK_AT_IT).await;
    assert_eq!(world.tasks(), 1);
}
