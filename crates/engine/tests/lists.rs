//! Tasks of the board that the user wants to have in a file of the project.
#![allow(clippy::unwrap_used)]

mod common;

use std::collections::BTreeMap;

use common::TestRepo;
use owo_git_domain::board::{Origin, Stage};
use owo_git_domain::leaks::Reach;
use owo_git_domain::model::Settings;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{Before, BoardView, Plan, TaskPlan, TaskWish, Workspace};
use tempfile::TempDir;

struct Fixture {
    repo: TestRepo,
    /// Has to stay as long as the workspace. Only read where files have modes.
    #[cfg_attr(not(unix), allow(dead_code))]
    home: TempDir,
    workspace: Workspace,
    id: String,
}

async fn fixture(files: &[(&str, &str)]) -> Fixture {
    let repo = TestRepo::new();
    for (path, text) in files {
        repo.write(path, text);
    }
    if !files.is_empty() {
        repo.commit("docs: plans");
    }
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

fn typed(path: &str, title: &str, stage: Stage) -> TaskWish {
    TaskWish {
        path: Some(path.to_owned()),
        title: Some(title.to_owned()),
        stage,
        cards: Vec::new(),
        merge: Vec::new(),
        seen: Some(0),
    }
}

fn moved(path: &str, cards: &[&str], merge: &[&str]) -> TaskWish {
    let list = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect();
    TaskWish {
        path: Some(path.to_owned()),
        title: None,
        stage: Stage::Idea,
        cards: list(cards),
        merge: list(merge),
        seen: Some(0),
    }
}

impl Fixture {
    async fn scan(&self) -> BoardView {
        let board = self.workspace.scan_board(&self.id, None, None);
        board.await.unwrap()
    }

    async fn plan(&self, wish: &TaskWish) -> TaskPlan {
        self.workspace.plan_tasks(&self.id, wish).await.unwrap()
    }

    /// Notes a card that only this program has, and gives its id.
    fn note(&self, title: &str, note: &str, stage: Stage) -> String {
        let board = self.workspace.add_card(&self.id, title, note, stage);
        id_of(&board.unwrap(), title.rsplit("] ").next().unwrap())
    }

    fn read(&self, path: &str) -> String {
        std::fs::read_to_string(self.repo.path.join(path)).unwrap()
    }

    async fn commit(&self, path: &str, accepted: &[String]) -> Result<String, &'static str> {
        let commit = self
            .workspace
            .commit_list(&self.id, path, "Add a task", accepted, None);
        commit.await.map_err(|error| error.code)
    }
}

fn id_of(board: &BoardView, title: &str) -> String {
    let mut cards = board.cards.iter();
    let shown = cards.find(|shown| shown.card.title == title).unwrap();
    shown.card.id.clone()
}

/// Title, column and where it is kept, in the order of the board.
fn cards(board: &BoardView) -> Vec<(&str, Stage, Origin)> {
    let cards = board.cards.iter().map(|shown| &shown.card);
    cards
        .map(|card| (card.title.as_str(), card.stage, card.origin))
        .collect()
}

const FILE: Origin = Origin::File;
const LIST: &str = "# Next\r\n\r\n- [ ] Export\r\n  - [ ] as PDF\r\n- [x] Sort\r\n";

#[tokio::test]
async fn a_new_task_is_only_in_the_file() {
    let it = fixture(&[("docs/TODO.md", LIST)]).await;
    it.scan().await;
    let wish = typed("docs/TODO.md", "[!api] Import", Stage::Doing);
    let plan = it.plan(&wish).await;
    assert_eq!((plan.line, plan.under.as_str()), (5, "Next"));
    assert_eq!(plan.lines, ["- [ ] [!api] Import"]);
    assert_eq!(plan.branch.as_deref(), Some("main"));
    assert_eq!((plan.pending.len(), plan.hinder), (0, None));
    // Looking at it changes nothing.
    assert_eq!(it.read("docs/TODO.md"), LIST);

    let done = it.workspace.write_tasks(&it.id, &wish).await.unwrap();
    let after = LIST.replace("- [x] Sort", "- [ ] [!api] Import\r\n- [x] Sort");
    assert_eq!(it.read("docs/TODO.md"), after);
    let id = id_of(&done.board, "Import");
    assert_eq!(done.cards, std::slice::from_ref(&id));
    for board in [done.board, it.scan().await] {
        let import: Vec<_> = cards(&board)
            .into_iter()
            .filter(|(title, ..)| *title == "Import")
            .collect();
        assert_eq!(import, [("Import", Stage::Doing, FILE)]);
    }
    // The own file of the program has no copy that could say something else.
    let again = it.workspace.write_tasks(&it.id, &wish).await.unwrap_err();
    assert_eq!(
        (again.code, again.detail.as_str()),
        ("task_known", "Import")
    );
    let plan = it.plan(&wish).await;
    assert_eq!(
        (plan.lines.len(), plan.same[0].line, &plan.same[0].there),
        (0, 5, &id)
    );
}

