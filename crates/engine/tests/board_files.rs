//! Version 0.1.0 still reads a board that a newer version has written.
#![allow(clippy::unwrap_used)]

mod common;
#[path = "board_files/cut_off.rs"]
mod cut_off;

use std::path::PathBuf;

use common::TestRepo;
use owo_git_domain::board::Stage;
use owo_git_domain::model::Settings;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{BoardView, Workspace};
use serde_json::{Value, json};
use tempfile::TempDir;

/// The types of version 0.1.0, which refuses what it does not know. They must
/// never follow the current ones.
mod version_0_1_0 {
    use std::collections::BTreeMap;

    use serde::{Deserialize, Serialize};

    macro_rules! words {
        ($name:ident: $($word:ident)*) => {
            #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
            #[serde(rename_all = "snake_case")]
            pub enum $name { $($word),* }
        };
    }
    words!(Agent: Claude Codex);
    words!(Stage: Idea Planned Doing Done Dropped);
    words!(Origin: Manual Talk Leftover Model File);
    words!(Reason: Marked Waiting Paused Answered StepsLeft Unanswered Resting Mentioned Offered
        Postponed TakenUp Listed Ticked Begun Unsorted);

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct File {
        pub schema_version: u32,
        pub content: Board,
    }

    #[derive(Debug, Default, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct Board {
        pub cards: Vec<Card>,
        pub scanned_at: Option<String>,
        pub talks: usize,
        pub overview: Option<Overview>,
        pub above: Above,
        pub files: BTreeMap<String, bool>,
        pub shelf: Vec<Listed>,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Overview {
        pub text: String,
        pub at: String,
        pub left_out: usize,
    }

