//! Compact, paginated `board` tool tests, including a 200-card board.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;

use common::TestRepo;
use owo_git_domain::board::{Board, Card, Stage};
use owo_git_domain::diff::fingerprint;
use owo_git_domain::model::{AiPolicy, Settings};
use owo_git_domain::visits::Visitor;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Caller, Workspace, explain};
use serde_json::{Value, json};
use tempfile::TempDir;

const MAX_BOARD_CHARS: usize = 6_000;

struct World {
    repo: TestRepo,
    home: TempDir,
    workspace: Arc<Workspace>,
    id: String,
    caller: Caller,
}

impl World {
    async fn new() -> Self {
        let repo = TestRepo::new();
        let home = tempfile::tempdir().unwrap();
        let workspace = Arc::new(Workspace::open(Home::isolated_in(home.path())).unwrap());
        let mut entry = workspace.add(&repo.path).await.unwrap();
        entry.ai_policy = AiPolicy::Allow;
        workspace.update(entry.clone()).unwrap();
        World {
            repo,
            home,
            workspace,
            id: entry.id,
            caller: Caller::Outside(Visitor::default()),
        }
    }

    fn save_board(&self, board: &Board) {
        let dir = self.home.path().join("boards");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(format!("{}.json", self.id));
        let (first, mut rest) = board.split();
        let first_bytes = serde_json::to_vec(&first).unwrap();
        rest.first = fingerprint(&first_bytes);
        let beyond = board.beyond();
        std::fs::write(
            file.with_extension("beyond.json"),
            serde_json::to_vec(&beyond).unwrap(),
        )
        .unwrap();
        std::fs::write(
            file.with_extension("more.json"),
            serde_json::to_vec(&rest).unwrap(),
        )
        .unwrap();
        std::fs::write(file, first_bytes).unwrap();
    }

    async fn scan_todo(&self, path: &str, text: &str) -> owo_git_engine::workspace::BoardView {
        let settings = Settings {
            read_claude: Some(false),
            read_codex: Some(false),
            ..Settings::default()
        };
        self.workspace.save_settings(settings).unwrap();
        self.repo.write(path, text);
        self.repo.commit("todo");
        self.workspace
            .scan_board(&self.id, None, None)
            .await
            .unwrap()
    }

    async fn board(&self, mut args: Value) -> Result<String, String> {
        args["folder"] = json!(self.repo.path);
        self.workspace
            .use_tool(&self.caller, "board", &args)
            .await
            .map_err(|error| explain(&error))
    }
}

fn card_with(id: &str, title: &str, stage: Stage, weight: u8, steps: usize, note: &str) -> Card {
    let mut card = Card::manual(id.to_owned(), title, note, stage, "2026-12-27T12:00:00Z");
    card.more.weight = (weight > 0).then_some(weight);
    card.open_steps = (0..steps)
        .map(|n| format!("Step {n} detail text"))
        .collect();
    card
}

fn card_ids_on_page(text: &str) -> Vec<String> {
    text.lines()
        .filter_map(|line| {
            let rest = line.split_once(" id=")?.1;
            Some(rest.split_whitespace().next()?.to_owned())
        })
        .collect()
}