#[tokio::test]
async fn cards_move_with_everything_the_user_decided() {
    let it = fixture(&[("TODO.md", "- [ ] First\n")]).await;
    it.scan().await;
    let one = it.note("[api] Import", "From two\nplaces", Stage::Doing);
    let two = it.note("Clean up", "", Stage::Done);
    it.workspace.weigh_card(&it.id, &one, Some(3)).unwrap();
    let first = id_of(&it.workspace.board(&it.id).unwrap(), "First");
    let mine = vec![two.clone(), one.clone(), first];
    let rule = owo_git_domain::board::order::Rule::Mine;
    it.workspace
        .arrange_board(&it.id, rule, Some(mine), None)
        .unwrap();

    let wish = moved("TODO.md", &[&one, &two], &[]);
    let done = it.workspace.write_tasks(&it.id, &wish).await.unwrap();
    assert_eq!(
        it.read("TODO.md"),
        "- [ ] First\n- [ ] [api] **Import**: From two places\n- [x] Clean up\n"
    );
    for board in [done.board, it.scan().await] {
        assert_eq!(
            cards(&board),
            [
                ("Clean up", Stage::Done, FILE),
                ("Import", Stage::Doing, FILE),
                ("First", Stage::Planned, FILE),
            ]
        );
        let import = &board.cards[1].card;
        assert_eq!((import.weight(), &import.note[..]), (3, "From two places"));
        assert_eq!(import.labels, ["api"]);
    }
    let gone = it.workspace.write_tasks(&it.id, &wish).await.unwrap_err();
    assert_eq!(gone.code, "unknown_card");
}

#[tokio::test]
async fn the_same_task_is_not_written_twice() {
    let it = fixture(&[("TODO.md", "- [ ] **Export**: as PDF\n")]).await;
    it.scan().await;
    let card = it.note("export!", "and as text", Stage::Review);
    let plan = it.plan(&moved("TODO.md", &[&card], &[])).await;
    assert!(plan.lines.is_empty());
    assert_eq!((plan.same[0].line, plan.same[0].loses_note), (1, true));
    let wish = moved("TODO.md", &[&card], &[]);
    let refused = it.workspace.write_tasks(&it.id, &wish).await.unwrap_err();
    assert_eq!(refused.code, "task_known");
    let wish = moved("TODO.md", &[&card], &[&card]);
    let board = it.workspace.write_tasks(&it.id, &wish).await.unwrap().board;
    assert_eq!(it.read("TODO.md"), "- [ ] **Export**: as PDF\n");
    assert_eq!(cards(&board), [("Export", Stage::Review, FILE)]);
}

/// The card has to stay, and the new lines have to go.
#[cfg(unix)]
#[tokio::test]
async fn nothing_is_there_twice_if_the_board_cannot_be_saved() {
    use std::os::unix::fs::PermissionsExt;
    for (files, path) in [
        (&[("TODO.md", "- [ ] First")][..], "TODO.md"),
        (&[][..], "docs/TODO.md"),
    ] {
        let it = fixture(&[&[("a.txt", "a")], files].concat()).await;
        it.scan().await;
        let card = it.note("Import", "", Stage::Idea);
        let boards = it.home.path().join("boards");
        let allow = |mode| {
            let mode = std::fs::Permissions::from_mode(mode);
            std::fs::set_permissions(&boards, mode).unwrap();
        };
        allow(0o500);
        let wish = moved(path, &[&card], &[]);
        let failed = it.workspace.write_tasks(&it.id, &wish).await;
        allow(0o700);
        // Root may write everywhere, and then there is nothing to see.
        let Err(_) = failed else { return };
        match files.first() {
            Some((path, text)) => assert_eq!(it.read(path), *text),
            None => assert!(!it.repo.path.join(path).exists()),
        }
        let board = it.scan().await;
        let own = cards(&board);
        assert!(own.contains(&("Import", Stage::Idea, Origin::Manual)));
        assert_eq!(own.len(), 1 + files.len());
    }
}

