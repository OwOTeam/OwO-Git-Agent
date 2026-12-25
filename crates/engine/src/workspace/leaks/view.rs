//! What the user sees about the history of a project, and the answers.

use std::cmp::Reverse;
use std::collections::HashMap;

use owo_git_domain::leaks::{Answer, Reach, page_for};
use owo_git_domain::secrets::Kind;
use owo_git_domain::time::rfc3339;
use serde::Serialize;

use super::super::fetching::now;
use super::super::screening::Mark;
use super::super::{Workspace, lock};
use super::look::id_of;
use super::record::Leak;
use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::github::Protection;

/// Files that are read to see whether a secret is still in them.
const MOST_FILES: usize = 60;

/// For the list of projects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Leaked {
    /// Secrets that were pushed and are not replaced.
    pub urgent: usize,
    /// Those of them that were not put off until tomorrow.
    pub pressing: usize,
    /// The user should hear about it now.
    pub due: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Progress {
    pub done: usize,
    pub total: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeaksView {
    /// When everything was looked at the last time, since the program runs.
    pub looked_at: Option<String>,
    pub fetched_at: Option<String>,
    /// It is being looked at, or waits for its turn.
    pub busy: bool,
    /// None if nothing is left to look at.
    pub progress: Option<Progress>,
    /// Why it could not be finished, as an error code.
    pub failure: Option<String>,
    /// The older commits are not on this computer.
    pub shallow: bool,
    pub unread: Vec<String>,
    /// The most urgent first.
    pub leaks: Vec<LeakView>,
    pub more: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeakView {
    pub id: String,
    pub kind: Kind,
    pub service: Option<String>,
    /// How it begins. Never the secret.
    pub hint: String,
    pub certain: bool,
    pub reach: Reach,
    pub answer: Answer,
    /// The newest first.
    pub places: Vec<PlaceView>,
    pub more_places: usize,
    /// Whether it is in the last commit. None if nobody could tell.
    pub still_there: Option<bool>,
    /// Where it can be replaced, if that is the same for everybody.
    pub page: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PlaceView {
    pub commit: String,
    pub path: String,
    /// None if the whole file is meant.
    pub line: Option<usize>,
    /// None if the commit is not here any more.
    pub date: Option<String>,
}

impl Workspace {
    pub fn leaked(&self, id: &str) -> Result<Leaked> {
        let pushed = self.leaks.record(id, |record| {
            let mut leaks = record.leaks.iter();
            leaks.any(|leak| leak.certain && !leak.remotes.is_empty())
        })?;
        if !pushed {
            return Ok(Leaked::default());
        }
        let marks = self.not_secret(id)?;
        let is_marked = |id: &str| marks.iter().any(|mark| mark.id == id);
        let now = now();
        let tells = self.settings().notify_leaks;
        self.leaks.record(id, |record| {
            let mut sum = Leaked::default();
            for leak in &record.leaks {
                let case = record.case(leak, &is_marked);
                sum.urgent += usize::from(case.is_urgent());
                sum.pressing += usize::from(case.is_pressing(now));
                sum.due |= tells && case.is_due(now);
            }
            sum
        })
    }

    pub async fn leaks(&self, id: &str) -> Result<LeaksView> {
        let repo = self.project(id)?;
        let id = repo.id.as_str();
        let git = Git::new(&repo.path);
        let marks = self.not_secret(id)?;
        let is_marked = |id: &str| marks.iter().any(|mark| mark.id == id);
        let (record, answers) = self.leaks.record(id, |record| {
            let cases = record.leaks.iter();
            let cases = cases.map(|leak| record.case(leak, &is_marked));
            let answers: Vec<_> = cases.collect();
            (record.clone(), answers)
        })?;
        let mut found: Vec<_> = record.leaks.iter().zip(answers).collect();
        found.sort_by_key(|(leak, case)| {
            let open = matches!(case.answer, Answer::Open | Answer::Later);
            Reverse((case.is_urgent(), open, leak.certain, case.reach))
        });
        let commits: Vec<String> = record
            .leaks
            .iter()
            .flat_map(|leak| leak.places.iter().map(|spot| spot.commit.clone()))
            .collect();
        let dates = git.dates(&commits).await?;
        let mut now = Now::default();
        let key = match found.is_empty() {
            true => Vec::new(),
            false => self.marks_key().await?,
        };
        let mut leaks = Vec::new();
        for (leak, case) in found {
            leaks.push(LeakView {
                id: leak.id.clone(),
                kind: leak.kind,
                service: leak.service.clone(),
                hint: leak.hint.clone(),
                certain: leak.certain,
                reach: case.reach,
                answer: case.answer,
                places: leak
                    .places
                    .iter()
                    .map(|spot| PlaceView {
                        commit: spot.commit.clone(),
                        path: spot.path.clone(),
                        line: (spot.line > 0).then_some(spot.line),
                        date: dates.get(&spot.commit).cloned(),
                    })
                    .collect(),
                more_places: leak.more_places,
                still_there: now.has(&git, &key, leak).await,
                page: leak.service.as_deref().and_then(page_for),
            });
        }
        let time = |at: u64| rfc3339((at / 1000) as i64);
        let looked_at = lock(&self.leaks.looked_at).get(id).copied();
        Ok(LeaksView {
            looked_at: looked_at.map(time),
            fetched_at: self.fetch_state(&repo).succeeded_at.map(time),
            busy: self.leaks.is_at(id),
            progress: record.job.map(|job| Progress {
                done: job.done.min(job.total.unwrap_or(0)),
                total: job.total.unwrap_or(0),
            }),
            failure: record.failure.map(|failure| failure.code),
            shallow: !record.cut_at.is_empty(),
            unread: record.unread.into_iter().collect(),
            leaks,
            more: record.more,
        })
    }

    pub async fn answer_leak(&self, id: &str, leak: &str, answer: Answer) -> Result<()> {
        let id = &self.project(id)?.id;
        let known = self.leaks.record(id, |record| {
            let known = record.leaks.iter_mut().find(|one| one.id == leak)?;
            // "Not a secret" is kept with the marks, so that commits know it too.
            known.answer = match answer {
                Answer::NotSecret => Answer::Open,
                other => other,
            };
            known.answered_at = now();
            Some((known.kind, known.places.clone()))
        })?;
        let (kind, places) = known.ok_or_else(|| EngineError::code("leak_not_found"))?;
        if answer == Answer::NotSecret {
            let marks = places.into_iter().map(|spot| Mark {
                id: spot.mark,
                path: spot.path,
                kind,
                at: String::new(),
            });
            self.mark_not_secret(id, marks.collect()).await
        } else {
            let marks: Vec<String> = places.into_iter().map(|spot| spot.mark).collect();
            self.mark_secret_again(id, &marks).await
        }
    }

    /// What GitHub itself does against secrets. None if the project is not
    /// there, or nobody is signed in. Changes nothing.
    pub async fn protection(&self, id: &str) -> Result<Option<Protection>> {
        let Some(place) = self.git(id)?.github_repository().await else {
            return Ok(None);
        };
        match self.github_client().await {
            Ok(client) => client.protection(&place).await.map(Some),
            Err(error) if error.code == "github_signed_out" => Ok(None),
            Err(error) => Err(error),
        }
    }
}

/// The files of the last commit, as far as they were needed.
#[derive(Default)]
struct Now(HashMap<String, Option<Vec<String>>>);

impl Now {
    async fn has(&mut self, git: &Git, key: &[u8], leak: &Leak) -> Option<bool> {
        let mut known = Some(false);
        for spot in &leak.places {
            if !self.0.contains_key(&spot.path) {
                if self.0.len() == MOST_FILES {
                    known = None;
                    continue;
                }
                let found = git.screen_now(&spot.path).await;
                let ids = found.map(|found| found.iter().map(|one| id_of(key, one)).collect());
                self.0.insert(spot.path.clone(), ids);
            }
            match &self.0[&spot.path] {
                Some(ids) if ids.contains(&leak.id) => return Some(true),
                Some(_) => {}
                None => known = None,
            }
        }
        // Among the places that are left out, there can be another file.
        known.filter(|_| leak.more_places == 0)
    }
}
