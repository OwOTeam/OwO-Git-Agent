//! A long conversation goes on in a new record. Every view shows it as one.
#![allow(clippy::unwrap_used)]

mod common;

use std::sync::Arc;

use common::talks::{Fixture, ago, answer, begin, find, fixture, notice, result, user};
use owo_git_domain::board::Agent;
use owo_git_domain::work::desks::State;
use owo_git_domain::work::desks::events::Kind;
use owo_git_domain::work::desks::needs::Wish;
use owo_git_domain::work::links::How;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Desk, DeskPage, DesksView, Workspace};
use serde_json::{Value, json};

const TITLE: &str = "[WIP-PM] Customers";
const EXPORT: &str =
    "Write the list of customers into a file that a spreadsheet can read, with a test for it.";
const NEWS: &str =
    "The export is written and its test passes. Not tried: a list of more than ten thousand.";
const LOOK: &str =
    "Look for every place where the list of customers is printed, and name the files.";

impl Fixture {
    async fn desks(&self) -> DesksView {
        self.workspace.desks(&self.id, &ago(300)).await.unwrap()
    }

    async fn page(&self, actor: &str) -> DeskPage {
        let since = ago(300);
        let page = self.workspace.desk(&self.id, Agent::Claude, actor, &since);
        page.await.unwrap()
    }
}

fn ids(view: &DesksView) -> Vec<&str> {
    view.desks.iter().map(|desk| &desk.id[..]).collect()
}

fn at<'a>(view: &'a DesksView, id: &str) -> &'a Desk {
    view.desks.iter().find(|desk| desk.id == id).unwrap()
}

fn says(at: i64, id: &str, text: &str) -> Value {
    let mut event = answer(at, id, "", Value::Null);
    event["message"]["content"][0]["text"] = json!(text);
    event
}

/// What the old record has: one that leads, with a helper and a conversation
/// that it started. The second part is what the new record begins with.
fn begun(it: &Fixture) -> (Vec<Value>, Vec<Value>) {
    let export = json!({ "title": "Export", "prompt": EXPORT });
    let first = vec![
        user(90, json!("Bring the customers to 2.0")),
        answer(88, "s1", "mcp__ccd_session__start_session", export),
        result(88, "s1", "Started local_export."),
        answer(
            80,
            "h1",
            "Agent",
            json!({ "description": "Find the lists", "prompt": LOOK }),
        ),
        result(60, "h1", "Three files."),
        user(
            58,
            json!(format!(
                "<cross-session-message from=\"local_export\">{NEWS}</cross-session-message>"
            )),
        ),
    ];
    let shared = vec![
        user(55, json!("Then the pages")),
        says(50, "e1", "They come next."),
    ];
    let mut looks = [user(80, json!(LOOK)), says(60, "z2", "Three files.")];
    for event in &mut looks {
        event["isSidechain"] = json!(true);
    }
    let helper = it.place().join("old/subagents/agent-h7.jsonl");
    it.write(&helper, &looks);
    let about = json!({ "agentType": "Explore", "description": "Find the lists" });
    it.write(&helper.with_file_name("agent-h7.meta.json"), &[about]);
    let news = json!({ "to": "local_old", "message": NEWS });
    it.claude(
        "export",
        "[WIP-Dev] Export",
        &[
            user(87, json!(format!("From another session:\n\n{EXPORT}"))),
            answer(59, "x1", "SendMessage", news),
            result(59, "x1", "ok"),
            says(57, "x2", "It is written."),
        ],
    );
    (first, shared)
}

