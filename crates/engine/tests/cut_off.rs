//! A board that was saved only in part.
#![allow(clippy::unwrap_used)]

mod common;

use std::path::PathBuf;

use common::talks::{Fixture, fixture};
use owo_git_domain::board::Stage;

struct Dice(u64);

impl Dice {
    fn roll(&mut self, sides: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % sides as u64) as usize
    }
}

async fn scan(it: &Fixture) {
    let board = it.workspace.scan_board(&it.id, None, None);
    board.await.unwrap();
}

/// Two files are written one after the other. If the program is stopped in
/// between, the change never happened, and nothing of the user is lost.
#[tokio::test]
async fn being_stopped_between_the_two_files_loses_nothing() {
    let it = fixture().await;
    it.repo.write("TODO.md", "- [ ] Tests\n- [ ] Sort\n");
    it.repo.commit("docs: list");
    it.repo.git(&["checkout", "-q", "-b", "other"]);
    it.repo.write("TODO.md", "- [ ] Tests\n- [ ] [WIP] Tests\n");
    it.repo.commit("docs: another list");
    let file = it.home.path().join(format!("boards/{}.json", it.id));
    let mut dice = Dice(20_261_226);
    let second = file.with_extension("more.json");
    let read = |file: &PathBuf| std::fs::read(file).ok();
    let mut cut_off = 0;
    for round in 0..120 {
        let before = it.workspace.board(&it.id).unwrap();
        let first = read(&file);
        let old = read(&second);
        let ids = before.cards.len().max(1);
        let card = before.cards.get(dice.roll(ids));
        match (dice.roll(7), card) {
            (0, Some(card)) => {
                let weight = Some(dice.roll(4) as u8);
                it.workspace.weigh_card(&it.id, card, weight).unwrap();
            }
            (1, Some(card)) => {
                let label = ["one", "two", "three"][dice.roll(3)].to_owned();
                it.workspace.label_card(&it.id, card, &[label]).unwrap();
            }
            (2, Some(card)) if card.finished.is_empty() => {
                let stage = [Stage::Doing, Stage::Review, Stage::Archived][dice.roll(3)];
                let title = format!("Mine {round}");
                let workspace = &it.workspace;
                let change = workspace.change_card(&it.id, card, &title, "", stage, false);
                change.unwrap();
            }
            (3, _) => {
                let title = format!("By hand {round}");
                let add = it.workspace.add_card(&it.id, &title, "", Stage::Idea);
                add.unwrap();
            }
            // Another branch has another list, or none.
            (4, _) => {
                std::fs::remove_file(it.repo.path.join("TODO.md")).ok();
                let branch = ["main", "other"][dice.roll(2)];
                it.repo.git(&["checkout", "-q", "-f", branch]);
                if dice.roll(2) == 0 {
                    std::fs::remove_file(it.repo.path.join("TODO.md")).ok();
                }
                scan(&it).await;
            }
            _ => {
                let mut line = || {
                    let mark = ["", "", "[WIP] ", "[api] "][dice.roll(4)];
                    let word = ["Tests", "Sort", "Export"][dice.roll(3)];
                    let sign = [" ", " ", "x"][dice.roll(3)];
                    format!("- [{sign}] {mark}{word}\n")
                };
                let text: String = (0..5).map(|_| line()).collect();
                it.repo.write("TODO.md", &text);
                scan(&it).await;
            }
        }
        let after = it.workspace.board(&it.id).unwrap();
        if read(&second) == old {
            continue;
        }
        // Only the second file was written.
        let now = read(&file).unwrap();
        match &first {
            Some(first) => std::fs::write(&file, first).unwrap(),
            None => std::fs::remove_file(&file).unwrap(),
        }
        let same_first = first.as_ref() == Some(&now);
        let expected = if same_first { &after } else { &before };
        assert_eq!(it.workspace.board(&it.id).unwrap(), *expected, "{round}");
        // It goes on from there, or from the change that was finished.
        if dice.roll(3) == 0 {
            cut_off += usize::from(!same_first);
            continue;
        }
        std::fs::write(&file, now).unwrap();
        assert_eq!(it.workspace.board(&it.id).unwrap(), after, "{round}");
    }
    assert!(cut_off > 5, "{cut_off}");
}
