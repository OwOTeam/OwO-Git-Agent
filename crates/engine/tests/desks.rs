//! The desks, read from invented conversations.
#![allow(clippy::unwrap_used)]

mod common;

use common::talks::{Fixture, ago, answer, begin, fixture, notice, result, user};
use owo_git_domain::board::Agent;
use owo_git_domain::model::Settings;
use owo_git_domain::time::{rfc3339, seconds};
use owo_git_domain::work::category::Category;
use owo_git_domain::work::desks::events::Kind;
use owo_git_domain::work::desks::needs::Wish;
use owo_git_domain::work::desks::{Doing, State, Why};
use owo_git_engine::workspace::{Desk, DeskPage, DesksView};
use serde_json::{Value, json};

const EXPORT: &str =
    "Write the list of customers into a file that a spreadsheet can read, with a test for it.";
const PAGING: &str =
    "Show the customers in pages of fifty, and keep the page when somebody comes back to it.";
const LOOK: &str =
    "Look for every place where the list of customers is printed, and name the files.";
const NEWS: &str =
    "The export is written and its test passes. Not tried: a list of more than ten thousand.";

/// Words that end a turn.
fn says(at: i64, id: &str, text: &str) -> Value {
    let mut event = answer(at, id, "", Value::Null);
    event["message"]["content"][0]["text"] = json!(text);
    event
}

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

fn at<'a>(view: &'a DesksView, id: &str) -> &'a Desk {
    view.desks.iter().find(|desk| desk.id == id).unwrap()
}

fn last(view: &DesksView, id: &str) -> (State, Doing) {
    let last = at(view, id).spells.last().unwrap();
    assert_eq!(last.to, None);
    (last.state, last.doing.clone())
}

/// One that leads, two conversations that it started, a helper, and one that
/// has nothing to do with them.
fn team(it: &Fixture) {
    let start = |title: &str, prompt: &str| json!({ "title": title, "prompt": prompt });
    let tell =
        json!({ "to": "local_export", "message": "Then try it with a very long list, please." });
    it.claude(
        "lead",
        "[WIP-PM] Customers",
        &[
            user(90, json!("Bring the customers to 2.0")),
            answer(
                88,
                "s1",
                "mcp__ccd_session__start_session",
                start("Export", EXPORT),
            ),
            result(88, "s1", "Started local_export."),
            answer(
                87,
                "s2",
                "mcp__ccd_session__start_session",
                start("Paging", PAGING),
            ),
            result(87, "s2", "Started local_paging."),
            answer(
                80,
                "h1",
                "Agent",
                json!({ "description": "Find the lists", "prompt": LOOK }),
            ),
            result(60, "h1", "Three files."),
            user(
                50,
                json!(format!(
                    "<cross-session-message from=\"local_export\">{NEWS}</cross-session-message>"
                )),
            ),
            answer(49, "m1", "SendMessage", tell),
            result(49, "m1", "ok"),
            says(48, "e1", "Both are on their way."),
        ],
    );
    it.open("lead", "idle");
}

