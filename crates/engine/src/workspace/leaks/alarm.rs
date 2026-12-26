//! Tells the user about secrets that were pushed. An open window does it best,
//! because a click on its message leads to the place. If there is none, the
//! service asks the system itself.

use std::time::{Duration, Instant};

use owo_git_domain::leaks::{Notice, notice};
use owo_git_domain::model::Language;
use owo_git_domain::secrets::Kind;
use serde::Serialize;

use super::super::fetching::now;
use super::super::{Workspace, lock};
use crate::error::Result;
use crate::language::of_system;
use crate::speak::{Message, Words};

const LATER: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alarm {
    /// Id of the project.
    pub project: String,
    pub title: String,
    pub text: String,
}

/// Secrets of one project that the user has to hear about.
struct Pressing {
    project: String,
    name: String,
    /// The kind of each one and the service it opens.
    found: Vec<(Kind, Option<String>)>,
}

impl Pressing {
    fn told(&self, language: Language) -> Message {
        let Notice { title, text } = notice(&self.name, &self.found, language);
        Message { title, text }
    }
}

impl Workspace {
    /// What the user has to hear now. Whoever takes it, tells the user: it does
    /// not come again before tomorrow.
    pub fn take_alarms(&self, language: Language) -> Result<Vec<Alarm>> {
        *lock(&self.leaks.language) = Some(language);
        let language = self.language().unwrap_or(language);
        let alarms = self.pressing(true)?.into_iter().map(|pressing| {
            let Message { title, text } = pressing.told(language);
            Alarm {
                project: pressing.project,
                title,
                text,
            }
        });
        Ok(alarms.collect())
    }

    /// For words outside of the window. Without a choice and without a window
    /// that has said its language, that of the computer. `None` if only the
    /// program that shows them can know it.
    pub(in super::super) fn language(&self) -> Option<Language> {
        let set = self.settings().language;
        let set = set.or(*lock(&self.leaks.language));
        set.or_else(of_system)
    }

    fn pressing(&self, take: bool) -> Result<Vec<Pressing>> {
        let settings = self.settings();
        if !settings.notify_leaks {
            return Ok(Vec::new());
        }
        let now = now();
        let mut all = Vec::new();
        for repo in self.repos() {
            let marks = self.not_secret(&repo.id)?;
            let is_marked = |id: &str| marks.iter().any(|mark| mark.id == id);
            let found = self.leaks.record(&repo.id, |record| {
                let cases: Vec<_> = record
                    .leaks
                    .iter()
                    .map(|leak| record.case(leak, &is_marked))
                    .collect();
                if !cases.iter().any(|case| case.is_due(now)) {
                    return Vec::new();
                }
                // All of them in one message, and not one after the other.
                let pressing = record.leaks.iter_mut().zip(&cases);
                let pressing = pressing.filter(|(_, case)| case.is_pressing(now));
                pressing
                    .map(|(leak, _)| {
                        if take {
                            leak.told_at = Some(now);
                        }
                        (leak.kind, leak.service.clone())
                    })
                    .collect()
            })?;
            if !found.is_empty() {
                all.push(Pressing {
                    project: repo.id,
                    name: repo.name,
                    found,
                });
            }
        }
        Ok(all)
    }

    /// Asks the system to tell the user, if no window has done it by now.
    /// Returns when to look again.
    pub async fn speak_up(&self) -> Duration {
        let Some(patience) = self.leaks.speaker.patience() else {
            return LATER;
        };
        let waiting = self.pressing(false).is_ok_and(|all| !all.is_empty());
        {
            let mut since = lock(&self.leaks.waiting_since);
            if !waiting {
                *since = None;
                return LATER;
            }
            let since = since.get_or_insert_with(Instant::now);
            let left = patience.saturating_sub(since.elapsed());
            if !left.is_zero() {
                return left;
            }
        }
        *lock(&self.leaks.waiting_since) = None;
        for pressing in self.pressing(true).unwrap_or_default() {
            let words = Words::new(self.language(), |language| pressing.told(language));
            if !self.leaks.speaker.say(&words).await {
                tracing::warn!("no program here can show a message");
            }
        }
        LATER
    }
}