fn next_offset(text: &str) -> Option<usize> {
    let marker = "Next page: offset=";
    let rest = text.split_once(marker)?.1;
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

fn stage_of_line(line: &str) -> Option<&str> {
    let rest = line.strip_prefix('[')?;
    let (stage, _) = rest.split_once("] id=")?;
    Some(stage)
}

#[tokio::test]
async fn large_board_stays_within_limit_orders_columns_and_pages_cleanly() {
    let world = World::new().await;
    let mut board = Board::default();
    let long_title = "很长的中文任务标题用于测试截断和分页上限".repeat(4);
    let mut expected_open = BTreeSet::new();
    let stages = [
        Stage::Idea,
        Stage::Planned,
        Stage::Doing,
        Stage::Review,
        Stage::Done,
        Stage::Archived,
        Stage::Dropped,
    ];
    for i in 0..200 {
        let stage = stages[i % stages.len()];
        let id = format!("card-{i:03}");
        let weight = (i % 4) as u8;
        let note = format!("SECRET_NOTE_MARKER_{i:03} {}", "说明文字".repeat(20));
        let mut card = card_with(
            &id,
            &format!("{i:03} {long_title}"),
            stage,
            weight,
            12,
            &note,
        );
        if i % 3 == 0 {
            card.labels = vec!["api".into(), "mcp".into()];
        }
        board.cards.push(card);
        if stage.is_open() {
            expected_open.insert(id);
        }
    }
    // Hidden (covered) card must stay out of list and single-card lookups.
    let mut hidden = card_with(
        "hidden-card",
        "Should stay hidden",
        Stage::Doing,
        3,
        2,
        "hidden",
    );
    hidden.merged_into = Some("card-002".into());
    board.cards.push(hidden);
    world.save_board(&board);

    let first = world.board(json!({})).await.unwrap();
    assert!(first.chars().count() <= MAX_BOARD_CHARS);
    assert!(!first.contains("SECRET_NOTE_MARKER_"));
    assert!(!first.contains("hidden-card"));
    assert!(first.contains("Not shown:"));
    assert!(first.contains("Next page: offset="));

    // Check column order on page 1: doing -> review -> planned -> idea.
    let rank = |stage: &str| match stage {
        "doing" => 0,
        "review" => 1,
        "planned" => 2,
        "idea" => 3,
        _ => 9,
    };
    let page_stages: Vec<&str> = first.lines().filter_map(stage_of_line).collect();
    assert!(!page_stages.is_empty());
    for pair in page_stages.windows(2) {
        assert!(rank(pair[0]) <= rank(pair[1]), "{pair:?}");
    }
    // Inside doing, importance 3 comes before 0.
    let doing_weights: Vec<bool> = first
        .lines()
        .filter(|line| line.starts_with("[doing] id="))
        .map(|line| line.contains(" !!!"))
        .collect();
    if doing_weights.len() >= 2 {
        let first_plain = doing_weights.iter().position(|w| !w);
        let last_urgent = doing_weights.iter().rposition(|w| *w);
        if let (Some(plain), Some(urgent)) = (first_plain, last_urgent) {
            assert!(urgent < plain, "{doing_weights:?}");
        }
    }

    // Walk every page: no missing cards, no duplicates, every page <= 6000 chars.
    let mut seen = Vec::new();
    let mut offset = Some(0usize);
    let mut pages = 0;
    while let Some(at) = offset {
        pages += 1;
        assert!(pages < 50, "pagination did not finish");
        let page = if at == 0 {
            first.clone()
        } else {
            world.board(json!({ "offset": at })).await.unwrap()
        };
        assert!(page.chars().count() <= MAX_BOARD_CHARS);
        assert!(!page.contains("hidden-card"));
        let ids = card_ids_on_page(&page);
        assert!(!ids.is_empty(), "empty page at offset {at}: {page}");
        seen.extend(ids);
        offset = next_offset(&page);
    }
    let unique: BTreeSet<String> = seen.iter().cloned().collect();
    assert_eq!(seen.len(), unique.len(), "duplicate cards across pages");
    assert_eq!(unique, expected_open, "missing or extra cards across pages");

    // Single card returns full note and all steps, even for closed stages.
    let detail = world.board(json!({ "card": "card-004" })).await.unwrap();
    assert!(detail.contains("stage: done"));
    assert!(detail.contains("SECRET_NOTE_MARKER_004"));
    for step in 0..12 {
        assert!(
            detail.contains(&format!("- Step {step} detail text")),
            "{detail}"
        );
    }
    assert!(world.board(json!({ "card": "hidden-card" })).await.is_err());

    // Closed stage filters work.
    for (stage, marker) in [
        ("done", "[done] id="),
        ("archived", "[archived] id="),
        ("dropped", "[dropped] id="),
    ] {
        let page = world.board(json!({ "stage": stage })).await.unwrap();
        assert!(page.chars().count() <= MAX_BOARD_CHARS);
        assert!(page.contains(marker), "{stage}: {page}");
    }
}

#[tokio::test]
async fn doing_overflow_still_pages_within_limit_and_loses_nothing() {
    let world = World::new().await;
    let mut board = Board::default();
    let long = "正在进行的超长卡片标题".repeat(8);
    let mut expected = BTreeSet::new();
    for i in 0..100 {
        let id = format!("doing-{i:03}");
        board.cards.push(card_with(
            &id,
            &format!("{i:03} {long}"),
            Stage::Doing,
            2,
            3,
            "note",
        ));
        expected.insert(id);
    }
    world.save_board(&board);

    let mut seen = BTreeSet::new();
    let mut count = 0;
    let mut offset = Some(0);
    while let Some(at) = offset {
        let page = world.board(json!({ "offset": at })).await.unwrap();
        assert!(page.chars().count() <= MAX_BOARD_CHARS);
        if at == 0 {
            assert!(page.contains("Not shown: doing "), "{page}");
        }
        let ids = card_ids_on_page(&page);
        count += ids.len();
        seen.extend(ids);
        offset = next_offset(&page);
    }
    assert_eq!(count, expected.len());
    assert_eq!(seen, expected);
}

#[tokio::test]
async fn invalid_arguments_and_renumbered_cards_return_clear_errors() {
    let world = World::new().await;
    let scanned = world
        .scan_todo("TODO.md", "- [ ] Tests\n- [ ] Tests\n- [ ] Sort\n")
        .await;
    let first_id = scanned
        .cards
        .iter()
        .find(|s| s.card.file.as_ref().and_then(|f| f.line) == Some(1))
        .unwrap()
        .card
        .id
        .clone();
    let old_num = scanned.numbering;

    for bad in [
        json!({ "page": 2 }),
        json!({ "stage": "bogus" }),
        json!({ "stage": "" }),
        json!({ "stage": 123 }),
        json!({ "offset": -1 }),
        json!({ "offset": "abc" }),
        json!({ "offset": 1.5 }),
        json!({ "offset": true }),
        json!({ "card": "" }),
        json!({ "card": "   " }),
        json!({ "card": 42 }),
        json!({ "numbering": -1 }),
        json!({ "numbering": "x" }),
        json!({ "card": first_id, "stage": "doing" }),
        json!({ "card": first_id, "offset": 1 }),
    ] {
        assert!(
            !world.board(bad.clone()).await.unwrap_err().is_empty(),
            "{bad}"
        );
    }

    // Renumber by editing marks on the first duplicate line.
    let after = world
        .scan_todo("TODO.md", "- [ ] [WIP] Tests\n- [ ] Tests\n- [ ] Sort\n")
        .await;
    assert!(after.numbering > old_num);
    let stale_card = world
        .board(json!({ "card": first_id, "numbering": old_num }))
        .await
        .unwrap_err();
    assert!(
        stale_card.contains("numbering changed") && stale_card.contains("re-read"),
        "{stale_card}"
    );
    let stale_page = world
        .board(json!({ "offset": 1, "numbering": old_num }))
        .await
        .unwrap_err();
    assert!(stale_page.contains("numbering changed"), "{stale_page}");
    let missing = world
        .board(json!({ "card": "does-not-exist" }))
        .await
        .unwrap_err();
    assert!(
        missing.contains("not found") && missing.contains("re-read"),
        "{missing}"
    );
}

#[tokio::test]
async fn real_project_todo_stays_within_limit_and_secrets_are_masked() {
    let world = World::new().await;
    let todo_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/TODO.md");
    world
        .scan_todo("docs/TODO.md", &std::fs::read_to_string(todo_path).unwrap())
        .await;
    let out = world.board(json!({})).await.unwrap();
    assert!(
        out.chars().count() <= MAX_BOARD_CHARS,
        "chars={}",
        out.chars().count()
    );

    let fake = format!("ghp_{}", "a".repeat(36));
    let mut board = Board::default();
    let card = card_with(
        "sec-1",
        &format!("Leak {fake}"),
        Stage::Doing,
        1,
        1,
        &format!("Note {fake}"),
    );
    board.cards.push(card);
    world.save_board(&board);
    assert!(!world.board(json!({})).await.unwrap().contains(&fake));
    assert!(
        !world
            .board(json!({ "card": "sec-1" }))
            .await
            .unwrap()
            .contains(&fake)
    );
}