#[tokio::test]
async fn a_conversation_that_goes_on_in_a_new_record_keeps_its_desk() {
    let it = fixture().await;
    let (first, shared) = begun(&it);
    // The last words in the old record get no answer there.
    let last = user(45, json!("Go on in a new one"));
    it.claude("old", TITLE, &[&first[..], &shared, &[last]].concat());
    let question = json!({ "questions": [{ "question": "Fifty on each page?", "header": "Pages",
        "multiSelect": false, "options": [
            { "label": "Yes", "description": "Fifty" }, { "label": "No", "description": "All" }] }] });
    let own = [
        user(40, json!("Go on")),
        answer(30, "q1", "AskUserQuestion", question),
    ];
    it.claude("new", TITLE, &[&shared[..], &own].concat());
    it.open("new", "idle");

    let view = it.desks().await;
    let mut all = ids(&view);
    assert_eq!(all[0], "new");
    all.sort_unstable();
    assert_eq!(all, ["export", "new", "old:h7"]);
    let lead = at(&view, "new");
    assert_eq!((&lead.before, lead.leads), (&vec!["old".to_owned()], true));
    // The day begins in the old record, and nothing of it is there twice.
    assert_eq!(lead.asked.len(), 5);
    assert!(lead.spells[0].from <= lead.asked[0]);
    assert!(
        lead.spells
            .windows(2)
            .all(|two| two[0].to == Some(two[1].from))
    );
    for id in ["export", "old:h7"] {
        assert_eq!(at(&view, id).chief.as_deref(), Some("new"), "{id}");
    }
    // Whoever knows only the old id still reaches it.
    let passed: Vec<_> = view
        .events
        .iter()
        .filter(|event| event.kind != Kind::Asked)
        .map(|event| (event.kind, &event.from[..], event.to.as_deref()))
        .collect();
    assert_eq!(
        passed,
        [
            (Kind::HandedOut, "new", Some("export")),
            (Kind::HandedOut, "new", Some("old:h7")),
            (Kind::Returned, "old:h7", Some("new")),
            (Kind::Told, "export", Some("new")),
        ]
    );
    let text = "Fifty on each page?".to_owned();
    let needs = view.needs.iter().map(|need| (&need.who[..], &need.wish));
    let needs: Vec<_> = needs.collect();
    assert_eq!(needs, [("new", &Wish::Question { text })]);

    let page = it.page("old").await;
    let said: Vec<_> = page.said.iter().map(|quote| &quote.text[..]).collect();
    assert_eq!(said, ["They come next."]);
    assert_eq!(page.letters["x1"], NEWS);
    let new = it.page("new").await;
    let [page, new] = [page, new].map(|page| serde_json::to_value(page).unwrap());
    assert_eq!(page, new);

    // The list and the map have it once, too, and know it by both ids.
    let work = it.work().await;
    let mut all: Vec<_> = work.actors.iter().map(|one| &one.actor.id[..]).collect();
    all.sort_unstable();
    assert_eq!(all, ["export", "new", "old:h7"]);
    let whole = find(&work, "new");
    assert_eq!(
        (&whole.before, &whole.actor.parent),
        (&vec!["old".to_owned()], &None)
    );
    let page = it.of("old").await;
    assert_eq!(page, it.of("new").await);
    assert_eq!((&page.actor, page.goal.is_empty()), (whole, false));
}

#[tokio::test]
async fn a_fork_has_a_desk_of_its_own() {
    let it = fixture().await;
    let (first, shared) = begun(&it);
    let more = [
        user(45, json!("Now")),
        says(44, "e2", "The pages are there."),
    ];
    it.claude("old", TITLE, &[&first[..], &shared, &more].concat());
    let own = [
        user(40, json!("Another way")),
        says(30, "f1", "It has columns now."),
    ];
    it.claude("new", TITLE, &[&shared[..], &own].concat());

    let view = it.desks().await;
    let mut all = ids(&view);
    all.sort_unstable();
    assert_eq!(all, ["export", "new", "old", "old:h7"]);
    let fork = at(&view, "new");
    assert_eq!((fork.before.len(), fork.asked.len()), (0, 1));
    assert_eq!(at(&view, "export").chief.as_deref(), Some("old"));
    let page = it.page("new").await;
    let said: Vec<_> = page.said.iter().map(|quote| &quote.text[..]).collect();
    assert_eq!(said, ["It has columns now."]);

    let work = it.work().await;
    let parent = find(&work, "new").actor.parent.clone().unwrap();
    assert_eq!((&parent.actor[..], parent.how), ("old", How::Copy));
    assert_eq!(find(&work, "old").actor.parent, None);
}

