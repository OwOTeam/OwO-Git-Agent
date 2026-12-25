//! Which conversations have something in common. The rules are in
//! `domain/work/bonds`. This file collects what they compare.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use owo_git_domain::board::{Agent, Board};
use owo_git_domain::work::bonds::{Bond, Reach, bonds};
use owo_git_domain::work::scene::Played;
use owo_git_domain::work::{End, What};

use super::Workspace;
use super::board::now_seconds;
use crate::error::Result;

impl Workspace {
    pub(super) async fn bonds(&self, id: &str, played: &[Played]) -> Result<Vec<Bond>> {
        let usual = self.git(id)?.usual_branch().await;
        let reaches = reaches(played, &self.load_board(id)?);
        Ok(bonds(&reaches, usual.as_deref()))
    }
}

fn reaches(played: &[Played], board: &Board) -> Vec<Reach> {
    let mut reaches: Vec<Reach> = Vec::new();
    let mut places: BTreeMap<(&'static str, &str), usize> = BTreeMap::new();
    let mut real = RealFolders::default();
    let (helpers, talks): (Vec<&Played>, Vec<&Played>) =
        played.iter().partition(|one| one.actor.id.contains(':'));
    for one in talks {
        let actor = &one.actor;
        places.insert((name(actor.agent), &actor.id), reaches.len());
        reaches.push(Reach {
            agent: actor.agent,
            id: actor.id.clone(),
            going: actor.presence.is_going(&actor.active_at, now_seconds()),
            branch: actor.branch.clone(),
            files: files(one, &mut real),
            cards: BTreeSet::new(),
        });
    }
    // Helpers are named after their conversation.
    for one in helpers {
        let talk = one.actor.id.split(':').next().unwrap_or_default();
        if let Some(at) = places.get(&(name(one.actor.agent), talk)) {
            reaches[*at].files.extend(files(one, &mut real));
        }
    }
    for card in &board.cards {
        for worker in board.workers(card) {
            let Some(talk) = worker.talk else { continue };
            if let Some(at) = places.get(&(name(worker.agent), &talk[..])) {
                reaches[*at].cards.insert(card.id.clone());
            }
        }
    }
    reaches
}

fn name(agent: Agent) -> &'static str {
    match agent {
        Agent::Claude => "claude",
        Agent::Codex => "codex",
    }
}

/// What it changed in the project. An edit that failed changed nothing.
fn files(played: &Played, real: &mut RealFolders) -> BTreeSet<(String, String)> {
    let acts = played.acts.iter();
    let acts = acts.filter(|act| !matches!(act.end, End::Failed | End::Stopped));
    acts.filter_map(|act| match &act.what {
        What::Edited {
            folder: Some(folder),
            path,
        } => Some((real.of(folder), path.clone())),
        _ => None,
    })
    .collect()
}

/// The same folder can have two names, one of them through a link. A folder
/// that is gone keeps the name it had.
#[derive(Default)]
struct RealFolders(BTreeMap<String, String>);

impl RealFolders {
    fn of(&mut self, folder: &str) -> String {
        if let Some(known) = self.0.get(folder) {
            return known.clone();
        }
        let real = Path::new(folder).canonicalize();
        let real = real.map_or_else(
            |_| folder.to_owned(),
            |it| it.to_string_lossy().into_owned(),
        );
        self.0.insert(folder.to_owned(), real.clone());
        real
    }
}