#[tokio::test]
async fn a_team_sits_around_the_one_that_leads() {
    let it = fixture().await;
    it.repo.write("export.rs", "x");
    it.repo.commit("feat: start");
    it.repo.git(&["switch", "-q", "-c", "export"]);
    it.repo.write("export.rs", "y");
    it.repo.commit("feat: export the list");
    let commit = it.repo.head();
    it.repo.git(&["switch", "-q", "main"]);
    it.repo
        .git(&["merge", "-q", "--no-ff", "-m", "Merge the export", "export"]);

    team(&it);
    let committed = format!("[export {}] feat: export the list", &commit[..7]);
    let save = json!({ "command": "git commit -m x", "description": "Save it" });
    it.claude(
        "export",
        "[WIP-Dev] Export",
        &[
            user(88, json!(format!("From another session:\n\n{EXPORT}"))),
            answer(70, "x1", "Bash", save),
            result(70, "x1", &committed),
            answer(
                52,
                "x2",
                "SendMessage",
                json!({ "to": "local_lead", "message": NEWS }),
            ),
            result(52, "x2", "ok"),
            says(51, "x3", "It is written."),
        ],
    );
    let plan = json!({ "todos": [
        { "content": "Count", "status": "completed" },
        { "content": "Turn the pages", "status": "in_progress" },
        { "content": "Test", "status": "pending" }] });
    let page = it.file("page.rs");
    it.claude(
        "paging",
        "[WIP-Dev] Paging",
        &[
            user(87, json!(format!("From another session:\n\n{PAGING}"))),
            answer(86, "y1", "TodoWrite", plan),
            result(86, "y1", "ok"),
            answer(1, "y2", "Edit", json!({ "file_path": page })),
            result(1, "y2", "ok"),
        ],
    );
    it.open("paging", "busy");
    let mut looks = [
        user(80, json!(LOOK)),
        answer(70, "z1", "Read", json!({ "file_path": "/x" })),
        says(60, "z2", "Three files."),
    ];
    for event in &mut looks {
        event["isSidechain"] = json!(true);
    }
    let helper = it.place().join("lead/subagents/agent-h7.jsonl");
    it.write(&helper, &looks);
    let about = json!({ "agentType": "Explore", "description": "Find the lists" });
    it.write(&helper.with_file_name("agent-h7.meta.json"), &[about]);
    it.claude(
        "alone",
        "Print it",
        &[
            user(30, json!("Print the list")),
            says(29, "w1", "A4 or A5?"),
        ],
    );
    it.open("alone", "idle");

    let view = it.desks().await;
    let ids: Vec<_> = view.desks.iter().map(|desk| &desk.id[..]).collect();
    assert_eq!(ids, ["lead", "export", "paging", "lead:h7", "alone"]);
    let lead = at(&view, "lead");
    assert_eq!((lead.leads, lead.role.as_deref()), (true, Some("PM")));
    for id in ["export", "paging", "lead:h7"] {
        assert_eq!(at(&view, id).chief.as_deref(), Some("lead"), "{id}");
    }
    assert_eq!(at(&view, "alone").chief, None);
    // It has said its words, and one of the two is still at work.
    assert_eq!(
        last(&view, "lead"),
        (State::Working, Doing::Watches { count: 1 })
    );
    // It has said its words, but its title says that the work goes on.
    assert_eq!(last(&view, "export"), (State::Halted, Doing::Unfinished));
    assert_eq!(at(&view, "export").branch.as_deref(), Some("export"));
    let edits = Doing::Edits {
        path: "page.rs".to_owned(),
    };
    assert_eq!(last(&view, "paging"), (State::Working, edits));
    let spell = at(&view, "paging").spells.last().unwrap();
    assert_eq!(
        (spell.step.as_deref(), spell.steps),
        (Some("Turn the pages"), Some((1, 3)))
    );
    assert_eq!(last(&view, "lead:h7"), (State::Done, Doing::Finished));
    assert_eq!(at(&view, "lead:h7").title, "Find the lists");
    let text = "A4 or A5?".to_owned();
    let asked = Doing::Asked { text: text.clone() };
    assert_eq!(last(&view, "alone"), (State::YourTurn, asked));
    let needs: Vec<_> = view
        .needs
        .iter()
        .map(|need| (&need.who[..], &need.wish))
        .collect();
    assert_eq!(needs, [("alone", &Wish::Question { text })]);

    let passed: Vec<_> = view
        .events
        .iter()
        .map(|event| {
            (
                event.kind,
                &event.from[..],
                event.to.as_deref().unwrap_or(""),
            )
        })
        .collect();
    let merged = passed.iter().position(|(kind, ..)| *kind == Kind::Merged);
    assert_eq!(passed[merged.unwrap()], (Kind::Merged, "export", "lead"));
    let passed: Vec<_> = passed
        .into_iter()
        .filter(|(kind, ..)| *kind != Kind::Merged)
        .collect();
    let wanted = [
        (Kind::HandedOut, "lead", "export"),
        (Kind::HandedOut, "lead", "paging"),
        (Kind::HandedOut, "lead", "lead:h7"),
        (Kind::Returned, "lead:h7", "lead"),
        (Kind::Told, "export", "lead"),
        (Kind::Told, "lead", "export"),
        (Kind::Asked, "alone", ""),
    ];
    assert_eq!(passed, wanted);

    // The words are only for whoever opens a desk.
    let text = serde_json::to_string(&view).unwrap();
    for words in [
        "spreadsheet",
        "ten thousand",
        "on their way",
        "very long list",
    ] {
        assert!(!text.contains(words), "{words}: {text}");
    }
    let page = it.page("export").await;
    assert!(page.task.ends_with(EXPORT), "{}", page.task);
    assert_eq!(page.said.last().unwrap().text, "It is written.");
    assert_eq!(page.letters["x2"], NEWS);
    assert_eq!(
        page.letters["m1"],
        "Then try it with a very long list, please."
    );
    assert_eq!(page.commits[0].subject, "feat: export the list");
    let page = it.page("lead:h7").await;
    assert_eq!((&page.task[..], page.said.len()), (LOOK, 1));
    assert_eq!(it.page("alone").await.task, "");
}

