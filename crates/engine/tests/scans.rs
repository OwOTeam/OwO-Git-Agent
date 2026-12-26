//! What the user does while the board is being read.
//!
//! Git asks a program to show a file before it says who wrote each line. The
//! one in here waits, so a scan stops between reading the file and saving.
#![cfg(unix)]
#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use common::TestRepo;
use owo_git_domain::board::Stage;
use owo_git_domain::board::lookup::Shown;
use owo_git_domain::board::numbering::CardRef;
use owo_git_domain::model::Settings;
use owo_git_engine::store::Home;
use owo_git_engine::workspace::{BoardView, TaskWish, Workspace};
use tempfile::TempDir;
use tokio::task::JoinHandle;

struct Fixture {
    repo: TestRepo,
    home: TempDir,
    workspace: Arc<Workspace>,
    id: String,
}

async fn fixture() -> Fixture {
    let repo = TestRepo::new();
    repo.write("TODO.md", "- [ ] [api] Export\n- [ ] Sort\n");
    repo.write(".gitattributes", "TODO.md diff=slow\n");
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
    let it = Fixture {
        repo,
        home,
        workspace: Arc::new(workspace),
        id,
    };
    let (gate, waits) = (it.gate(), it.waits());
    let show = format!(
        "sh -c 'while [ -e \"{}\" ]; do touch \"{}\"; sleep 0.05; done; cat \"$1\"' -",
        gate.display(),
        waits.display()
    );
    it.repo.git(&["config", "diff.slow.textconv", &show]);
    it
}

impl Fixture {
    fn gate(&self) -> PathBuf {
        self.home.path().join("gate")
    }

    fn waits(&self) -> PathBuf {
        self.home.path().join("waits")
    }

    async fn scan(&self) -> BoardView {
        let board = self.workspace.scan_board(&self.id, None, None);
        board.await.unwrap()
    }

    /// A scan that has read the file and has not saved anything yet.
    async fn half_a_scan(&self) -> JoinHandle<()> {
        std::fs::write(self.gate(), "").unwrap();
        let (workspace, id) = (self.workspace.clone(), self.id.clone());
        let scan = tokio::spawn(async move {
            workspace.scan_board(&id, None, None).await.unwrap();
        });
        while !self.waits().exists() {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        scan
    }

    /// Does something meanwhile, and lets the scan go on once that is over, or
    /// waits for the scan itself.
    async fn finish(&self, scan: JoinHandle<()>, action: JoinHandle<()>) {
        tokio::time::sleep(Duration::from_millis(1500)).await;
        std::fs::remove_file(self.gate()).unwrap();
        scan.await.unwrap();
        action.await.unwrap();
    }
}

fn card<'a>(board: &'a BoardView, title: &str) -> &'a Shown {
    let mut all = board.cards.iter();
    all.find(|shown| shown.card.title == title).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_is_written_meanwhile_keeps_its_card() {
    let it = fixture().await;
    it.scan().await;
    let board = it.workspace.add_card(&it.id, "Paging", "", Stage::Doing);
    let paging = card(&board.unwrap(), "Paging").card.id.clone();
    it.workspace.weigh_card(&it.id, &paging, Some(3)).unwrap();

    let scan = it.half_a_scan().await;
    let (workspace, id) = (it.workspace.clone(), it.id.clone());
    let write = tokio::spawn(async move {
        let wish = TaskWish {
            path: Some("TODO.md".to_owned()),
            title: None,
            stage: Stage::Doing,
            cards: vec![paging],
            merge: Vec::new(),
            seen: Some(0),
        };
        workspace.write_tasks(&id, &wish).await.unwrap();
    });
    it.finish(scan, write).await;

    let board = it.workspace.board(&it.id).unwrap();
    assert_eq!(board.cards.len(), 3);
    let paging = card(&board, "Paging");
    assert!(paging.card.file.is_some());
    assert_eq!(
        (paging.own_weight, paging.card.stage),
        (Some(3), Stage::Doing)
    );
    // And it stays that way.
    assert_eq!(card(&it.scan().await, "Paging").own_weight, Some(3));
}

#[tokio::test(flavor = "multi_thread")]
async fn labels_that_are_written_meanwhile_leave_the_card_alone() {
    let it = fixture().await;
    let export = card(&it.scan().await, "Export").card.id.clone();
    it.workspace.weigh_card(&it.id, &export, Some(2)).unwrap();

    let scan = it.half_a_scan().await;
    let (workspace, id) = (it.workspace.clone(), it.id.clone());
    let write = tokio::spawn(async move {
        let labels = ["web".to_owned()];
        let export = CardRef::new(&export, Some(0));
        let written = workspace.write_labels(&id, export, &labels, "- [ ] [api] Export");
        written.await.unwrap();
    });
    it.finish(scan, write).await;

    let board = it.workspace.board(&it.id).unwrap();
    let export = card(&board, "Export");
    assert_eq!(
        (&export.card.labels[..], export.own_weight),
        (&["web".to_owned()][..], Some(2))
    );
    assert_eq!(board.cards.len(), 2);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_further_folder_has_the_board_of_its_project() {
    let it = fixture().await;
    let export = card(&it.scan().await, "Export").card.id.clone();
    let folder = it.home.path().join("beside");
    let folder = folder.to_str().unwrap();
    it.repo
        .git(&["worktree", "add", "-q", "-b", "beside", folder]);
    let beside = it.workspace.all_trees()[0].project.id.clone();
    assert_ne!(beside, it.id);

    // Both ids stand for the same board, so they have to wait for each other.
    let scan = it.half_a_scan().await;
    let (workspace, id) = (it.workspace.clone(), beside.clone());
    let write = tokio::spawn(async move {
        let labels = ["web".to_owned()];
        let export = CardRef::new(&export, Some(0));
        let written = workspace.write_labels(&id, export, &labels, "- [ ] [api] Export");
        written.await.unwrap();
    });
    it.finish(scan, write).await;

    let board = it.workspace.board(&beside).unwrap();
    assert_eq!(card(&board, "Export").card.labels, ["web"]);
    assert_eq!(board, it.workspace.board(&it.id).unwrap());
    // It is the list of the project that was written.
    let list = |folder: &std::path::Path| std::fs::read_to_string(folder.join("TODO.md")).unwrap();
    assert!(list(&it.repo.path).contains("[web] Export"));
    assert!(list(folder.as_ref()).contains("[api] Export"));
}
