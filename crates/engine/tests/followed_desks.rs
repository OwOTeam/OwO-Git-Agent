//! What hooks add to the desks, and the lamps of all projects. The
//! conversations are invented, and no agent is started.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;

use common::TestRepo;
use common::talks::{Fixture, ago, answer, fixture, result, user};
use owo_git_domain::board::Agent;
use owo_git_domain::work::category::Category;
use owo_git_domain::work::desks::lamp::Light;
use owo_git_domain::work::desks::needs::Wish;
use owo_git_domain::work::desks::{Doing, State, Why};
use owo_git_engine::follow::{Ear, step};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Desk, DesksView, Heard, ProjectLamp};
use serde_json::{Value, json};

fn now() -> i64 {
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH);
    i64::try_from(since.unwrap().as_millis()).unwrap()
}

impl Fixture {
    async fn follow(&self) {
        self.workspace.listen(7).unwrap();
        self.workspace.follow(&self.id, true).await.unwrap();
    }

    /// A message of a hook, so many seconds ago.
    async fn hook(&self, before: i64, event: &str, more: Value) {
        let folder = self.repo.path.clone();
        let mut message = json!({ "hook_event_name": event, "session_id": "a", "cwd": folder });
        let fields = more.as_object().unwrap().clone();
        message.as_object_mut().unwrap().extend(fields);
        let at = now() - before * 1000;
        let step = step(Agent::Claude, message.to_string().as_bytes(), at).unwrap();
        let ear = Ear::find(&Home::isolated_in(self.home.path())).unwrap();
        assert_eq!(self.workspace.hear_step(&ear.key, step).await, Heard::Kept);
    }

    async fn view(&self) -> DesksView {
        self.workspace.desks(&self.id, &ago(300)).await.unwrap()
    }

    async fn desk(&self) -> Desk {
        let desks = self.view().await.desks;
        desks.into_iter().find(|desk| desk.id == "a").unwrap()
    }

    async fn lamps(&self) -> Vec<ProjectLamp> {
        self.workspace.lamps().await.unwrap()
    }
}

/// Runs a test, by the records.
fn tests() -> Value {
    let input = json!({ "command": "cargo test", "description": "Try all" });
    json!({ "tool_name": "Bash", "tool_use_id": "t", "tool_input": input })
}

async fn at_work() -> Fixture {
    let it = fixture().await;
    let input = tests()["tool_input"].clone();
    let events = [user(5, json!("Do it")), answer(4, "t", "Bash", input)];
    it.claude("a", "[WIP] Export", &events);
    it.open("a", "busy");
    it
}

fn last(desk: &Desk) -> (State, Doing) {
    let last = desk.spells.last().unwrap();
    assert_eq!(last.to, None);
    (last.state, last.doing.clone())
}

#[tokio::test]
async fn a_desk_waits_until_the_user_says_that_it_was_answered() {
    let it = at_work().await;
    let desk = it.desk().await;
    assert!(!desk.live && !it.view().await.followed);
    it.follow().await;
    it.hook(20, "PreToolUse", tests()).await;
    let desk = it.desk().await;
    let (note, category) = ("Try all".to_owned(), Category::Test);
    // The records have the words, the hook says that it is still so.
    let runs = (State::Working, Doing::Runs { note, category });
    assert_eq!((desk.live, last(&desk)), (true, runs.clone()));

    let news = it.workspace.follow_news(None).await.number;
    it.hook(10, "PermissionRequest", tests()).await;
    assert_eq!(
        it.workspace.follow_news(Some(news)).await.projects,
        [&it.id[..]]
    );
    let desk = it.desk().await;
    let (note, category) = (String::new(), Category::Test);
    let about = Box::new(Doing::Runs { note, category });
    let asked = Doing::AskedYou {
        about: about.clone(),
    };
    assert_eq!(last(&desk), (State::YourTurn, asked));
    let needs = it.view().await.needs;
    assert_eq!(needs[0].wish, Wish::Unanswered { about });
    let lamps = it.lamps().await;
    assert_eq!(
        (lamps[0].lamp.light, lamps[0].lamp.others),
        (Light::Waits, 0)
    );

    let since = desk.spells.last().unwrap().from;
    let answer = |since| it.workspace.was_answered(&it.id, Agent::Claude, "a", since);
    assert!(!answer(since - 1).unwrap());
    assert!(answer(since).unwrap());
    assert_eq!(last(&it.desk().await), runs);
    assert!(it.view().await.needs.is_empty());
    assert_eq!(it.lamps().await[0].lamp.light, Light::Works);
    assert!(!answer(since).unwrap());
}

