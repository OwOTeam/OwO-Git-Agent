//! The trash of the board: conversations that came to nothing. The rules are
//! in `domain/board/trash.rs`, and ADR-0034 says when a file may be deleted.

use std::collections::BTreeSet;
use std::ops::Deref;

use owo_git_domain::board::replaced::losing_their_beginning;
use owo_git_domain::board::trash::{Piece, Spared, Trashed, all_of, sort_out};
use owo_git_domain::board::{Board, Source, Talk};
use owo_git_domain::time::rfc3339;
use serde::{Deserialize, Serialize};

use super::{Asked, BoardView, Sorted, now, now_seconds};
use crate::error::{EngineError, Result};
use crate::talks::{Protection, Refusal, Removal, STILL_GOING};
use crate::workspace::Workspace;
use crate::workspace::trees::Look;

/// A conversation the user wants to delete, with what they were shown.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SeenTalk {
    pub talk: String,
    pub bytes: u64,
    /// The conversations that lose their beginning.
    #[serde(default)]
    pub beginning_of: Vec<String>,
}

impl SeenTalk {
    fn is(&self, removal: &Removal) -> bool {
        let mut losing = removal.beginning_of.iter();
        self.talk == removal.talk
            && self.bytes == removal.bytes
            && losing.all(|one| self.beginning_of.contains(&one.talk))
    }
}

/// A conversation in the trash, as it is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TrashedView {
    #[serde(flatten)]
    pub item: Trashed,
    /// Its files, the oldest first.
    pub files: Vec<Piece>,
    /// The user deleted the one that took its place.
    pub alone: bool,
}

impl From<Trashed> for TrashedView {
    fn from(item: Trashed) -> Self {
        TrashedView {
            files: item.files.clone(),
            alone: item.alone,
            item,
        }
    }
}

impl Deref for TrashedView {
    type Target = Trashed;

    fn deref(&self) -> &Trashed {
        &self.item
    }
}

/// For one line above the board. Empty once the user has answered it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct TrashNews {
    pub talks: Vec<String>,
    /// Of all their files.
    pub bytes: u64,
}

impl TrashNews {
    pub(super) fn of(board: &Board) -> Self {
        TrashNews {
            talks: board.new_in_trash().map(|item| item.talk.clone()).collect(),
            bytes: board.new_in_trash().map(|item| item.bytes).sum(),
        }
    }
}

/// What became of the conversations the user wanted to delete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RemovedTalks {
    pub board: BoardView,
    pub talks: Vec<Removal>,
}

impl Workspace {
    /// The conversations about a project, each once with all its files, and
    /// those that came to nothing.
    pub(in crate::workspace) async fn sorted_talks(
        &self,
        id: &str,
        look: Look,
        board: &mut Board,
    ) -> Result<Sorted> {
        let talks = self.talks(id, look, &mut board.above).await?;
        let mut sorted = self.sort_out(id, talks, board, Asked::ByUser).await?;
        self.measure(&mut sorted.trash);
        Ok(sorted)
    }

    /// The same for conversations that were read already, without their sizes.
    pub(in crate::workspace) async fn sort_out(
        &self,
        id: &str,
        talks: Vec<Talk>,
        board: &Board,
        asked: Asked,
    ) -> Result<Sorted> {
        let archived = self.archived(board, asked).await?;
        let spared = Spared {
            talks: self.task_conversations(id)?.into_iter().collect(),
            active_since: rfc3339(now_seconds() - STILL_GOING as i64),
            archived: archived.clone(),
            ..board.spared()
        };
        let (talks, trash) = sort_out(talks, &spared);
        Ok(Sorted {
            talks,
            trash,
            archived,
        })
    }

    fn measure(&self, trash: &mut [Trashed]) {
        for item in trash {
            for file in &mut item.files {
                file.bytes = self.boards.library.bytes(item.agent, &file.talk);
            }
            item.bytes = item.files.iter().map(|file| file.bytes).sum();
        }
    }

    /// The preview and the move itself use the same checks, on fresh data each time.
    async fn protected(
        &self,
        sorted: &Sorted,
        talk: &Talk,
        tasks: &[String],
    ) -> Result<Option<Protection>> {
        if sorted.archived.holds(talk) {
            return Ok(Some(Protection::Archived));
        }
        if talk.files().any(|file| tasks.contains(file)) {
            return Ok(Some(Protection::Task));
        }
        self.boards.library.protection(talk).await
    }

    /// Puts conversations into the trash. No file changes, and their cards wait
    /// there with everything the user did to them. All of them, or none.
    pub async fn bin_talks(&self, id: &str, talks: &[String]) -> Result<BoardView> {
        let mut board = self.load_board(id)?;
        let sorted = self.sorted_talks(id, Look::Whole, &mut board).await?;
        // Another window can have put it there already.
        let is_there = |id: &String| board.beyond.binned.iter().any(|one| one.is(id));
        let is_there = |id: &String| is_there(id) || sorted.has_thrown(id);
        let is_new = |id: &String| sorted.talks.iter().any(|talk| talk.is(id)) || !is_there(id);
        let talks: Vec<String> = talks.iter().filter(|id| is_new(id)).cloned().collect();
        let wanted = sorted.find(&talks)?;
        let of_tasks = self.task_conversations(id)?;
        for talk in &wanted {
            let code = match self.protected(&sorted, talk, &of_tasks).await? {
                Some(Protection::Archived) => "talk_archived",
                Some(Protection::Task) => "talk_of_task",
                Some(_) => "talk_running",
                None => continue,
            };
            return Err(EngineError::new(code, talk.id.clone()));
        }
        self.change_board(id, |board| {
            // The first one is at the top of the list.
            for talk in wanted.iter().rev() {
                board.bin(talk, &now());
            }
            Ok(())
        })?;
        self.scan_board(id, None, None).await
    }

