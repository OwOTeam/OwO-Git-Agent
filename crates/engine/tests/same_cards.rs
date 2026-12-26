//! What stays the same on a board while somebody changes marks and titles
//! elsewhere: in a file of the project, or in the list of an agent.
#![allow(clippy::unwrap_used)]

mod common;

use common::talks::{Fixture, fixture};
use owo_git_domain::board::lookup::Shown;
use owo_git_domain::board::order::{Beside, Rule};
use owo_git_domain::board::{Agent, Stage};
use owo_git_engine::workspace::{BoardView, ClaimWish, TaskWish};
use serde_json::{Value, json};

const LIST: &str = "# To do\r\n\r\n- [ ] Export\r\n- [ ] Sort\r\n- [ ] Themes\r\n";

async fn scan(it: &Fixture) -> BoardView {
    let board = it.workspace.scan_board(&it.id, None, None);
    board.await.unwrap()
}

fn card<'a>(board: &'a BoardView, title: &str) -> &'a Shown {
    let mut cards = board.cards.iter();
    cards.find(|shown| shown.card.title == title).unwrap()
}

/// Leaves a conversation where Codex would. It has no title of its own.
fn codex(it: &Fixture, id: &str, text: &str) {
    let event = |at: &str, kind: &str, payload: Value| json!({ "timestamp": at, "type": kind, "payload": payload });
    let request = json!({ "type": "message", "role": "user", "content": [{ "type": "input_text", "text": text }] });
    let done = json!({ "type": "task_complete", "last_agent_message": "Sorted." });
    let begin = json!({ "id": id, "cwd": it.repo.path });
    let events = [
        event("2026-12-02T10:00:00Z", "session_meta", begin),
        event("2026-12-02T10:00:01Z", "response_item", request),
        event("2026-12-02T10:05:00Z", "event_msg", done),
    ];
    let text: String = events.iter().map(|event| format!("{event}\n")).collect();
    let folder = it.home.path().join("agents/codex/sessions/2026/12/02");
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join(format!("rollout-{id}.jsonl")), text).unwrap();
}

/// Codex adds a line for each new title and leaves the conversation alone.
fn name(it: &Fixture, titles: &[(&str, &str)]) {
    let line = |(id, title): &(&str, &str)| json!({ "id": id, "thread_name": title }).to_string();
    let lines: Vec<String> = titles.iter().map(line).collect();
    let file = it.home.path().join("agents/codex/session_index.jsonl");
    std::fs::write(file, lines.join("\n")).unwrap();
}

#[tokio::test]
async fn a_line_that_somebody_marks_keeps_its_card() {
    let it = fixture().await;
    it.repo.write("TODO.md", LIST);
    it.repo.commit("docs: list");
    codex(&it, "c1", "Write the export");
    let board = scan(&it).await;
    let (workspace, id) = (&it.workspace, &it.id);
    let export = card(&board, "Export").card.id.clone();
    let sort = card(&board, "Sort").card.id.clone();
    // The user puts it into a column, last of two, and adds all there is to add.
    let doing = (Stage::Doing, false);
    workspace.place_card(id, &sort, doing, None).unwrap();
    let beside = Some(Beside::After(&sort));
    workspace.place_card(id, &export, doing, beside).unwrap();
    let labels = ["mine".to_owned()];
    workspace.label_card(id, &export, &labels).unwrap();
    workspace.weigh_card(id, &export, Some(3)).unwrap();
    let wish = ClaimWish {
        agent: Agent::Codex,
        talk: Some("c1".to_owned()),
        task: None,
        claimed: true,
    };
    workspace.claim_card(id, &export, &wish).unwrap();

    // An agent says in the file that it has begun.
    let marked = LIST.replace("Export", "[WIP-api] Export");
    it.repo.write("TODO.md", &marked);
    let same = |board: &BoardView, labels: &[&str], stage: Stage| {
        let shown = card(board, "Export");
        assert_eq!((shown.card.stage, shown.own_weight), (stage, Some(3)));
        assert_eq!(shown.card.labels, labels);
        assert_eq!(shown.workers.len(), 1);
        let from_file = board.cards.iter().filter(|one| one.card.file.is_some());
        assert_eq!(from_file.count(), 3);
    };
    let board = scan(&it).await;
    same(&board, &["api", "mine"], Stage::Doing);
    let marked = &card(&board, "Export").card.id;
    assert_ne!(*marked, export);
    let place = |id: &String| board.order.mine.iter().position(|other| other == id);
    assert_eq!(board.order.rule, Rule::Mine);
    assert_eq!(place(marked), place(&sort).map(|at| at + 1));

    // Another branch has the line as it was. The user goes there and back, and
    // only the column is what each of the lines says.
    it.repo.git(&["checkout", "-q", "-b", "work"]);
    it.repo.commit("docs: begin with the export");
    it.repo.git(&["checkout", "-q", "main"]);
    let board = scan(&it).await;
    same(&board, &["mine"], Stage::Planned);
    assert_eq!(card(&board, "Export").card.id, export);
    it.repo.git(&["checkout", "-q", "work"]);
    same(&scan(&it).await, &["api", "mine"], Stage::Doing);
}

