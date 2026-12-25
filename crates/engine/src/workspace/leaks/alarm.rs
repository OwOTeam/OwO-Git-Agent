//! Tells the user about secrets that were pushed. An open window does it best,
//! because a click on its message leads to the place. If there is none, the
//! service asks the system itself.

use std::time::{Duration, Instant};

use owo_git_domain::leaks::{Notice, notice};
use owo_git_domain::model::Language;
use serde::Serialize;

use super::super::fetching::now;
use super::super::{Workspace, lock};
use crate::error::Result;

const LATER: Duration = Duration::from_secs(600);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alarm {
    /// Id of the project.
    pub project: String,
    pub title: String,
    pub text: String,
}

impl Workspace {
    /// What the user has to hear now. Whoever takes it, tells the user: it does
    /// not come again before tomorrow.
    pub fn take_alarms(&self, language: Language) -> Result<Vec<Alarm>> {
        *lock(&self.leaks.language) = Some(language);
        self.alarms(true)
    }

    /// For words outside of the window.
    pub(in super::super) fn language(&self) -> Language {
        let set = self.settings().language;
        let set = set.or(*lock(&self.leaks.language));
        set.unwrap_or_else(of_system)
    }

    fn alarms(&self, take: bool) -> Result<Vec<Alarm>> {
        let settings = self.settings();
        if !settings.notify_leaks {
            return Ok(Vec::new());
        }
        let language = self.language();
        let now = now();
        let mut alarms = Vec::new();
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
                let Notice { title, text } = notice(&repo.name, &found, language);
                alarms.push(Alarm {
                    project: repo.id,
                    title,
                    text,
                });
            }
        }
        Ok(alarms)
    }

    /// Asks the system to tell the user, if no window has done it by now.
    /// Returns when to look again.
    pub async fn speak_up(&self) -> Duration {
        let Some(patience) = self.leaks.speaker.patience() else {
            return LATER;
        };
        let waiting = self.alarms(false).is_ok_and(|alarms| !alarms.is_empty());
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
        for alarm in self.alarms(true).unwrap_or_default() {
            if !self.leaks.speaker.say(&alarm.title, &alarm.text).await {
                tracing::warn!("no program here can show a message");
            }
        }
        LATER
    }
}

/// Without a window and without a choice, the language of the computer.
fn of_system() -> Language {
    let names = ["LC_ALL", "LC_MESSAGES", "LANG"];
    let set = names.iter().filter_map(|name| std::env::var(name).ok());
    match set.into_iter().find(|value| !value.is_empty()) {
        Some(value) if value.starts_with("zh") => Language::Chinese,
        Some(value) if value.starts_with("de") => Language::German,
        _ => Language::English,
    }
}
