//! Several pieces of work, one after the other, with a stand-in for Codex.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;
#[path = "batches/limits.rs"]
mod limits;
#[path = "batches/merging.rs"]
mod merging;
#[path = "batches/restarts.rs"]
mod restarts;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::batch::{Assignee, Draft, End, Item, Phase, Proof, Standing, Why};
use owo_git_domain::board::Agent;
use owo_git_domain::model::AgentPolicy;
use owo_git_domain::task::{Permission, State};
use owo_git_engine::EngineError;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{
    Agreed, BatchChange, BatchStart, BatchView, SeenItem, Task, Workspace,
};
use tokio::task::JoinHandle;

fn open(home: &Path) -> Arc<Workspace> {
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let workspace = Workspace::open(Home::isolated_in(home)).unwrap();
    Arc::new(workspace.with_agents(Path::new("/no/claude"), &codex))
}

/// The service, without a window.
struct World {
    repo: TestRepo,
    ws: Arc<Workspace>,
    id: String,
    home: tempfile::TempDir,
    watch: JoinHandle<()>,
}

fn watch(ws: &Arc<Workspace>) -> JoinHandle<()> {
    let ws = Arc::clone(ws);
    tokio::spawn(async move { ws.watch_batches().await })
}

/// The words of the title tell the stand-in what to do.
fn item(id: u32, title: &str, after: &[u32]) -> Item {
    Item {
        id,
        title: title.to_owned(),
        what: String::new(),
        done_when: String::new(),
        files: Vec::new(),
        after: after.to_vec(),
        difficulty: None,
        who: Assignee {
            agent: Agent::Codex,
            route: None,
            model: None,
        },
        why: String::new(),
        check: None,
        chosen: true,
    }
}

fn draft(items: Vec<Item>) -> Draft {
    Draft {
        title: "work".to_owned(),
        request: String::new(),
        permission: Permission::Auto,
        push: false,
        at_once: 3,
        items,
    }
}

fn standing(view: &BatchView, id: u32) -> &Standing {
    let mut items = view.items.iter();
    &items.find(|one| one.item.id == id).unwrap().standing
}

fn task_of(view: &BatchView, id: u32) -> String {
    let mut items = view.items.iter();
    let item = items.find(|one| one.item.id == id).unwrap();
    item.task.as_ref().unwrap().id.clone()
}

fn code_of(view: &BatchView, id: u32) -> &str {
    match standing(view, id) {
        Standing::Held {
            why: Why::Problem { code, .. },
        } => code,
        other => panic!("{other:?}"),
    }
}

const LOOK_AT_IT: Standing = Standing::Yours { asks: false };

impl World {
    async fn new() -> Self {
        let home = tempfile::tempdir().unwrap();
        let ws = open(home.path());
        let repo = TestRepo::new();
        let mut entry = ws.add(&repo.path).await.unwrap();
        entry.agent_policy = AgentPolicy::Allow;
        let id = ws.update(entry).unwrap().id;
        let watch = watch(&ws);
        World {
            repo,
            ws,
            id,
            home,
            watch,
        }
    }

    /// Closed and opened again.
    fn reopen(&mut self) {
        self.watch.abort();
        self.ws.stop_all_tasks();
        self.ws = open(self.home.path());
        self.watch = watch(&self.ws);
    }

    async fn add(&self, items: Vec<Item>) -> BatchView {
        self.ws.new_batch(&self.id, draft(items)).await.unwrap()
    }

    async fn start(&self, view: &BatchView, item: Option<u32>) -> Result<BatchView, EngineError> {
        let start = BatchStart {
            version: view.version,
            item,
            seen: Vec::new(),
        };
        self.ws.start_batch(&self.id, &view.id, start).await
    }

    async fn begin(&self, items: Vec<Item>) -> BatchView {
        let view = self.add(items).await;
        self.start(&view, None).await.unwrap()
    }

    async fn now(&self, batch: &str) -> BatchView {
        let all = self.ws.batches(&self.id).await.unwrap();
        all.into_iter().find(|one| one.id == batch).unwrap()
    }