#[tokio::test]
async fn a_ticked_line_can_be_in_the_archive() {
    let it = fixture().await;
    it.repo
        .write("TODO.md", "- [x] [archived] Export\n- [ ] Sort\n");
    it.repo.commit("docs: list");
    let board = scan(&it).await;
    let export = card(&board, "Export");
    assert_eq!(export.card.stage, Stage::Archived);
    // Its box can be cleared, and the mark still says the same.
    let line = export.line.as_ref().unwrap();
    let cleared = it.workspace.tick_line(&it.id, line, false).await;
    let cleared = cleared.unwrap().board;
    assert_eq!(card(&cleared, "Export").card.stage, Stage::Archived);
    assert_eq!(
        it.repo.read("TODO.md"),
        "- [ ] [archived] Export\n- [ ] Sort\n"
    );
}

#[tokio::test]
async fn another_title_in_codex_is_seen_at_the_next_scan() {
    let it = fixture().await;
    codex(&it, "c1", "Sort users by login");
    codex(&it, "c2", "Print shipping labels");
    // Without a title, a conversation is called what the user wanted.
    let board = scan(&it).await;
    assert_eq!(card(&board, "Sort users by login").card.stage, Stage::Done);

    name(&it, &[("c1", "User list"), ("c1", "[review] User list")]);
    let board = scan(&it).await;
    assert_eq!(card(&board, "User list").card.stage, Stage::Review);
    name(&it, &[("c1", "[WIP-api] Users"), ("c2", "Labels")]);
    let board = scan(&it).await;
    let users = &card(&board, "Users").card;
    assert_eq!(
        (users.stage, &users.labels[..]),
        (Stage::Doing, &["api".to_owned()][..])
    );
    assert_eq!(card(&board, "Labels").card.stage, Stage::Done);
    assert_eq!(board.cards.len(), 2);
}

/// The place and the importance of each card with this title.
fn lines(board: &BoardView, title: &str) -> Vec<(usize, Option<u8>)> {
    let cards = board.cards.iter().filter(|one| one.card.title == title);
    let mut lines: Vec<_> = cards
        .map(|one| {
            (
                one.card.file.as_ref().unwrap().line.unwrap(),
                one.own_weight,
            )
        })
        .collect();
    lines.sort_unstable();
    lines
}

#[tokio::test]
async fn a_line_by_hand_keeps_its_card_on_a_branch_without_it() {
    let it = fixture().await;
    it.repo.git(&["branch", "old"]);
    it.repo.write("TODO.md", LIST);
    it.repo.commit("docs: list");
    let export = card(&scan(&it).await, "Export").card.id.clone();
    let labels = ["mine".to_owned()];
    it.workspace.label_card(&it.id, &export, &labels).unwrap();
    let weighed = it.workspace.weigh_card(&it.id, &export, Some(3));
    let before = card(&weighed.unwrap(), "Export").clone();

    it.repo.git(&["checkout", "-q", "old"]);
    let board = scan(&it).await;
    assert!(board.cards.is_empty());
    let away = &board.away[0];
    assert_eq!((&away.branch[..], away.count), ("main", 1));
    it.repo.git(&["checkout", "-q", "main"]);
    let board = scan(&it).await;
    assert_eq!(card(&board, "Export").card.labels, ["mine"]);
    assert_eq!(card(&board, "Export").own_weight, before.own_weight);
    assert_eq!((board.cards.len(), board.away.len()), (3, 0));
}

