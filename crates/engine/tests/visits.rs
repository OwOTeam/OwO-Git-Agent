//! Agents outside of the program: who is listed, and who is turned away.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;

use common::TestRepo;
use owo_git_domain::model::AiPolicy;
use owo_git_domain::visits::Visitor;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Caller, VisitsChange, Whereabouts, Workspace};
use serde_json::{Value, json};

struct Fixture {
    repo: TestRepo,
    workspace: Arc<Workspace>,
    id: String,
    home: tempfile::TempDir,
}

fn open(home: &Path) -> Arc<Workspace> {
    Arc::new(Workspace::open(Home::isolated_in(home)).unwrap())
}

async fn fixture() -> Fixture {
    let home = tempfile::tempdir().unwrap();
    let workspace = open(home.path());
    let repo = TestRepo::new();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.name = "shop".into();
    entry.ai_policy = AiPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    Fixture {
        repo,
        workspace,
        id,
        home,
    }
}

fn claude() -> Caller {
    Caller::Outside(Visitor::new("one", "claude-code", ""))
}

impl Fixture {
    fn here(&self) -> Value {
        json!({ "folder": self.repo.path })
    }

    async fn uses(&self, caller: &Caller, tool: &str) -> Result<String, &'static str> {
        let answer = self.workspace.use_tool(caller, tool, &self.here()).await;
        answer.map_err(|error| error.code)
    }
}

fn pause(paused: bool) -> VisitsChange {
    VisitsChange {
        paused: Some(paused),
        shown: None,
    }
}

#[tokio::test]
async fn lists_who_did_what_without_what_was_said() {
    let all = fixture().await;
    assert!(all.workspace.visits().visits.is_empty());
    for _ in 0..3 {
        all.uses(&claude(), "board").await.unwrap();
    }
    let unknown = Caller::Outside(Visitor::new("two", "", ""));
    all.uses(&unknown, "project_status").await.unwrap();
    // A tool that does not exist is not repeated, whatever it is called.
    assert!(all.uses(&unknown, "secret words").await.is_err());

    let view = all.workspace.visits();
    assert!(view.shown && !view.paused);
    let text = serde_json::to_value(&view).unwrap();
    assert!(!text.to_string().contains("secret words"));
    let find = |tool: Value| {
        let lines = text["visits"].as_array().unwrap();
        lines
            .iter()
            .find(|line| line["tool"] == tool)
            .unwrap()
            .clone()
    };
    let board = find(json!("board"));
    assert_eq!(board["name"], "Claude Code");
    assert_eq!(board["project"], "shop");
    assert_eq!((&board["count"], &board["failed"]), (&json!(3), &json!(0)));
    assert_eq!(
        (&board["now"], &board["refused"]),
        (&json!(true), &Value::Null)
    );
    assert_eq!(find(json!("project_status"))["name"], Value::Null);
    assert_eq!(find(Value::Null)["failed"], 1);
}

#[tokio::test]
async fn a_pause_refuses_everything_also_after_a_restart() {
    let all = fixture().await;
    let view = all.workspace.change_visits(pause(true)).unwrap();
    assert!(view.paused && view.shown);
    assert_eq!(all.uses(&claude(), "board").await, Err("agents_paused"));
    // Saving other settings from an old window does not end it.
    let settings = all.workspace.settings();
    all.workspace.save_settings(settings).unwrap();
    assert_eq!(all.uses(&claude(), "board").await, Err("agents_paused"));
    let line = &all.workspace.visits().visits[0];
    assert_eq!((line.refused, line.count), (Some("agents_paused"), 2));

    let again = open(all.home.path());
    assert!(again.visits().paused);
    let answer = again.use_tool(&claude(), "board", &all.here()).await;
    assert_eq!(answer.unwrap_err().code, "agents_paused");
    again.change_visits(pause(false)).unwrap();
    again
        .use_tool(&claude(), "board", &all.here())
        .await
        .unwrap();
    assert!(!open(all.home.path()).visits().paused);
}

#[tokio::test]
async fn says_why_somebody_was_turned_away() {
    let all = fixture().await;
    let nowhere = json!({ "folder": "/" });
    let answer = all.workspace.use_tool(&claude(), "board", &nowhere).await;
    assert_eq!(answer.unwrap_err().code, "unknown_project");
    let mut entry = all.workspace.repo(&all.id).unwrap();
    entry.ai_policy = AiPolicy::LocalOnly;
    all.workspace.update(entry).unwrap();
    assert_eq!(all.uses(&claude(), "board").await, Err("ai_local_only"));

    let lines = all.workspace.visits().visits;
    let refused: Vec<_> = lines
        .iter()
        .map(|line| (line.project.as_deref(), line.refused.unwrap()))
        .collect();
    let expected = [(Some("shop"), "ai_local_only"), (None, "unknown_project")];
    assert_eq!(refused, expected);
}

#[tokio::test]
async fn says_where_somebody_was_that_is_in_no_project() {
    let all = fixture().await;
    let other = TestRepo::new();
    let inner = other.path.join("src");
    std::fs::create_dir(&inner).unwrap();
    let nothing = tempfile::tempdir().unwrap();
    let ask = async |folder: &Path| {
        let input = json!({ "folder": folder });
        let answer = all.workspace.use_tool(&claude(), "board", &input).await;
        assert_eq!(answer.unwrap_err().code, "unknown_project");
    };
    let latest = || {
        let line = all.workspace.visits().visits.remove(0);
        line.elsewhere.map(|one| (one.folder, one.place))
    };

    ask(&inner).await;
    let folder = inner.display().to_string();
    assert_eq!(latest(), Some((folder.clone(), Whereabouts::NotListed)));
    // A folder that only contains projects cannot be one.
    ask(nothing.path()).await;
    let bare = nothing.path().display().to_string();
    assert_eq!(latest(), Some((bare.clone(), Whereabouts::NoRepository)));
    // Nor does an empty one of its own make it one, as a sandbox leaves it behind.
    std::fs::create_dir(nothing.path().join(".git")).unwrap();
    ask(nothing.path()).await;
    assert_eq!(latest(), Some((bare, Whereabouts::NoRepository)));
    // It cannot pretend to be another one.
    ask(Path::new("/shop/\u{202e}gro")).await;
    let odd = "/shop/⟨U+202E⟩gro".to_owned();
    assert_eq!(latest(), Some((odd, Whereabouts::NoRepository)));
    // Another folder has a line of its own.
    assert_eq!(all.workspace.visits().visits.len(), 3);

    all.workspace.add(&other.path).await.unwrap();
    let lines = all.workspace.visits().visits;
    let first = lines.last().unwrap().elsewhere.as_ref().unwrap();
    assert_eq!((&first.folder, first.place), (&folder, Whereabouts::Listed));
    // In a project, the folder is nobody's business.
    all.uses(&claude(), "board").await.unwrap();
    assert_eq!(latest(), None);
}

#[tokio::test]
async fn the_notice_can_be_hidden_while_the_list_goes_on() {
    let all = fixture().await;
    let hide = VisitsChange {
        shown: Some(false),
        ..VisitsChange::default()
    };
    all.workspace.change_visits(hide).unwrap();
    all.workspace.change_visits(pause(true)).unwrap();
    assert!(all.uses(&claude(), "board").await.is_err());
    let view = all.workspace.visits();
    assert_eq!(
        (view.shown, view.paused, view.visits.len()),
        (false, true, 1)
    );
}
