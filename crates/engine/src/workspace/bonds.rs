//! Which conversations have something in common, and when they were at work. The
//! rules are in `domain/work`. This file collects what they compare.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use owo_git_domain::board::{Agent, Board};
use owo_git_domain::time::seconds;
use owo_git_domain::work::bonds::{Bond, Reach, bonds};
use owo_git_domain::work::scene::Played;
use owo_git_domain::work::times::{Row, moments, rows};
use owo_git_domain::work::{End, What};

use serde::Serialize;

use super::board::now_seconds;
use super::{Lately, Workspace};
use crate::error::Result;

/// One conversation in the course of time.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TimeRow {
    pub title: String,
    /// It is worked on now.
    pub going: bool,
    #[serde(flatten)]
    pub row: Row,
}

/// Whoever was active last comes first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Timeline {
    pub rows: Vec<TimeRow>,
}

impl Workspace {
    /// When the conversations were at work, and when two of them clashed.
    pub async fn timeline(&self, id: &str, lately: Lately) -> Result<Timeline> {
        let played = self.lately_at_work(id, lately).await?.played;
        let reaches = reaches(&played, &self.load_board(id)?);
        let title = |row: &Row| {
            let mut all = played.iter().map(|one| &one.actor);
            let actor = all.find(|one| one.agent == row.who.agent && one.id == row.who.id);
            actor.map(|one| one.title.clone()).unwrap_or_default()
        };
        let rows = rows(&reaches, now_seconds()).into_iter();
        let rows = rows.zip(&reaches).map(|(row, reach)| TimeRow {
            title: title(&row),
            going: reach.going,
            row,
        });
        Ok(Timeline {
            rows: rows.collect(),
        })
    }

    pub(super) async fn bonds(&self, id: &str, played: &[Played]) -> Result<Vec<Bond>> {
        let id = &self.project_id(id);
        let usual = self.git(id)?.usual_branch().await;
        let reaches = reaches(played, &self.load_board(id)?);
        Ok(bonds(&reaches, usual.as_deref()))
    }
}

pub(super) fn reaches(played: &[Played], board: &Board) -> Vec<Reach> {
    let mut reaches: Vec<Reach> = Vec::new();
    let mut places: BTreeMap<(&'static str, &str), usize> = BTreeMap::new();
    let mut real = RealFolders::default();
    let (helpers, talks): (Vec<&Played>, Vec<&Played>) =
        played.iter().partition(|one| one.actor.id.contains(':'));
    for one in talks {
        let actor = &one.actor;
        for id in one.before.iter().chain([&actor.id]) {
            places.insert((name(actor.agent), id), reaches.len());
        }
        reaches.push(Reach {
            agent: actor.agent,
            id: actor.id.clone(),
            going: actor.presence.is_going(&actor.active_at, now_seconds()),
            branch: actor.branch.clone(),
            files: files(one, &mut real),
            cards: BTreeSet::new(),
            moments: moments(&one.acts, now_seconds()),
        });
    }
    // Helpers are named after their conversation.
    for one in helpers {
        let talk = one.actor.id.split(':').next().unwrap_or_default();
        if let Some(at) = places.get(&(name(one.actor.agent), talk)) {
            let reach = &mut reaches[*at];
            for (file, at) in files(one, &mut real) {
                let first = reach.files.entry(file).or_insert(at);
                *first = at.min(*first);
            }
            reach.moments.extend(moments(&one.acts, now_seconds()));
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

/// What it changed in the project, and when for the first time. An edit that
/// failed changed nothing.
fn files(played: &Played, real: &mut RealFolders) -> BTreeMap<(String, String), i64> {
    let mut files = BTreeMap::new();
    for act in &played.acts {
        let What::Edited {
            folder: Some(folder),
            path,
        } = &act.what
        else {
            continue;
        };
        if matches!(act.end, End::Failed | End::Stopped) {
            continue;
        }
        // The acts are in the order of time.
        let file = (real.of(folder), path.clone());
        files.entry(file).or_insert(seconds(&act.from).unwrap_or(0));
    }
    files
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
