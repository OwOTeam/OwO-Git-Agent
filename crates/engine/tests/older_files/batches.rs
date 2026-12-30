//! Lists of work are in files of their own. What 1.0.0 reads looks as if every
//! task had been started one by one.

use owo_git_domain::batch::{Assignee, Draft, Item};
use owo_git_engine::workspace::BatchStart;

use super::*;

#[tokio::test]
async fn the_old_version_knows_the_tasks_and_leaves_the_list_alone() {
    let folder = tempfile::tempdir().unwrap();
    let home = folder.path();
    let workspace = open(home);
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    let item = Item {
        id: 1,
        title: "make it".to_owned(),
        what: String::new(),
        done_when: String::new(),
        files: Vec::new(),
        after: Vec::new(),
        difficulty: None,
        who: Assignee {
            agent: Agent::Codex,
            route: None,
            model: Some(chosen("gpt-5.5")),
        },
        why: String::new(),
        check: None,
        chosen: true,
    };
    let draft = Draft {
        title: String::new(),
        request: String::new(),
        permission: Permission::Auto,
        push: false,
        at_once: 1,
        items: vec![item],
    };
    let batch = workspace.new_batch(&id, draft).await.unwrap();
    let start = BatchStart {
        version: batch.version,
        ..BatchStart::default()
    };
    workspace.start_batch(&id, &batch.id, start).await.unwrap();
    let mut task = None;
    for _ in 0..1500 {
        let batches = workspace.batches(&id).await.unwrap();
        task = batches[0].items[0].task.clone();
        if task.as_ref().is_some_and(|task| !task.state.is_active()) {
            break;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let task = task.unwrap().id;
    let agreed = Agreed::default();
    let accepted = workspace.accept_task(&id, &task, "feat: it", &[], &agreed);
    accepted.await.unwrap();
    let before = workspace.batches(&id).await.unwrap();
    drop(workspace);

    let files = tasks(home, &id);
    assert_eq!(files.len(), 1, "{files:?}");
    change(&files[0], |task: &mut old::Task| {
        task.title = "Renamed".to_owned();
    });
    let more = home.join("tasks.more").join(&id);
    change(&more.join(format!("{task}.json")), |_: &mut MoreOfTask| {});
    change(&home.join("projects.json"), |_: &mut old::Projects| {});

    let after = open(home).batches(&id).await.unwrap();
    assert_eq!(after[0].items[0].commit, before[0].items[0].commit);
    assert!(after[0].items[0].commit.is_some());
    let task = after[0].items[0].task.as_ref().unwrap();
    assert_eq!(task.title, "Renamed");
}
