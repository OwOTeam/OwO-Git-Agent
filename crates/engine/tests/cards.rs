//! What the user does with the cards of a board: labels, importance, order, and
//! finding one again.
#![allow(clippy::unwrap_used)]

mod common;

use common::TestRepo;
use common::server::{FakeServer, chat_reply};
use owo_git_domain::board::Stage;
use owo_git_domain::board::lookup::Shown;
use owo_git_domain::board::numbering::CardRef;
use owo_git_domain::board::order::{Beside, Rule};
use owo_git_domain::model::{Language, Settings};
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{BoardView, ProviderChange, Workspace};
use serde_json::json;
use tempfile::TempDir;
use tokio::sync::mpsc;

struct Fixture {
    repo: TestRepo,
    home: TempDir,
    workspace: Workspace,
    id: String,
}

const LIST: &str = "# To do\r\n\r\n- [ ] [next-api] Export\r\n- [ ] Sort\r\n- [ ] [!!] Themes\r\n";

fn settings() -> Settings {
    Settings {
        read_claude: Some(true),
        read_codex: Some(false),
        ..Settings::default()
    }
}

async fn fixture() -> Fixture {
    let repo = TestRepo::new();
    repo.write("TODO.md", LIST);
    repo.commit("docs: list");
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    workspace.save_settings(settings()).unwrap();
    let id = workspace.add(&repo.path).await.unwrap().id;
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

    /// A conversation with one request and its answer.
    fn talk(&self, name: &str, title: &str, day: &str, request: &str, reply: &str) {
        let path = self.repo.path.to_string_lossy();
        let special = |c: char| if c.is_ascii_alphanumeric() { c } else { '-' };
        let place: String = path.chars().map(special).collect();
        let at = |hour: u8| format!("2026-12-{day}T{hour}:00:00.000Z");
        let events = [
            json!({ "type": "custom-title", "customTitle": title }),
            json!({ "parentUuid": null, "type": "user", "timestamp": at(10), "cwd": path,
                "message": { "content": request } }),
            json!({ "parentUuid": null, "type": "assistant", "timestamp": at(11), "message": {
                "stop_reason": "end_turn", "content": [{ "type": "text", "text": reply }] } }),
        ];
        let text: String = events.iter().map(|event| format!("{event}\n")).collect();
        let folder = self.home.path().join("agents/claude/projects").join(place);
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(format!("{name}.jsonl")), text).unwrap();
    }

    fn text(&self) -> String {
        std::fs::read_to_string(self.repo.path.join("TODO.md")).unwrap()
    }
}

fn card<'a>(board: &'a BoardView, title: &str) -> &'a Shown {
    let mut cards = board.cards.iter();
    cards.find(|shown| shown.card.title == title).unwrap()
}

fn titles(board: &BoardView) -> Vec<&str> {
    let cards = board.cards.iter();
    cards.map(|shown| &shown.card.title[..]).collect()
}

fn list(labels: &[&str]) -> Vec<String> {
    labels.iter().map(|label| (*label).to_owned()).collect()
}

