//! Who works on a card: conversations the user picks, and tasks that begin from it.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::board::claim::Worker;
use owo_git_domain::board::lookup::Shown;
use owo_git_domain::board::{Agent, Stage};
use owo_git_domain::model::{AgentPolicy, Settings};
use owo_git_domain::task::{Permission, State};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{BoardView, ClaimWish, NewTask, Workspace};
use serde_json::json;
use tempfile::TempDir;

struct Fixture {
    repo: TestRepo,
    home: TempDir,
    workspace: Arc<Workspace>,
    id: String,
}

async fn fixture() -> Fixture {
    let repo = TestRepo::new();
    repo.write("TODO.md", "- [ ] Export\n- [ ] Sort\n");
    repo.commit("docs: list");
    let home = tempfile::tempdir().unwrap();
    let codex = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/agents/codex");
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let workspace = Arc::new(workspace.with_agents(Path::new("/no/claude"), &codex));
    let settings = Settings {
        read_claude: Some(true),
        read_codex: Some(true),
        ..Settings::default()
    };
    workspace.save_settings(settings).unwrap();
    let mut entry = workspace.add(&repo.path).await.unwrap();
    entry.agent_policy = AgentPolicy::Allow;
    let id = workspace.update(entry).unwrap().id;
    Fixture {
        repo,
        home,
        workspace,
        id,
    }
}

impl Fixture {
    async fn scan(&self) -> BoardView {
        let board = self.workspace.scan_board(&self.id, None, None);
        board.await.unwrap()
    }

    fn write(&self, file: &str, events: &[serde_json::Value]) {
        let file = self.home.path().join("agents").join(file);
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text: String = events.iter().map(|event| format!("{event}\n")).collect();
        std::fs::write(file, text).unwrap();
    }

    fn with_claude(&self, name: &str, title: &str, day: &str) {
        let path = self.repo.path.to_string_lossy();
        let special = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
        let place: String = path.chars().map(special).collect();
        let at = |hour: u8| format!("2026-12-{day}T{hour}:00:00.000Z");
        let answer = |model: &str, text: &str| {
            json!({ "parentUuid": null, "type": "assistant", "timestamp": at(11), "message": {
                "model": model, "stop_reason": "end_turn", "content": [{ "type": "text", "text": text }] } })
        };
        self.write(
            &format!("claude/projects/{place}/{name}.jsonl"),
            &[
                json!({ "type": "custom-title", "customTitle": title }),
                json!({ "parentUuid": null, "type": "user", "timestamp": at(10), "cwd": path,
                    "message": { "content": format!("Please {title}") } }),
                answer("claude-haiku-5-5", "Looked."),
                answer("claude-opus-5-6", "Done."),
                // The program itself is no model.
                answer("<synthetic>", "Nothing"),
            ],
        );
    }

    fn with_codex(&self, id: &str, day: &str) {
        let path = self.repo.path.to_string_lossy();
        let event = |kind: &str, payload: serde_json::Value| json!({ "timestamp": format!("2026-12-{day}T10:00:00Z"), "type": kind, "payload": payload });
        let said = |role: &str, text: &str| json!({ "type": "message", "role": role, "content": [{ "type": "input_text", "text": text }] });
        self.write(
            &format!("codex/sessions/2026/12/{day}/rollout-{id}.jsonl"),
            &[
                event("session_meta", json!({ "id": id, "cwd": path })),
                event(
                    "turn_context",
                    json!({ "cwd": path, "model": "gpt-5-codex" }),
                ),
                event("response_item", said("user", "Draw a chart of the orders")),
                event("response_item", said("assistant", "Here it is.")),
                event("event_msg", json!({ "type": "task_complete" })),
            ],
        );
    }

    fn claim(&self, card: &str, wish: ClaimWish) -> owo_git_engine::error::Result<BoardView> {
        self.workspace.claim_card(&self.id, card, &wish)
    }
}

fn wish(agent: Agent, talk: &str, claimed: bool) -> ClaimWish {
    ClaimWish {
        agent,
        talk: Some(talk.to_owned()),
        task: None,
        claimed,
    }
}

fn card<'a>(board: &'a BoardView, title: &str) -> &'a Shown {
    let mut cards = board.cards.iter();
    cards.find(|shown| shown.card.title == title).unwrap()
}

/// `agent model title`, as far as known.
fn names(workers: &[Worker]) -> Vec<String> {
    let name = |one: &Worker| {
        let model = one.model.as_deref().unwrap_or("?");
        format!("{:?} {model} {}", one.agent, one.title)
    };
    workers.iter().map(name).collect()
}