#[tokio::test]
async fn a_task_that_was_done_before_can_be_written_down_again() {
    let it = fixture().await;
    it.repo.write("TODO.md", "- [ ] Sort\n- [x] Export\n");
    it.repo.commit("docs: list");
    let (workspace, id) = (&it.workspace, &it.id);
    let done = card(&scan(&it).await, "Export").card.id.clone();
    workspace.weigh_card(id, &done, Some(1)).unwrap();
    let noted = workspace.add_card(id, "Export", "", Stage::Doing).unwrap();
    let mut noted = noted.cards.iter().filter(|one| one.card.file.is_none());
    let noted = noted.next().unwrap().card.id.clone();
    workspace.weigh_card(id, &noted, Some(3)).unwrap();
    let wish = TaskWish {
        path: Some("TODO.md".to_owned()),
        title: None,
        stage: Stage::Idea,
        cards: vec![noted],
        merge: Vec::new(),
        seen: None,
    };
    let seen = Some(workspace.plan_tasks(id, &wish).await.unwrap().seen);
    let wish = TaskWish { seen, ..wish };
    let board = workspace.write_tasks(id, &wish).await.unwrap().board;
    assert_eq!(
        it.repo.read("TODO.md"),
        "- [ ] Sort\n- [ ] Export\n- [x] Export\n"
    );
    assert_eq!(lines(&board, "Export"), [(2, Some(3)), (3, Some(1))]);
}

#[tokio::test]
async fn an_old_tick_that_gets_a_mark_leaves_the_other_line_alone() {
    let it = fixture().await;
    it.repo.write("TODO.md", "- [x] Tests\n- [ ] Tests\n");
    it.repo.commit("docs: list");
    let (workspace, id) = (&it.workspace, &it.id);
    let board = scan(&it).await;
    let open = board.cards.iter().find(|one| one.card.stage.is_open());
    let open = open.unwrap();
    workspace.weigh_card(id, open, Some(3)).unwrap();
    workspace
        .label_card(id, open, &["mine".to_owned()])
        .unwrap();
    let text = "- [x] [api] Tests\n- [ ] Tests\n- [x] Old\n";
    it.repo.write("TODO.md", text);
    for _ in 0..3 {
        let board = scan(&it).await;
        assert_eq!(lines(&board, "Tests"), [(2, Some(3))]);
        assert_eq!(card(&board, "Tests").card.labels, ["mine"]);
        assert_eq!(board, workspace.board(id).unwrap());
    }
}

#[tokio::test]
async fn an_old_tick_on_another_branch_does_not_get_the_settings() {
    let it = fixture().await;
    it.repo.write("TODO.md", "- [x] Tests\n");
    it.repo.commit("docs: list");
    it.repo.git(&["branch", "other"]);
    it.repo.write("TODO.md", "- [ ] Tests\n- [x] Tests\n");
    it.repo.commit("docs: again");
    let (workspace, id) = (&it.workspace, &it.id);
    let board = scan(&it).await;
    let open = board.cards.iter().find(|one| one.card.stage.is_open());
    workspace.weigh_card(id, open.unwrap(), Some(3)).unwrap();
    for _ in 0..2 {
        it.repo.git(&["checkout", "-q", "other"]);
        let board = scan(&it).await;
        assert_eq!(lines(&board, "Tests"), [(1, None)]);
        assert_eq!(board.away[0].count, 1);
        it.repo.git(&["checkout", "-q", "main"]);
        let board = scan(&it).await;
        assert_eq!(lines(&board, "Tests"), [(1, Some(3)), (2, None)]);
        assert!(board.away.is_empty());
    }
}