#[tokio::test]
async fn only_what_nobody_else_can_do_is_for_the_user() {
    let it = fixture().await;
    let secret = format!("ghp_{}", "0123456789abcdefghij");
    let question = json!({ "questions": [{ "question": format!("Is {secret} the right key?"),
        "header": "Key", "multiSelect": false, "options": [
            { "label": "Yes", "description": "Go on" }, { "label": "No", "description": "Stop" }] }] });
    it.claude(
        "asks",
        "Sign in",
        &[
            user(20, json!("Sign in")),
            answer(10, "q1", "AskUserQuestion", question.clone()),
        ],
    );
    it.open("asks", "idle");
    let mut events = vec![user(40, json!("Build it"))];
    events.extend(begin(30, "b1", "make", "Build the package"));
    events.push(says(29, "b2", "It is being built."));
    events.push(notice(20, "b1", "failed"));
    it.claude("builds", "Build", &events);
    it.open("builds", "idle");

    let view = it.desks().await;
    let what = "Build the package".to_owned();
    let failed = Wish::Failed {
        cause: Why::Unknown,
        what: what.clone(),
    };
    let text = "Is ••• the right key?".to_owned();
    let wanted = [("builds", failed), ("asks", Wish::Question { text })];
    let needs: Vec<_> = view
        .needs
        .iter()
        .map(|need| (&need.who[..], need.wish.clone()))
        .collect();
    assert_eq!(needs, wanted);
    assert_eq!(
        last(&view, "builds"),
        (
            State::Failed,
            Doing::Broke {
                why: Why::Unknown,
                what
            }
        )
    );

    // With an answer it goes on, although the program says nothing of an error.
    let mut answered = result(5, "q1", "Your questions have been answered.");
    answered["toolUseResult"] =
        json!({ "questions": question["questions"], "answers": { "Is it?": "Yes" } });
    it.claude(
        "asks",
        "Sign in",
        &[
            user(20, json!("Sign in")),
            answer(10, "q1", "AskUserQuestion", question),
            answered,
            says(4, "q2", "Signed in."),
        ],
    );
    let view = it.desks().await;
    assert_eq!(last(&view, "asks"), (State::Done, Doing::Finished));
    let asked = view.needs.iter().find(|need| need.who == "asks").unwrap();
    // A second can pass between two lines of the record.
    assert!((300..=301).contains(&(asked.to.unwrap() - asked.from)));
}

#[tokio::test]
async fn a_command_that_waited_in_the_line_shows_it_later() {
    let it = fixture().await;
    let mut events = vec![user(60, json!("Test it"))];
    events.extend(begin(
        50,
        "t1",
        "owo-git-agent queue -- cargo test",
        "Test the engine",
    ));
    events.push(says(49, "t2", "The tests wait."));
    events.push(notice(20, "t1", "completed"));
    events.push(says(19, "t3", "They pass."));
    it.claude("tests", "Test", &events);
    it.open("tests", "idle");
    let asked = seconds(&ago(50)).unwrap();
    let run = json!({ "at": asked, "digest": "d", "importance": "normal",
        "waited": 600, "took": 1200, "end": "passed" });
    let runs = it.home.path().join("queue/runs");
    std::fs::create_dir_all(&runs).unwrap();
    let month = format!("{}.jsonl", &rfc3339(asked)[..7]);
    std::fs::write(runs.join(month), format!("{run}\n")).unwrap();

    let view = it.desks().await;
    let desk = at(&view, "tests");
    let states: Vec<_> = desk.spells.iter().map(|spell| spell.state).collect();
    assert_eq!(
        states[states.len() - 3..],
        [State::InLine, State::Working, State::Done]
    );
    let item = &desk.items[0];
    assert_eq!(item.category, Some(Category::Test));
    assert_eq!(item.line.map(|(from, to)| to.unwrap() - from), Some(600));
}

#[tokio::test]
async fn nothing_is_read_without_permission() {
    let it = fixture().await;
    team(&it);
    assert_eq!(it.desks().await.desks.len(), 1);
    it.workspace.save_settings(Settings::default()).unwrap();
    let view = it.desks().await;
    assert_eq!(
        (view.desks, view.events, view.needs),
        (vec![], vec![], vec![])
    );
    let page = it
        .workspace
        .desk(&it.id, Agent::Claude, "lead", &ago(300))
        .await;
    assert_eq!(page.unwrap_err().code, "unknown_talk");
    let wrong = it.workspace.desks(&it.id, "yesterday").await;
    assert_eq!(wrong.unwrap_err().code, "bad_request");
}