#[tokio::test]
async fn labels_and_importance_stay_when_the_board_is_read_again() {
    let it = fixture().await;
    it.talk("a", "[WIP-api] Sign-in", "01", "Add a sign-in", "Done.");
    let board = it.scan().await;
    let sign_in = &card(&board, "Sign-in").card.id;
    let export = &card(&board, "Export").card.id;
    let labels = list(&["mine", "！urgent now", "done"]);
    it.workspace.label_card(&it.id, sign_in, &labels).unwrap();
    it.workspace.label_card(&it.id, export, &[]).unwrap();
    it.workspace.weigh_card(&it.id, export, Some(3)).unwrap();
    // The same conversation with another mark, and the service starts anew.
    it.talk("a", "[review-api] Sign-in", "01", "Add a sign-in", "Done.");
    let workspace = Workspace::open(Home::isolated_in(it.home.path())).unwrap();
    let board = workspace.scan_board(&it.id, None, None).await.unwrap();
    let shown = card(&board, "Sign-in");
    assert_eq!(shown.card.stage, Stage::Review);
    assert_eq!(shown.card.labels, ["mine", "!urgent now"]);
    assert_eq!((shown.weight, shown.own_weight), (1, None));
    let shown = card(&board, "Export");
    assert_eq!((shown.weight, shown.own_weight), (3, Some(3)));
    assert!(shown.card.labels.is_empty());
    assert_eq!(card(&board, "Themes").weight, 2);
    // The file did not change by any of this.
    assert_eq!(it.text(), LIST);

    let board = workspace.weigh_card(&it.id, export, None).unwrap();
    assert_eq!(card(&board, "Export").weight, 0);
    let error = workspace.weigh_card(&it.id, export, Some(4)).unwrap_err();
    assert_eq!(error.code, "bad_request");
}

#[tokio::test]
async fn a_removed_card_comes_back_with_all_that_belongs_to_it() {
    let it = fixture().await;
    let add = |title| it.workspace.add_card(&it.id, title, "", Stage::Idea);
    add("First").unwrap();
    let board = add("Second").unwrap();
    let id = card(&board, "First").card.id.clone();
    let labels = list(&["!mine"]);
    it.workspace.label_card(&it.id, &id, &labels).unwrap();
    let before = it.workspace.weigh_card(&it.id, &id, Some(3)).unwrap();

    let without = it.workspace.remove_card(&it.id, &id).unwrap();
    assert_eq!(titles(&without), ["Second"]);
    assert_eq!(it.workspace.restore_card(&it.id, &id).unwrap(), before);
    // Another one was removed in between, and both can come back.
    let second = card(&before, "Second").card.id.clone();
    it.workspace.remove_card(&it.id, &id).unwrap();
    it.workspace.remove_card(&it.id, &second).unwrap();
    let first = it.workspace.restore_card(&it.id, &id).unwrap();
    assert_eq!(titles(&first), ["First"]);
    let both = it.workspace.restore_card(&it.id, &second).unwrap();
    assert_eq!(both.cards.len(), 2);
    let before = both;
    // A second click changes nothing, and nothing else can come back.
    assert_eq!(it.workspace.restore_card(&it.id, &id).unwrap(), before);
    let error = it.workspace.restore_card(&it.id, "other").unwrap_err();
    assert_eq!(error.code, "unknown_card");
}

#[tokio::test]
async fn labels_are_written_into_the_line_the_user_has_seen() {
    let it = fixture().await;
    let board = it.scan().await;
    let export = card(&board, "Export");
    let workspace = &it.workspace;
    workspace.weigh_card(&it.id, export, Some(1)).unwrap();
    let first = &card(&board, "Themes").card.id;
    let beside = Some(Beside::Before(first));
    let column = (Stage::Planned, false);
    workspace
        .place_card(&it.id, export, column, beside)
        .unwrap();

    let labels = list(&["api", "!docs"]);
    let change = workspace.labels_in_file(&it.id, export, &labels);
    let change = change.await.unwrap();
    assert_eq!((&change.path[..], change.line), ("TODO.md", 3));
    assert_eq!(change.old, "- [ ] [next-api] Export");
    assert_eq!(change.new, "- [ ] [next-api-!docs] Export");
    assert_eq!(it.text(), LIST);

    let written = workspace.write_labels(&it.id, export, &labels, &change.old);
    let board = written.await.unwrap();
    assert_eq!(it.text(), LIST.replace("next-api", "next-api-!docs"));
    // It is still the same card for the user: importance and place stay.
    let shown = card(&board, "Export");
    assert_eq!(shown.card.labels, labels);
    assert_eq!(shown.own_weight, Some(1));
    assert_eq!(titles(&board)[0], "Export");
    assert_eq!(board.cards.len(), 3);

    // Somebody else changed the line meanwhile.
    let old = "- [ ] [next] Export";
    let refused = workspace.write_labels(&it.id, shown, &labels, old).await;
    assert_eq!(refused.unwrap_err().code, "file_changed");
    // A card by hand has no line.
    let noted = workspace.add_card(&it.id, "By hand", "", Stage::Idea);
    let noted = card(&noted.unwrap(), "By hand").card.id.clone();
    let refused = workspace.labels_in_file(&it.id, &noted, &labels).await;
    assert_eq!(refused.unwrap_err().code, "bad_request");
}