#[tokio::test]
async fn a_list_that_is_full_stays_as_it_is() {
    let full = "- [ ] a\n".repeat(150);
    let it = fixture(&[("TODO.md", &full)]).await;
    let card = it.note("Import", "", Stage::Idea);
    let wish = moved("TODO.md", &[&card], &[]);
    let refused = it.workspace.write_tasks(&it.id, &wish).await.unwrap_err();
    assert_eq!(refused.code, "list_full");
    assert_eq!(it.read("TODO.md"), full);
    assert!(it.scan().await.cards.iter().any(|one| one.card.id == card));
}

#[tokio::test]
async fn a_project_without_a_list_gets_one() {
    let it = fixture(&[("PLAN.md", "# Plan\n- [ ] a\n")]).await;
    let mut wish = typed("PLAN.md", "Import", Stage::Planned);
    let plan = it.plan(&wish).await;
    let places: Vec<_> = plan
        .places
        .iter()
        .map(|one| (&one.path[..], one.exists))
        .collect();
    // The boxes of a plan are steps, so a task has no place there.
    assert_eq!(places, [("TODO.md", false), ("docs/TODO.md", false)]);
    assert_eq!(plan.lines, ["# TODO", "", "- [ ] Import"]);
    let refused = it.workspace.write_tasks(&it.id, &wish).await.unwrap_err();
    assert_eq!(refused.code, "bad_request");
    wish.path = Some("docs/TODO.md".to_owned());
    let board = it.workspace.write_tasks(&it.id, &wish).await.unwrap().board;
    assert_eq!(it.read("docs/TODO.md"), "# TODO\n\n- [ ] Import\n");
    assert!(cards(&board).contains(&("Import", Stage::Planned, FILE)));
    assert!(it.commit("docs/TODO.md", &[]).await.is_ok());
}

#[tokio::test]
async fn an_ignored_list_is_read_once_the_user_chose_it() {
    let it = fixture(&[(".gitignore", "TODO.md\n")]).await;
    it.repo.write("TODO.md", "- [ ] Secret plan\n");
    assert!(it.scan().await.cards.is_empty());
    let wish = typed("TODO.md", "Import", Stage::Planned);
    let plan = it.plan(&wish).await;
    assert!(plan.places[0].exists && !plan.places[0].used);
    assert_eq!(serde_json::to_value(plan.hinder).unwrap(), "ignored");
    it.workspace.write_tasks(&it.id, &wish).await.unwrap();
    assert_eq!(it.scan().await.cards.len(), 2);
    assert!(it.commit("TODO.md", &[]).await.is_err());
    // Not through a path that leads out of the project.
    std::fs::write(it.repo.path.with_file_name("TODO.md"), "- [ ] x\n").unwrap();
    let files = BTreeMap::from([("../TODO.md".to_owned(), true)]);
    let board = it.workspace.scan_board(&it.id, None, Some(files)).await;
    assert_eq!(board.unwrap().cards.len(), 2);
}