    /// The user has heard that these are in the trash now, or back from there.
    pub fn tell_trash(&self, id: &str, talks: &[String]) -> Result<BoardView> {
        self.change_board(id, |board| {
            board.tell(talks);
            Ok(())
        })
    }

    /// Takes conversations out of the trash. The rules never put them there
    /// again, unless `back` is false: then these decide.
    pub async fn put_talks_back(
        &self,
        id: &str,
        talks: &[String],
        back: bool,
    ) -> Result<BoardView> {
        self.change_board(id, |board| {
            board.put_talks_back(talks, back, &now());
            Ok(())
        })?;
        self.scan_board(id, None, None).await
    }

    /// What deleting these conversations would do.
    pub async fn plan_removal(&self, id: &str, talks: &[String]) -> Result<Vec<Removal>> {
        Ok(self.removal_of(id, talks).await?.0)
    }

    /// The same, with the trash as it is now, and not as it was shown.
    async fn removal_of(&self, id: &str, talks: &[String]) -> Result<(Vec<Removal>, Vec<Trashed>)> {
        let mut board = self.load_board(id)?;
        let all = self.talks(id, Look::Whole, &mut board.above).await?;
        let sorted = self.sort_out(id, all.clone(), &board, Asked::ByUser);
        let sorted = sorted.await?;
        let wanted = sorted
            .trash
            .iter()
            .filter(|item| talks.contains(&item.talk));
        let files = |item: &Trashed| item.files.iter().map(|file| file.talk.clone()).collect();
        let known = wanted.map(|item| (item.agent, files(item))).collect();
        let (places, others) = self.all_places_of(id, &board.above).await?;
        let library = &self.boards.library;
        let mut plan = library.plan_removal(known, &places, &others).await?;
        name_the_losing(&mut plan, &all_of(all));
        let mut tasks = None;
        for talk in talks {
            if !plan.iter().any(|removal| removal.talk == *talk) {
                // A conversation still on the board is never eligible for deletion.
                let mut kept = Removal::refused(talk, Refusal::Wanted);
                if let Some(one) = sorted.talks.iter().find(|one| one.is(talk)) {
                    if tasks.is_none() {
                        tasks = Some(self.task_conversations(id)?);
                    }
                    kept.protection = self
                        .protected(&sorted, one, tasks.as_deref().unwrap_or_default())
                        .await?;
                }
                plan.push(kept);
            }
        }
        Ok((plan, sorted.trash))
    }

    /// Deletes conversations that are in the trash and look as they did when
    /// the user agreed.
    pub async fn remove_talks(&self, id: &str, seen: &[SeenTalk]) -> Result<RemovedTalks> {
        let names: Vec<String> = seen.iter().map(|item| item.talk.clone()).collect();
        let (mut talks, trash) = self.removal_of(id, &names).await?;
        for removal in &mut talks {
            if removal.refused.is_some() {
                continue;
            }
            if seen.iter().any(|item| item.is(removal)) {
                self.boards.library.remove(removal).await?;
            } else {
                removal.refused = Some(Refusal::Changed);
            }
        }
        let gone = talks.iter().filter(|one| one.is_gone());
        let gone: Vec<String> = gone.flat_map(|one| one.ids().to_vec()).collect();
        self.change_board(id, |board| {
            board.forget_deleted(&gone, &trash);
            Ok(())
        })?;
        let board = self.scan_board(id, None, None).await?;
        Ok(RemovedTalks { board, talks })
    }
}

/// Notes which conversations began with a copy of one that goes, and have not
/// all of its beginning.
fn name_the_losing(plan: &mut [Removal], all: &[Talk]) {
    let goes = plan.iter().filter(|removal| removal.refused.is_none());
    let going: BTreeSet<&String> = goes.flat_map(Removal::ids).collect();
    let is_going = |talk: &&Talk| talk.files().any(|id| going.contains(id));
    let (going, staying): (Vec<&Talk>, Vec<&Talk>) = all.iter().partition(is_going);
    for removal in plan.iter_mut().filter(|one| one.refused.is_none()) {
        let own = going.iter();
        let own = own.filter(|talk| removal.ids().iter().any(|id| talk.is(id)));
        let mut found: Vec<Source> = Vec::new();
        for talk in own.flat_map(|talk| losing_their_beginning(talk, &staying)) {
            if !found.iter().any(|one| one.talk == talk.id) {
                found.push(Source {
                    agent: talk.agent,
                    talk: talk.id.clone(),
                    title: talk.name(),
                    at: talk.updated_at.clone(),
                    quote: String::new(),
                });
            }
        }
        removal.beginning_of = found;
    }
}