    #[derive(Debug, Default, Serialize, Deserialize)]
    #[serde(default, deny_unknown_fields)]
    pub struct Above {
        pub wanted: Option<bool>,
        pub used: bool,
        pub talks: usize,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Listed {
        pub path: String,
        pub used: bool,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Card {
        pub id: String,
        pub title: String,
        #[serde(default)]
        pub note: String,
        pub stage: Stage,
        pub origin: Origin,
        #[serde(default)]
        pub reason: Option<Reason>,
        #[serde(default)]
        pub labels: Vec<String>,
        #[serde(default)]
        pub open_steps: Vec<String>,
        #[serde(default)]
        pub sources: Vec<Source>,
        #[serde(default)]
        pub file: Option<Paper>,
        #[serde(default)]
        pub unsorted: bool,
        #[serde(default)]
        pub edited: bool,
        #[serde(default)]
        pub found_stage: Option<Stage>,
        #[serde(default)]
        pub merged_into: Option<String>,
        pub updated_at: String,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Source {
        pub agent: Agent,
        pub talk: String,
        pub title: String,
        pub at: String,
        pub quote: String,
    }

    #[derive(Debug, Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    pub struct Paper {
        pub path: String,
        pub line: Option<usize>,
        pub done: usize,
        pub all: usize,
    }
}
use version_0_1_0 as old;

const LIST: &str = "- [ ] Export\n- [ ] [review] Paging\n- [ ] [archived] Import\n- [x] Sort\n\
    - [x] **Search**: in all lists\n";

struct Fixture {
    repo: TestRepo,
    home: TempDir,
    workspace: Workspace,
    id: String,
}

async fn fixture() -> Fixture {
    let repo = TestRepo::new();
    repo.write("TODO.md", LIST);
    repo.commit("docs: list");
    let home = tempfile::tempdir().unwrap();
    let workspace = Workspace::open(Home::isolated_in(home.path())).unwrap();
    let settings = Settings {
        read_claude: Some(false),
        read_codex: Some(false),
        ..Settings::default()
    };
    workspace.save_settings(settings).unwrap();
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

    fn file(&self) -> PathBuf {
        self.home.path().join(format!("boards/{}.json", self.id))
    }

    /// Reads the file as version 0.1.0 does, and lets it change something.
    fn in_the_old_version(&self, change: impl FnOnce(&mut old::Board)) {
        let mut file: old::File =
            serde_json::from_slice(&std::fs::read(self.file()).unwrap()).unwrap();
        assert_eq!(file.schema_version, 1);
        change(&mut file.content);
        std::fs::write(self.file(), serde_json::to_vec(&file).unwrap()).unwrap();
    }
}

fn cards(board: &BoardView) -> Vec<(&str, Stage)> {
    let cards = board.cards.iter();
    let mut cards: Vec<_> = cards
        .map(|shown| (&shown.card.title[..], shown.card.stage))
        .collect();
    cards.sort_unstable_by_key(|(title, _)| *title);
    cards
}

#[tokio::test]
async fn going_back_to_the_old_version_and_forward_again_loses_nothing() {
    let it = fixture().await;
    it.scan().await;
    let noted = it
        .workspace
        .add_card(&it.id, "[review] By hand", "", Stage::Idea);
    let expected = [
        ("By hand", Stage::Review),
        ("Export", Stage::Planned),
        ("Import", Stage::Archived),
        ("Paging", Stage::Review),
        ("TODO.md", Stage::Done),
    ];
    assert_eq!(cards(&noted.unwrap()), expected);

    // Every card is there, in the column that comes closest.
    it.in_the_old_version(|board| {
        let stage = |title: &str| {
            let mut cards = board.cards.iter();
            cards.find(|card| card.title == title).unwrap().stage
        };
        assert_eq!(board.cards.len(), expected.len());
        assert_eq!(stage("By hand"), old::Stage::Doing);
        assert_eq!(stage("Paging"), old::Stage::Doing);
        assert_eq!(stage("Import"), old::Stage::Done);
    });
    let view = it.workspace.board(&it.id).unwrap();
    assert_eq!(cards(&view), expected);

    // Labels and importance by hand, while the old version reads the file again.
    let paging = view.cards.iter().find(|card| card.card.title == "Paging");
    let paging = &paging.unwrap().card.id;
    let labels = ["!mine".to_owned()];
    it.workspace.label_card(&it.id, paging, &labels).unwrap();
    it.in_the_old_version(|board| {
        let mut cards = board.cards.iter_mut();
        let card = cards.find(|card| card.title == "Paging").unwrap();
        assert_eq!(std::mem::take(&mut card.labels), ["!mine"]);
    });

    // What was moved there stays moved.
    it.in_the_old_version(|board| {
        let mut cards = board.cards.iter_mut();
        let card = cards.find(|card| card.title == "By hand").unwrap();
        card.stage = old::Stage::Planned;
    });
    let again = it.scan().await;
    assert!(cards(&again).contains(&("By hand", Stage::Planned)));
    assert!(cards(&again).contains(&("Paging", Stage::Review)));
    let labels = again.cards.iter().flat_map(|card| &card.card.labels);
    assert_eq!(labels.collect::<Vec<_>>(), ["!mine"]);
    let finished = again.cards.iter().find(|card| !card.finished.is_empty());
    assert_eq!(finished.unwrap().finished[1].note, "in all lists");
}

#[tokio::test]
async fn a_line_with_another_mark_is_the_same_card_in_both_versions() {
    let it = fixture().await;
    let board = it.scan().await;
    let export = board.cards.iter().find(|one| one.card.title == "Export");
    let export = &export.unwrap().card.id;
    // What version 0.1.0 works out for `Export` in `TODO.md`.
    assert_eq!(export, "844e6649806411fa");
    let workspace = &it.workspace;
    let labels = ["mine".to_owned()];
    workspace.label_card(&it.id, export, &labels).unwrap();
    workspace.weigh_card(&it.id, export, Some(3)).unwrap();
    let moved = workspace.change_card(&it.id, export, "Mine", "", Stage::Doing, false);
    moved.unwrap();

    let mark = |mark: &str| {
        let list = LIST.replacen("Export", &format!("[{mark}] Export"), 1);
        it.repo.write("TODO.md", &list);
    };
    mark("WIP");
    it.scan().await;
    // It finds the card under the id that it works out itself, and moves it.
    it.in_the_old_version(|board| {
        let mut cards = board.cards.iter_mut();
        let card = cards.find(|card| card.id == "9cdf01d16bc2489b").unwrap();
        assert_eq!((&card.title[..], card.stage), ("Mine", old::Stage::Doing));
        assert_eq!(card.labels, ["mine"]);
        card.stage = old::Stage::Planned;
    });
    mark("WIP-api");
    let board = it.scan().await;
    let mine = board.cards.iter().find(|one| one.card.title == "Mine");
    let mine = mine.unwrap();
    assert_eq!(mine.card.id, "318da5d91236cc16");
    assert_eq!(
        (mine.card.stage, mine.own_weight),
        (Stage::Planned, Some(3))
    );
    assert_eq!(mine.card.labels, ["api", "mine"]);
    assert!(mine.renamed && cards(&board).len() == 4);
}

#[tokio::test]
async fn a_board_of_the_old_version_is_taken_over() {
    let it = fixture().await;
    let card = |title: &str, stage: &str| {
        json!({ "id": title, "title": title, "stage": stage, "origin": "manual", "edited": true,
            "updated_at": "2026-12-01T10:00:00Z" })
    };
    let content = json!({ "cards": [card("One", "doing"), card("Two", "dropped")] });
    let write = |content: &Value| {
        std::fs::create_dir_all(it.file().parent().unwrap()).unwrap();
        let file = json!({ "schema_version": 1, "content": content });
        std::fs::write(it.file(), file.to_string()).unwrap();
    };
    write(&content);
    let board = it.workspace.board(&it.id).unwrap();
    assert_eq!(
        cards(&board),
        [("One", Stage::Doing), ("Two", Stage::Dropped)]
    );

    // A second file that cannot be read stops everything, and nothing is lost.
    let second = it.file().with_extension("more.json");
    std::fs::write(&second, "{ damaged").unwrap();
    let add = it.workspace.add_card(&it.id, "Three", "", Stage::Idea);
    assert_eq!(add.unwrap_err().code, "bad_file");
    assert_eq!(std::fs::read_to_string(&second).unwrap(), "{ damaged");
}

#[tokio::test]
async fn old_ticks_go_nowhere_but_into_the_archive() {
    let it = fixture().await;
    let board = it.scan().await;
    let shown = board.cards.iter().find(|card| !card.finished.is_empty());
    let card = shown.unwrap().card.id.clone();
    let move_to = |stage, unsorted| {
        let changed = it
            .workspace
            .change_card(&it.id, &card, "Other", "", stage, unsorted);
        changed.map_err(|error| error.code)
    };
    assert_eq!(move_to(Stage::Planned, false).unwrap_err(), "bad_request");
    assert_eq!(move_to(Stage::Done, true).unwrap_err(), "bad_request");
    let away = move_to(Stage::Archived, false).unwrap();
    // It keeps the name of its file.
    assert!(cards(&away).contains(&("TODO.md", Stage::Archived)));
    assert!(cards(&it.scan().await).contains(&("TODO.md", Stage::Archived)));
}
