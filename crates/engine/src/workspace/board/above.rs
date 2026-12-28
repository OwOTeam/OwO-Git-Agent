//! Unsharing the parent must not wait behind a scan of Git and conversations.
use super::{BTreeMap, Board, BoardView, Boards, Result, Workspace, lock};

impl Boards {
    fn revision(&self, id: &str) -> u64 {
        lock(&self.withdrawals).get(id).copied().unwrap_or_default()
    }
}

impl Workspace {
    pub(super) fn begin_scan(&self, id: &str, above: Option<bool>) -> Result<u64> {
        if above != Some(false) {
            return Ok(self.boards.revision(id));
        }
        // Invalidate both running and queued scans. Increment under the same
        // board lock as the check just before writing back the scan results.
        self.change_above(id, || {
            self.change_board(id, |board| {
                *lock(&self.boards.withdrawals)
                    .entry(id.to_owned())
                    .or_default() += 1;
                board.above.wanted = Some(false);
                board.above.used = false;
                Ok(())
            })?;
            Ok(self.boards.revision(id))
        })
    }

    pub(super) fn finish_scan(
        &self,
        id: &str,
        revision: u64,
        changed: bool,
        choices: BTreeMap<String, bool>,
        merge: impl FnOnce(&mut Board),
    ) -> Result<BoardView> {
        let save = || {
            self.change_board(id, |board| {
                // A stale scan can still save the file choices the user made.
                board.files.extend(choices);
                if self.boards.revision(id) == revision {
                    merge(board);
                }
                Ok(())
            })
        };
        if changed && self.boards.revision(id) == revision {
            self.change_above(id, save)
        } else {
            save()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::{Home, new_entry};
    use crate::workspace::requests::ToolTime;
    use owo_git_domain::board::Agent;
    use owo_git_domain::visits::Visitor;

    #[tokio::test]
    async fn cancelling_the_parent_takes_effect_even_behind_a_blocked_scan() {
        let home = tempfile::tempdir().unwrap();
        let ws = Workspace::open(Home::isolated_in(home.path())).unwrap();
        let id = ws.restore(new_entry(home.path())).unwrap().id;
        ws.change_board(&id, |board| {
            board.above.wanted = Some(true);
            board.above.used = true;
            Ok(())
        })
        .unwrap();
        let access = ws.start_reading(
            &id,
            &Visitor::default(),
            Some(Agent::Claude),
            "one",
            ToolTime::new(),
        );
        let _busy = ws.boards.scans.wait(&id).await;
        let revision = ws.begin_scan(&id, Some(true)).unwrap();
        assert!(!access.cancelled.is_cancelled());
        tokio::select! {
            biased;
            _ = ws.scan_board(&id, Some(false), None) => panic!("scan was blocked"),
            () = tokio::task::yield_now() => {}
        }
        assert!(access.cancelled.is_cancelled());
        ws.finish_scan(&id, revision, true, BTreeMap::new(), |board| {
            board.above.wanted = Some(true);
            board.above.used = true;
        })
        .unwrap();
        let above = ws.load_board(&id).unwrap().above;
        assert_eq!(above.wanted, Some(false));
        assert!(!above.used);
    }
}
