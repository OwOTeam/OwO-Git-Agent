//! Titles by a model: what they cost is said first, the user compares, and
//! nothing else about the cards changes.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::server::{FakeServer, chat_reply};
use owo_git_domain::board::lookup::Shown;
use owo_git_domain::board::naming::Named;
use owo_git_domain::board::{Origin, Stage};
use owo_git_domain::model::{AiPolicy, Language, Settings};
use owo_git_engine::error::Result;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{BoardView, ProviderChange, Workspace};
use serde_json::json;
use tempfile::TempDir;
use tokio::sync::mpsc;

const REPLY: &str = "Sorted.\n\nNot done yet:\n- the thing from before\n";

struct Fixture {
    _repo: TestRepo,
    _home: TempDir,
    workspace: Workspace,
    id: String,
}

/// A project with one conversation, and a model at this address.
async fn fixture(provider: &str, url: &str) -> Fixture {
    let repo = TestRepo::new();
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let change = ProviderChange {
        name: None,
        base_url: url.to_owned(),
        model: "test-model".to_owned(),
        key: (provider != "custom").then(|| "test-key".to_owned()),
    };
    workspace.save_provider(provider, change).await.unwrap();
    let settings = Settings {
        default_provider: Some(provider.to_owned()),
        read_claude: Some(true),
        read_codex: Some(false),
        ..Settings::default()
    };
    workspace.save_settings(settings).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
    let path = repo.path.to_string_lossy().into_owned();
    let special = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
    let place: String = path.chars().map(special).collect();
    let request = "Sort the orders. The token is ghp_0123456789abcdefghij";
    let events = [
        json!({ "type": "custom-title", "customTitle": "Orders" }),
        json!({ "parentUuid": null, "type": "user", "timestamp": "2026-12-01T10:00:00.000Z",
            "cwd": path, "message": { "content": request } }),
        json!({ "parentUuid": null, "type": "assistant", "timestamp": "2026-12-01T11:00:00.000Z",
            "message": { "stop_reason": "end_turn", "content": [{ "type": "text", "text": REPLY }] } }),
    ];
    let text: String = events.iter().map(|event| format!("{event}\n")).collect();
    let folder = home.path().join("agents/claude/projects").join(place);
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("a.jsonl"), text).unwrap();
    workspace.scan_board(&id, None, None).await.unwrap();
    Fixture {
        _repo: repo,
        _home: home,
        workspace,
        id,
    }
}

impl Fixture {
    fn board(&self) -> BoardView {
        self.workspace.board(&self.id).unwrap()
    }

    fn open(&self) -> Shown {
        let cards = self.board().cards;
        let mut open = cards.into_iter();
        open.find(|card| card.card.origin == Origin::Leftover)
            .unwrap()
    }

    async fn propose(&self, cards: &[String]) -> Result<Vec<Named>> {
        let (progress, mut events) = mpsc::channel(16);
        let listen = async { while events.recv().await.is_some() {} };
        let work = async {
            let progress = progress;
            let names = self
                .workspace
                .propose_names(&self.id, cards, Language::English, &progress);
            names.await
        };
        tokio::join!(work, listen).0
    }
}

#[tokio::test]
async fn a_model_proposes_and_the_user_decides() {
    let reply = json!({ "names": [
        { "card": 1, "title": "Page size of the orders", "note": "Not kept yet." },
        { "card": 5, "title": "Invented", "note": "" } ] });
    let server = FakeServer::streaming(&chat_reply(&reply.to_string())).await;
    let it = fixture("custom", &server.url).await;
    let old = it.open();
    let picked = [old.card.id.clone()];
    let cost = it
        .workspace
        .plan_names(&it.id, &picked, Language::English)
        .await;
    let cost = cost.unwrap();
    assert_eq!((cost.cards, cost.local, cost.cost), (1, true, Some(0)));

    let names = it.propose(&picked).await.unwrap();
    assert_eq!(names.len(), 1);
    // Only a proposal so far, and the secret stayed here.
    assert_eq!(it.open(), old);
    let (_, sent) = server.last_request();
    let sent = sent.to_string();
    assert!(sent.contains("the thing from before") && !sent.contains("ghp_"));

    let board = it.workspace.name_cards(&it.id, &names).unwrap();
    assert_eq!(board, it.board());
    let new = it.open();
    assert_eq!(new.card.title, "Page size of the orders");
    assert!(new.renamed && !new.card.edited && new.card.stage == Stage::Idea);
    // Reading again does not bring the old words back, until the user does.
    it.workspace.scan_board(&it.id, None, None).await.unwrap();
    assert_eq!(it.open().card.title, "Page size of the orders");
    let before = Named {
        card: old.card.id.clone(),
        title: old.card.title.clone(),
        note: old.card.note.clone(),
    };
    it.workspace.name_cards(&it.id, &[before]).unwrap();
    assert_eq!(it.open(), old);
}

#[tokio::test]
async fn nothing_is_sent_to_a_cloud_before_somebody_agrees() {
    let it = fixture("deepseek", "https://api.deepseek.com").await;
    let picked = [it.open().card.id];
    // What it would cost can be said without asking.
    let plan = async || {
        let plan = it.workspace.plan_names(&it.id, &picked, Language::English);
        plan.await
    };
    let cost = plan().await.unwrap();
    assert_eq!(
        (cost.provider.as_str(), cost.local, cost.cost),
        ("DeepSeek", false, None)
    );
    assert!(cost.characters > 0);
    let refused = it.propose(&picked).await.unwrap_err();
    assert_eq!(refused.code, "ai_consent_needed");
    let mut entry = it.workspace.repo(&it.id).unwrap();
    entry.ai_policy = AiPolicy::LocalOnly;
    it.workspace.update(entry).unwrap();
    assert_eq!(plan().await.unwrap_err().code, "ai_local_only");
}

#[tokio::test]
async fn only_cards_from_conversations_and_not_too_many() {
    let it = fixture("custom", "http://127.0.0.1:9/v1").await;
    let by_hand = it
        .workspace
        .add_card(&it.id, "By hand", "", Stage::Idea)
        .unwrap();
    let mut cards = by_hand.cards.into_iter();
    let by_hand = cards
        .find(|card| card.card.origin == Origin::Manual)
        .unwrap();
    let many: Vec<String> = (0..41).map(|number| number.to_string()).collect();
    for picked in [vec![by_hand.card.id.clone()], Vec::new(), many] {
        let plan = it.workspace.plan_names(&it.id, &picked, Language::English);
        assert_eq!(plan.await.unwrap_err().code, "bad_request");
    }
    let named = Named {
        card: by_hand.card.id,
        title: "Other".to_owned(),
        note: String::new(),
    };
    let board = it.workspace.name_cards(&it.id, &[named]).unwrap();
    assert!(board.cards.iter().any(|card| card.card.title == "By hand"));
}