#[tokio::test]
async fn a_lamp_is_on_as_long_as_somebody_works() {
    let it = at_work().await;
    // Nobody follows this project, but its conversations may be read.
    let lamps = it.lamps().await;
    assert_eq!(lamps.len(), 1);
    let lamp = &lamps[0].lamp;
    assert_eq!((&lamps[0].project, &lamp.id[..]), (&it.id, "a"));
    assert_eq!((lamp.light, lamp.back_at), (Light::Works, None));
    // The whole turn counts, not only its last step.
    assert!(now() / 1000 - lamp.since >= 5 * 60);

    it.follow().await;
    it.hook(3, "UserPromptSubmit", json!({})).await;
    it.hook(2, "StopFailure", json!({ "error": "rate_limit" }))
        .await;
    let (why, what) = (Why::Limit, String::new());
    assert_eq!(
        last(&it.desk().await),
        (State::Failed, Doing::Broke { why, what })
    );
    assert_eq!(it.lamps().await[0].lamp.light, Light::Limit);
    it.hook(1, "UserPromptSubmit", json!({})).await;
    assert_eq!(it.lamps().await[0].lamp.light, Light::Works);
    it.hook(0, "Stop", json!({})).await;
    assert_eq!(it.lamps().await, []);
}

#[tokio::test]
async fn somebody_who_was_closed_by_force_does_not_work() {
    let it = at_work().await;
    it.follow().await;
    it.hook(30, "PreToolUse", tests()).await;
    assert!(it.desk().await.live);
    // Its file is gone, and no hook has said so.
    std::fs::remove_file(it.home.path().join("agents/claude/sessions/a.json")).unwrap();
    let desk = it.desk().await;
    assert!(!desk.live);
    assert_eq!(last(&desk), (State::Unclear, Doing::CutOff));
    assert_eq!(it.lamps().await, []);
}

#[tokio::test]
async fn each_conversation_lights_only_its_own_project() {
    let it = at_work().await;
    let other = TestRepo::new();
    other.write("a.txt", "a");
    other.commit("feat: start");
    let id = it.workspace.add(&other.path).await.unwrap().id;
    assert_eq!(it.lamps().await.len(), 1);
    // It works in a folder that belongs to the other one, but lies elsewhere.
    let trees = tempfile::tempdir().unwrap();
    let tree = trees.path().join("tree");
    other.git(&["worktree", "add", "-q", tree.to_str().unwrap()]);
    let mut ask = user(1, json!("Look at it"));
    ask["cwd"] = json!(tree);
    let name: String = tree
        .to_string_lossy()
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect();
    let file = Path::new("claude/projects").join(name).join("b.jsonl");
    it.write(&file, &[ask]);
    it.open("b", "busy");
    let lamps = it.lamps().await;
    let lit: Vec<(&str, &str)> = lamps
        .iter()
        .map(|lamp| (&lamp.project[..], &lamp.lamp.id[..]))
        .collect();
    assert_eq!(lit, [(&it.id[..], "a"), (&id[..], "b")]);
    // An old conversation is not even opened.
    let done = [user(900, json!("Do it")), result(890, "x", "ok")];
    it.claude("old", "Old", &done);
    assert_eq!(it.lamps().await.len(), 2);
    // Nothing is read without a consent.
    let mut settings = it.workspace.settings();
    settings.read_claude = Some(false);
    it.workspace.save_settings(settings).unwrap();
    assert_eq!(it.lamps().await, []);
}