#[tokio::test]
async fn lines_with_the_same_words_keep_their_own_cards() {
    let it = fixture().await;
    it.repo.write(
        "TODO.md",
        "- [ ] [api] Test\n- [ ] [api] Test\n- [ ] [web] Test\n",
    );
    let board = it.scan().await;
    let line = |board: &BoardView, line: usize| {
        let mut all = board.cards.iter();
        let shown = all.find(|one| one.card.file.as_ref().unwrap().line == Some(line));
        let shown = shown.unwrap();
        (
            shown.card.id.clone(),
            shown.own_weight,
            shown.card.labels.clone(),
        )
    };
    for (at, weight) in [(1, 1), (2, 2), (3, 3)] {
        let id = line(&board, at).0;
        it.workspace.weigh_card(&it.id, &id, Some(weight)).unwrap();
    }
    // The first becomes the same as the third, and the second is alone now.
    let (id, web) = (line(&board, 1).0, list(&["web"]));
    let written =
        it.workspace
            .write_labels(&it.id, CardRef::new(&id, Some(0)), &web, "- [ ] [api] Test");
    let board = written.await.unwrap();
    assert_eq!(board.cards.len(), 3);
    let now = [1, 2, 3].map(|at| (line(&board, at).1, line(&board, at).2));
    let expected = [(1, "web"), (2, "api"), (3, "web")];
    assert_eq!(
        now,
        expected.map(|(weight, label)| (Some(weight), list(&[label])))
    );
}

#[tokio::test]
async fn the_order_is_by_importance_until_the_user_moves_a_card() {
    let it = fixture().await;
    let board = it.scan().await;
    assert_eq!(board.order.rule, Rule::Weight);
    assert_eq!(titles(&board)[0], "Themes");
    let id = |title: &str| card(&board, title).card.id.clone();
    let (export, sort, themes) = (id("Export"), id("Sort"), id("Themes"));
    let workspace = &it.workspace;
    let planned = (Stage::Planned, false);
    let place = |card: &str, column, beside| workspace.place_card(&it.id, card, column, beside);

    let moved = place(&sort, planned, Some(Beside::Before(&themes))).unwrap();
    let moved = place(&export, planned, Some(Beside::After(&themes))).unwrap_or(moved);
    assert_eq!(titles(&moved), ["Sort", "Themes", "Export"]);
    assert_eq!(moved.order.rule, Rule::Mine);
    // Moving within a column is no change of the card.
    assert!(!card(&moved, "Sort").card.edited);
    assert_eq!(titles(&it.scan().await), ["Sort", "Themes", "Export"]);

    // Into another column, next to nothing there.
    let doing = place(&sort, (Stage::Doing, false), None).unwrap();
    assert_eq!(card(&doing, "Sort").card.stage, Stage::Doing);
    assert!(!doing.order.mine.contains(&sort));
    let refused = place(&sort, planned, Some(Beside::Before("gone")));
    assert_eq!(refused.unwrap_err().code, "unknown_card");
    assert_eq!(workspace.board(&it.id).unwrap(), doing);

    // Back to the order before.
    let back = workspace.arrange_board(&it.id, board.order.rule, Some(board.order.mine), None);
    let back = back.unwrap();
    assert_eq!((back.order.rule, back.order.mine.len()), (Rule::Weight, 0));
}

