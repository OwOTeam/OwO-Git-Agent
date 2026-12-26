//! What hooks add to the desks, and the lamps of all projects. The
//! conversations are invented, and no agent is started.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::{Path, PathBuf};

use common::TestRepo;
use common::follow::{last, now};
use common::talks::{Fixture, ago, answer, fixture, place_of, result, user};
use owo_git_domain::board::Agent;
use owo_git_domain::work::category::Category;
use owo_git_domain::work::desks::lamp::Light;
use owo_git_domain::work::desks::needs::Wish;
use owo_git_domain::work::desks::{Doing, State, Why};
use owo_git_engine::true_path::true_path;
use serde_json::{Value, json};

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
    assert_eq!(it.listed("a").await, None);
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
    // Claude Code names it without links.
    let tree = true_path(trees.path()).unwrap().join("tree");
    other.git(&["worktree", "add", "-q", tree.to_str().unwrap()]);
    let mut ask = user(1, json!("Look at it"));
    ask["cwd"] = json!(tree);
    it.write(&place_of(&tree).join("b.jsonl"), &[ask]);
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

/// Somebody works in a further work tree, and no command of Git can answer any
/// more. A lamp is asked for every few seconds, all day long.
async fn is_lit_without_git(named: impl Fn(&Path) -> PathBuf) {
    let it = fixture().await;
    it.repo.write("src/a.rs", "x");
    it.repo.commit("feat: a");
    let trees = tempfile::tempdir().unwrap();
    let tree = true_path(trees.path()).unwrap().join("tree");
    it.repo
        .git(&["worktree", "add", "-q", tree.to_str().unwrap()]);
    let mut ask = user(6, json!("Do it"));
    ask["cwd"] = json!(tree);
    // The desks ask Git whether there is such a commit.
    let commit = json!({ "command": "git commit -m 'feat: sort'" });
    let file = named(&tree).join("src").join("a.rs");
    let events = [
        ask,
        answer(5, "c", "Bash", commit),
        result(5, "c", "[tree 1234567] feat: sort\n 1 file changed"),
        // After three minutes without an end, it would count as silent.
        answer(1, "e", "Edit", json!({ "file_path": file })),
    ];
    it.write(&place_of(&tree).join("b.jsonl"), &events);
    it.open("b", "busy");
    std::fs::write(it.repo.path.join(".git").join("config"), "[").unwrap();
    assert!(it.workspace.desks(&it.id, &ago(300)).await.is_err());
    let lamps = it.lamps().await;
    let lamp = &lamps[0];
    assert_eq!((&lamp.project, &lamp.lamp.id[..]), (&it.id, "b"));
    let path = "src/a.rs".to_owned();
    assert_eq!(
        (lamp.lamp.light, &lamp.lamp.doing),
        (Light::Works, &Doing::Edits { path })
    );
}

#[tokio::test]
async fn a_lamp_does_not_need_git() {
    is_lit_without_git(Path::to_path_buf).await;
}

/// On macOS, `/tmp` is such a link.
#[cfg(unix)]
#[tokio::test]
async fn a_lamp_knows_a_folder_that_a_link_leads_to() {
    is_lit_without_git(|tree| {
        let link = tree.with_file_name("link");
        std::os::unix::fs::symlink(tree, &link).unwrap();
        link
    })
    .await;
}

#[tokio::test]
async fn the_record_can_start_and_end_a_turn_between_hooks() {
    use common::talks::find;
    use owo_git_domain::time::rfc3339_exact;

    let it = fixture().await;
    let input = json!({ "todos": [
        { "content": "Look", "status": "completed" },
        { "content": "Sort", "status": "in_progress" },
        { "content": "Check", "status": "pending" }
    ] });
    let mut events = vec![
        user(5, json!("Do it")),
        answer(4, "plan", "TodoWrite", input),
        result(4, "plan", "ok"),
    ];
    it.claude("a", "Sort", &events);
    it.open("a", "busy");
    it.follow().await;
    let second = (now() / 1000 - 4) * 1000;
    let stop = second + 100;
    it.hook_of(Agent::Claude, "a", stop, "Stop", json!({}))
        .await;
    assert_eq!(
        last(&it.desk().await),
        (State::Halted, Doing::Left { steps: 2 })
    );
    assert_eq!(
        find(&it.work().await, "a").outcome.as_ref().unwrap().doing,
        Doing::Left { steps: 2 }
    );

    let mut last_words = answer(0, "last-words", "", Value::Null);
    last_words["timestamp"] = json!(rfc3339_exact(second));
    let mut reply = user(0, json!("Please continue"));
    reply["timestamp"] = json!(rfc3339_exact(stop + 100));
    events.extend([last_words, reply]);
    it.claude("a", "Sort", &events);
    assert_eq!(last(&it.desk().await).0, State::Working);
    assert_eq!(find(&it.work().await, "a").outcome, None);
    assert_eq!(it.lamps().await[0].lamp.light, Light::Works);

    it.hook_of(
        Agent::Claude,
        "a",
        stop + 200,
        "UserPromptSubmit",
        json!({}),
    )
    .await;
    let mut interrupted = user(0, json!("[Request interrupted by user]"));
    interrupted["timestamp"] = json!(rfc3339_exact(stop + 300));
    events.push(interrupted);
    it.claude("a", "Sort", &events);
    assert_eq!(last(&it.desk().await), (State::Halted, Doing::Stopped));
    assert!(it.lamps().await.is_empty());
}