#[tokio::test]
async fn cards_name_the_model_of_their_conversation() {
    let all = fixture().await;
    all.with_claude("a", "Log in", "10");
    all.with_codex("c", "12");
    let board = all.scan().await;
    let login = card(&board, "Log in");
    assert_eq!(names(&login.workers), ["Claude claude-opus-5-6 Log in"]);
    assert!(!login.workers[0].claimed);
    let known = all.workspace.known_talks(&all.id).unwrap();
    let models: Vec<&str> = known.iter().map(|talk| &talk.model[..]).collect();
    assert_eq!(models, ["gpt-5-codex", "claude-opus-5-6"]);
}

#[tokio::test]
async fn a_card_given_to_a_conversation_keeps_it_after_the_next_scan() {
    let all = fixture().await;
    all.with_claude("a", "Log in", "10");
    all.with_codex("c", "12");
    let board = all.scan().await;
    let export = card(&board, "Export").card.id.clone();
    all.claim(&export, wish(Agent::Claude, "a", true)).unwrap();
    let own = all.workspace.add_card(&all.id, "Own", "", Stage::Idea);
    let own = card(&own.unwrap(), "Own").card.id.clone();
    all.claim(&own, wish(Agent::Codex, "c", true)).unwrap();
    all.scan().await;
    let board = all.scan().await;
    let given = card(&board, "Export");
    assert_eq!(names(&given.workers), ["Claude claude-opus-5-6 Log in"]);
    assert!(given.workers[0].claimed && !given.card.edited);
    assert_eq!(card(&board, "Own").workers.len(), 1);
    assert_eq!(all.repo.git(&["status", "--porcelain"]).trim(), "");

    // The conversation must be one of this project, and the card must exist.
    let made_up = all.claim(&export, wish(Agent::Codex, "a", true));
    assert_eq!(made_up.unwrap_err().code, "unknown_talk");
    let gone = all.claim("none", wish(Agent::Claude, "a", true));
    assert_eq!(gone.unwrap_err().code, "unknown_card");
    let board = all.claim(&export, wish(Agent::Claude, "a", false)).unwrap();
    assert!(card(&board, "Export").workers.is_empty());
}

#[tokio::test]
async fn a_task_takes_the_card_it_began_from() {
    let all = fixture().await;
    let sort = card(&all.scan().await, "Sort").card.id.clone();
    let task = |card: &str| NewTask {
        agent: Agent::Codex,
        permission: Permission::Manual,
        tree: false,
        push: false,
        model: None,
        seen_model: None,
        text: "write a file".to_owned(),
        check: None,
        card: Some(card.to_owned()),
        route: None,
        seen_route: None,
        seen_board: None,
    };
    let begun = all.workspace.begin_task(&all.id, task(&sort)).await;
    let begun = begun.unwrap().id;
    let board = all.workspace.board(&all.id).unwrap();
    let workers = &card(&board, "Sort").workers;
    assert_eq!(names(workers), ["Codex ? write a file"]);
    assert_eq!(workers[0].task.as_deref(), Some(&begun[..]));

    let conversation = loop {
        let now = all.workspace.task(&all.id, &begun).unwrap();
        if let (State::Asking, Some(conversation)) = (now.state, now.conversation) {
            break conversation;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    all.workspace.stop_task(&all.id, &begun).await.unwrap();
    while all.workspace.task(&all.id, &begun).unwrap().state != State::Stopped {
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let discarded = all
        .workspace
        .discard_task(&all.id, &begun, &Default::default())
        .await;
    discarded.unwrap();
    all.workspace.remove_task(&all.id, &begun).unwrap();
    // Off the list, it is still known which conversation it was.
    let board = all.scan().await;
    let worker = &card(&board, "Sort").workers[0];
    assert_eq!(worker.talk, Some(conversation));
    assert_eq!(worker.task, None);

    // One that was removed before it had begun leaves nothing behind that
    // nobody could take away.
    let file = format!("boards/{}.more.json", all.id);
    let file = Home::isolated_in(all.home.path()).data.join(file);
    let saved = std::fs::read_to_string(&file).unwrap();
    let talk = serde_json::to_string(worker.talk.as_ref().unwrap()).unwrap();
    assert!(saved.contains(&talk));
    std::fs::write(&file, saved.replace(&talk, "null")).unwrap();
    let board = all.workspace.board(&all.id).unwrap();
    assert!(card(&board, "Sort").workers.is_empty());

    // Nobody can say which card a much older window means, so nothing begins.
    let older = NewTask {
        seen_board: Some(7),
        ..task(&card(&all.scan().await, "Sort").card.id)
    };
    let refused = all.workspace.begin_task(&all.id, older).await;
    assert_eq!(refused.unwrap_err().code, "file_changed");
    assert!(all.workspace.tasks(&all.id).unwrap().is_empty());

    // A card that is gone does not stop the work.
    let begun = all.workspace.begin_task(&all.id, task("none")).await;
    all.workspace
        .stop_task(&all.id, &begun.unwrap().id)
        .await
        .unwrap();
}