/// Everything that is said about everybody. The program that has looked before
/// remembers what it has read, and one that starts now does not.
async fn both_say(it: &Fixture, step: &str) -> DesksView {
    let since = ago(300);
    let fresh = Arc::new(Workspace::open(Home::isolated_in(it.home.path())).unwrap());
    let mut answers = Vec::new();
    for workspace in [&it.workspace, &fresh] {
        let view = workspace.desks(&it.id, &since).await.unwrap();
        let mut pages = Vec::new();
        for Desk { agent, id, .. } in &view.desks {
            let page = workspace.desk(&it.id, *agent, id, &since).await.unwrap();
            pages.push(serde_json::to_value(page).unwrap());
        }
        answers.push((serde_json::to_value(view).unwrap(), pages));
    }
    assert_eq!(answers[0], answers[1], "{step}");
    it.desks().await
}

fn state(view: &DesksView, id: &str) -> State {
    at(view, id).spells.last().unwrap().state
}

#[tokio::test]
async fn a_look_that_goes_on_says_the_same_as_a_fresh_start() {
    let it = fixture().await;
    let build = |at: i64, id: &str| begin(at, id, "make", "Build the package");
    let mut old = vec![user(90, json!("Bring the customers to 2.0"))];
    old.extend(build(88, "b1"));
    old.push(says(87, "e1", "It is being built."));
    it.claude("old", TITLE, &old);
    it.open("old", "idle");
    let view = both_say(&it, "the first look").await;
    assert_eq!(at(&view, "old").items.len(), 1);

    // It grows: the build fails, and passes the second time.
    old.push(notice(80, "b1", "failed"));
    it.claude("old", TITLE, &old);
    let view = both_say(&it, "a build failed").await;
    assert_eq!(state(&view, "old"), State::Failed);
    old.push(user(78, json!("Try again")));
    old.extend(build(77, "b2"));
    let shared = [
        says(76, "e2", "Once more."),
        notice(70, "b2", "completed"),
        user(69, json!("Good. And the lists?")),
        says(68, "e3", "I send somebody."),
    ];
    old.extend(shared.clone());
    it.claude("old", TITLE, &old);
    let view = both_say(&it, "the second build passed").await;
    // Nothing is left but the mark in its title.
    assert_eq!(state(&view, "old"), State::Halted);

    // It goes on in a second record.
    let mut new = shared.to_vec();
    new.extend([user(60, json!("Go on")), says(59, "n1", "I go on.")]);
    it.claude("new", TITLE, &new);
    it.open("new", "busy");
    let view = both_say(&it, "a second record").await;
    assert_eq!(ids(&view), ["new"]);
    assert_eq!(at(&view, "new").before, ["old"]);

    // It gets a helper, whose record grows as well.
    let call = json!({ "description": "Find the lists", "prompt": LOOK });
    new.push(user(50, json!("Send somebody")));
    new.push(answer(49, "h1", "Agent", call));
    it.claude("new", TITLE, &new);
    let helper = it.place().join("new/subagents/agent-h7.jsonl");
    let mut looks = vec![
        user(49, json!(LOOK)),
        answer(48, "z1", "Read", json!({ "file_path": "/x" })),
        says(5, "z2", "Three files."),
    ];
    for event in &mut looks {
        event["isSidechain"] = json!(true);
    }
    it.write(&helper, &looks[..2]);
    let view = both_say(&it, "a helper").await;
    assert_eq!(at(&view, "new:h7").chief.as_deref(), Some("new"));
    it.write(&helper, &looks);
    new.push(result(4, "h1", "Three files."));
    new.push(says(3, "n2", "There are three."));
    it.claude("new", TITLE, &new);
    let view = both_say(&it, "the helper is done").await;
    assert_eq!(state(&view, "new:h7"), State::Done);
}