#[tokio::test]
async fn words_are_found_in_conversations_that_may_be_read() {
    let it = fixture().await;
    let reply = "The Invoice\nhad a wrong total.\n\n## Not done yet\n- Paging for the list\n";
    it.talk("a", "Sums", "01", "Look at the totals", reply);
    it.talk("b", "Other", "02", "Something else", "Fine.");
    it.scan().await;
    let find = async |words: &[&str]| {
        let found = it.workspace.mentions(&it.id, &list(words)).await.unwrap();
        let found = found.into_iter().map(|found| (found.card, found.quote));
        found.collect::<Vec<_>>()
    };
    let found = find(&["INVOICE", "look"]).await;
    let board = it.workspace.board(&it.id).unwrap();
    // The card for what was left open does not repeat it.
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, card(&board, "Sums").card.id);
    assert!(
        found[0].1.starts_with("The Invoice had a wrong total."),
        "{}",
        found[0].1
    );
    assert!(find(&["invoice", "else"]).await.is_empty());

    let refused = Settings {
        read_claude: Some(false),
        ..settings()
    };
    it.workspace.save_settings(refused).unwrap();
    assert!(find(&["invoice"]).await.is_empty());
}

#[tokio::test]
async fn a_model_proposes_an_order_and_the_user_takes_it_over() {
    let reply = json!({
        "overview": "Fine.",
        "cards": [{ "title": "Paging", "note": "", "stage": "planned", "conversations": [1], "replaces": [] }],
        "order": [
            { "card": "D1", "reason": "The others need it" },
            { "card": "N1", "reason": "Small" },
            { "card": "N7", "reason": "Made up" }
        ]
    });
    let server = FakeServer::streaming(&chat_reply(&reply.to_string())).await;
    let it = fixture().await;
    let change = ProviderChange {
        name: None,
        base_url: server.url.clone(),
        model: "test-model".to_owned(),
        key: None,
    };
    it.workspace.save_provider("custom", change).await.unwrap();
    let settings = Settings {
        default_provider: Some("custom".to_owned()),
        ..settings()
    };
    it.workspace.save_settings(settings).unwrap();
    it.talk("a", "[WIP] Lists", "01", "Add paging", "Done.");
    it.workspace
        .add_card(&it.id, "[!!] Sign-in", "", Stage::Planned)
        .unwrap();
    let (progress, mut events) = mpsc::channel(16);
    let listen = async { while events.recv().await.is_some() {} };
    let work = async {
        let progress = progress;
        let summary = it
            .workspace
            .summarize_board(&it.id, Language::English, &progress);
        summary.await
    };
    let board = tokio::join!(work, listen).0.unwrap();
    // It is only a proposal.
    assert_eq!(board.order.rule, Rule::Weight);
    assert!(board.order.suggested_at.is_some());
    let advice = |title: &str| card(&board, title).advice.clone();
    assert_eq!(advice("Sign-in").as_deref(), Some("The others need it"));
    assert_eq!(advice("Paging").as_deref(), Some("Small"));
    assert_eq!(advice("Export"), None);
    let (_, sent) = server.last_request();
    assert!(sent.to_string().contains("1. [planned !!] Sign-in"));

    let sorted = it
        .workspace
        .arrange_board(&it.id, Rule::Suggested, None, None);
    let sorted = sorted.unwrap();
    assert_eq!(titles(&sorted)[..2], ["Sign-in", "Paging"]);
    let all = sorted.cards.iter().map(|shown| shown.card.id.clone());
    let mine = it
        .workspace
        .arrange_board(&it.id, Rule::Mine, Some(all.collect()), None);
    // Without the proposal, the order of the user stays.
    it.workspace.forget_summary(&it.id).unwrap();
    assert_eq!(mine.unwrap().order.rule, Rule::Mine);
    let left = it.workspace.board(&it.id).unwrap();
    assert_eq!(
        (left.order.rule, &left.order.suggested_at),
        (Rule::Mine, &None)
    );
    assert_eq!(card(&left, "Sign-in").advice, None);
}