    async fn until(&self, batch: &str, item: u32, wanted: &Standing) -> BatchView {
        for _ in 0..1500 {
            let view = self.now(batch).await;
            if standing(&view, item) == wanted {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("{wanted:?} for {item}: {:#?}", self.now(batch).await);
    }

    async fn until_task(&self, batch: &str, item: u32) -> BatchView {
        for _ in 0..1500 {
            let view = self.now(batch).await;
            let mut items = view.items.iter();
            if items.any(|one| one.item.id == item && one.task.is_some()) {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        panic!("no task for {item}: {:#?}", self.now(batch).await);
    }

    /// Time enough for something to begin that should not.
    async fn stays(&self, batch: &str, item: u32, wanted: &Standing) -> BatchView {
        tokio::time::sleep(Duration::from_millis(600)).await;
        let view = self.now(batch).await;
        assert_eq!(standing(&view, item), wanted, "{view:#?}");
        view
    }

    async fn accept(&self, view: &BatchView, item: u32) -> Task {
        let (task, agreed) = (task_of(view, item), Agreed::default());
        let done = self
            .ws
            .accept_task(&self.id, &task, "feat: x", &[], &agreed);
        done.await.unwrap()
    }

    fn merge(&self, task: &Task) {
        let branch = &task.tree.as_ref().unwrap().branch;
        self.repo.git(&["merge", "-q", "--no-edit", branch]);
    }

    fn tasks(&self) -> usize {
        self.ws.tasks(&self.id).unwrap().len()
    }
}

#[tokio::test]
async fn nothing_happens_before_the_start() {
    let world = World::new().await;
    let view = world
        .add(vec![item(1, "make one", &[]), item(2, "make two", &[1])])
        .await;
    assert_eq!((view.phase, view.version), (Phase::New, 1));
    world.stays(&view.id, 1, &Standing::Open).await;
    assert_eq!(world.tasks(), 0);
    assert_eq!(world.repo.git(&["branch", "--list", "task/*"]), "");

    let full = Draft {
        permission: Permission::Full,
        ..draft(vec![item(1, "make", &[])])
    };
    let refused = world.ws.new_batch(&world.id, full).await.unwrap_err();
    assert_eq!(refused.code, "bad_request");
    let round = draft(vec![item(1, "a", &[2]), item(2, "b", &[1])]);
    let refused = world.ws.new_batch(&world.id, round).await.unwrap_err();
    assert_eq!(refused.code, "batch_circle");
}

#[tokio::test]
async fn two_windows_begin_each_item_once() {
    let world = World::new().await;
    let items = (1..=3).map(|id| item(id, &format!("wait {id}"), &[]));
    let view = world.add(items.collect()).await;
    let (one, other) = tokio::join!(world.start(&view, None), world.start(&view, None));
    one.unwrap();
    other.unwrap();
    for id in 1..=3 {
        world.until_task(&view.id, id).await;
    }
    world.stays(&view.id, 1, &Standing::Working).await;
    assert_eq!(world.tasks(), 3);
    let again = world.start(&view, Some(1)).await.unwrap_err();
    assert_eq!(again.code, "batch_item_begun");
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
}

#[tokio::test]
async fn an_old_page_changes_nothing() {
    let world = World::new().await;
    let view = world.add(vec![item(1, "make", &[])]).await;
    let change = || BatchChange {
        version: view.version,
        batch: draft(vec![item(1, "make it", &[]), item(2, "more", &[])]),
    };
    let (ws, id) = (&world.ws, &world.id);
    let next = ws.change_batch(id, &view.id, change()).await.unwrap();
    assert_eq!((next.version, next.items.len()), (2, 2));
    let late = ws.change_batch(id, &view.id, change()).await.unwrap_err();
    assert_eq!(late.code, "file_changed");
    let late = world.start(&view, None).await.unwrap_err();
    assert_eq!(late.code, "file_changed");
    let late = ws.remove_batch(id, &view.id, view.version).unwrap_err();
    assert_eq!(late.code, "file_changed");
    assert_eq!(world.tasks(), 0);
}

#[tokio::test]
async fn a_stop_ends_what_works_and_begins_nothing() {
    let world = World::new().await;
    let few = Draft {
        at_once: 1,
        ..draft(vec![item(1, "wait", &[]), item(2, "wait too", &[])])
    };
    let view = world.ws.new_batch(&world.id, few).await.unwrap();
    world.start(&view, None).await.unwrap();
    world.until_task(&view.id, 1).await;
    world.stays(&view.id, 2, &Standing::Queued).await;
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
    let how = End::Stopped;
    let own = Standing::Held {
        why: Why::Own { how },
    };
    world.until(&view.id, 1, &own).await;
    let stopped = Standing::Held { why: Why::Stopped };
    let view = world.stays(&view.id, 2, &stopped).await;
    assert_eq!((view.phase, world.tasks()), (Phase::Stopped, 1));

    // Goes on where it was. The first one has a task already.
    world.start(&view, None).await.unwrap();
    // "Working" is also what it says while the task is being made.
    world.until_task(&view.id, 2).await;
    world.ws.stop_batch(&world.id, &view.id).await.unwrap();
    // The list goes, the tasks stay.
    world.until(&view.id, 2, &own).await;
    let gone = world.ws.remove_batch(&world.id, &view.id, view.version);
    gone.unwrap();
    assert!(world.ws.batches(&world.id).await.unwrap().is_empty());
    assert_eq!(world.tasks(), 2);
}

#[tokio::test]
async fn a_suggested_command_runs_only_after_somebody_saw_it() {
    let world = World::new().await;
    let mut one = item(1, "make", &[]);
    one.check = Some(Proof {
        command: "true \u{202e}#".to_owned(),
        rounds: 0,
        suggested: true,
        seen: true,
    });
    let view = world.add(vec![one]).await;
    let shown = view.items[0].shown.check.clone().unwrap();
    assert_eq!(shown, "true ⟨U+202E⟩#");
    let refused = world.start(&view, None).await.unwrap_err();
    assert_eq!(refused.code, "batch_check_unseen");
    let start = |check: &str| BatchStart {
        version: view.version,
        item: None,
        seen: vec![SeenItem {
            item: 1,
            check: Some(check.to_owned()),
            ..SeenItem::default()
        }],
    };
    let (ws, id) = (&world.ws, &world.id);
    let other = ws.start_batch(id, &view.id, start("true")).await;
    assert_eq!(other.unwrap_err().code, "batch_check_unseen");
    ws.start_batch(id, &view.id, start(&shown)).await.unwrap();
    let ready = world.until(&view.id, 1, &LOOK_AT_IT).await;
    let task = ws.task(id, &task_of(&ready, 1)).unwrap();
    assert_eq!((task.state, task.push), (State::Ready, false));
    assert_eq!(task.permission, Permission::Auto);
    assert!(task.tree.is_some() && task.check.is_some());
}