#[tokio::test]
async fn a_commit_has_this_file_and_nothing_else() {
    let it = fixture(&[("TODO.md", "- [ ] First\n")]).await;
    it.repo.write("TODO.md", "- [ ] First\n- [ ] Second\n");
    it.repo.write("file.txt", "changed\n");
    it.repo.git(&["add", "file.txt"]);
    let wish = typed("TODO.md", "Import", Stage::Planned);
    // What else would go along is shown before.
    let plan = it.plan(&wish).await;
    assert_eq!((plan.pending.len(), plan.pending[0].hunks.len()), (1, 1));
    it.workspace.write_tasks(&it.id, &wish).await.unwrap();

    let plan = Plan::CommitFile {
        path: "TODO.md".to_owned(),
        message: "Add a task".to_owned(),
    };
    let forecast = it.workspace.forecast(&it.id, &plan).await.unwrap();
    let files = forecast.rehearsal.unwrap().files;
    assert!(
        files.iter().all(|file| file.path != "file.txt"),
        "{files:?}"
    );
    let commit =
        it.workspace
            .commit_list(&it.id, "TODO.md", "Add a task", &[], Some(&forecast.seen));
    commit.await.unwrap();
    let last = it.repo.git(&["show", "--format=%s", "--name-only", "HEAD"]);
    assert_eq!(
        last.split_whitespace().collect::<Vec<_>>(),
        ["Add", "a", "task", "TODO.md"]
    );
    let status = it.repo.git(&["status", "--porcelain"]);
    assert_eq!(status.trim(), "M  file.txt");
    assert_eq!(
        it.commit("TODO.md", &[]).await,
        Err("git_nothing_to_commit")
    );
    assert_eq!(it.commit("file.txt", &[]).await, Err("bad_request"));
}

#[tokio::test]
async fn what_is_written_stays_if_it_cannot_be_committed() {
    let it = fixture(&[("TODO.md", "- [ ] First\n")]).await;
    let token = format!("ghp_{}", "q7Rt2mZx9KpLw4VbN8sYc3HdF6gJ5TkP1aQe");
    let title = format!("Replace {token}");
    let wish = typed("TODO.md", &title, Stage::Planned);
    it.workspace.write_tasks(&it.id, &wish).await.unwrap();
    assert_eq!(it.commit("TODO.md", &[]).await, Err("secrets_found"));
    assert!(it.read("TODO.md").contains(&token));
    // It can be tried again after the user has looked at it.
    let before = Before::CommitFile {
        path: "TODO.md".to_owned(),
    };
    let seen = it
        .workspace
        .look_for_secrets(&it.id, &before)
        .await
        .unwrap();
    let accepted: Vec<String> = seen.findings.iter().map(|one| one.id.clone()).collect();
    assert_eq!(accepted.len(), 1);
    it.repo.git(&["checkout", "-q", "--detach"]);
    let plan = it.plan(&wish).await;
    assert_eq!(serde_json::to_value(plan.hinder).unwrap(), "detached");
    assert_eq!(it.commit("TODO.md", &accepted).await, Err("git_detached"));
    it.repo.git(&["checkout", "-q", "main"]);
    assert!(it.commit("TODO.md", &accepted).await.is_ok());
}

#[tokio::test]
async fn a_task_on_another_branch_is_not_lost() {
    let it = fixture(&[("TODO.md", "- [ ] First\n")]).await;
    it.repo.git(&["switch", "-q", "-c", "work"]);
    let wish = typed("TODO.md", "Import", Stage::Review);
    it.workspace.write_tasks(&it.id, &wish).await.unwrap();
    it.commit("TODO.md", &[]).await.unwrap();
    it.repo.git(&["switch", "-q", "main"]);
    let board = it.scan().await;
    assert_eq!(cards(&board), [("First", Stage::Planned, FILE)]);
    let away: Vec<_> = board
        .away
        .iter()
        .map(|one| (&one.branch[..], &one.path[..], one.count))
        .collect();
    assert_eq!(away, [("work", "TODO.md", 1)]);
    // Only where it is, not what it says.
    let kept = std::fs::read_to_string(board.kept_in.replace(".json", ".more.json")).unwrap();
    assert!(kept.contains("work") && !kept.contains("Import"));
    it.repo.git(&["switch", "-q", "work"]);
    let board = it.scan().await;
    assert!(board.away.is_empty());
    assert!(cards(&board).contains(&("Import", Stage::Review, FILE)));
}

#[tokio::test]
async fn who_can_read_it_depends_on_the_remote() {
    let it = fixture(&[]).await;
    let readers = || it.workspace.readers(&it.id);
    assert_eq!(readers().await.unwrap(), Reach::Local);
    it.repo.with_remote();
    assert_eq!(readers().await.unwrap(), Reach::Private);
}
