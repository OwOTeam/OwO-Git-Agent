//! Says at once that somebody has made a step, and in which project. What it was
//! is not in here: whoever shows a project asks for what it shows.
//!
//! A page waits for this with an ordinary request. It works like the one for
//! requests of agents, and a page can wait for more in the same way later on.

use std::collections::BTreeMap;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use serde::Serialize;
use tokio::sync::watch;
use tokio::time::{sleep, timeout};

/// A page asks again after this time, so that a lost connection is noticed.
const LOOK_AGAIN: Duration = Duration::from_secs(25);
/// Many steps come together. They are one piece of news.
const TOGETHER: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct NewsView {
    /// To ask for what comes later.
    pub number: u64,
    /// Ids of the projects in which something has happened since.
    pub projects: Vec<String>,
}

pub(crate) struct News {
    latest: watch::Sender<u64>,
    /// The number of the last news of each project.
    projects: Mutex<BTreeMap<String, u64>>,
    is_over: watch::Sender<bool>,
}

impl Default for News {
    fn default() -> Self {
        News {
            latest: watch::Sender::new(1),
            projects: Mutex::default(),
            is_over: watch::Sender::new(false),
        }
    }
}

impl News {
    pub fn tell(&self, project: &str) {
        let mut projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        self.latest.send_modify(|latest| {
            *latest += 1;
            projects.insert(project.to_owned(), *latest);
        });
    }

    /// The service ends, and nobody has to wait any more.
    pub fn close(&self) {
        self.is_over.send_replace(true);
    }

    /// Waits for something after `after`, but not for ever. Without a number, or
    /// with one of an earlier service, it answers at once.
    pub async fn after(&self, after: Option<u64>) -> NewsView {
        let mut latest = self.latest.subscribe();
        let mut is_over = self.is_over.subscribe();
        if after == Some(*latest.borrow_and_update()) && !*is_over.borrow() {
            tokio::select! {
                _ = is_over.changed() => {}
                changed = timeout(LOOK_AGAIN, latest.changed()) => {
                    if changed.is_ok() {
                        sleep(TOGETHER).await;
                    }
                }
            }
        }
        let projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        let number = *self.latest.borrow();
        let new = projects
            .iter()
            .filter(|(_, at)| after.is_some_and(|after| **at > after));
        NewsView {
            number,
            projects: new.map(|(project, _)| project.clone()).collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;

    #[tokio::test]
    async fn whoever_waits_hears_where_something_happened() {
        let news = Arc::new(News::default());
        let first = news.after(None).await;
        assert!(first.projects.is_empty());
        let other = Arc::clone(&news);
        let waits = tokio::spawn(async move { other.after(Some(first.number)).await });
        sleep(TOGETHER).await;
        assert!(!waits.is_finished());
        for project in ["b", "a", "b"] {
            news.tell(project);
        }
        let heard = waits.await.unwrap();
        assert_eq!(heard.projects, ["a", "b"]);
        // Nothing is told twice, and nothing in between is lost.
        assert!(news.after(Some(heard.number)).await.projects.is_empty());
        news.tell("a");
        assert_eq!(news.after(Some(heard.number)).await.projects, ["a"]);
    }

    #[tokio::test]
    async fn nobody_waits_for_a_service_that_ends() {
        let news = Arc::new(News::default());
        let other = Arc::clone(&news);
        let waits = tokio::spawn(async move { other.after(Some(1)).await });
        sleep(TOGETHER).await;
        assert!(!waits.is_finished());
        news.close();
        let ended = async {
            waits.await.unwrap();
            news.after(Some(1)).await
        };
        assert!(timeout(LOOK_AGAIN / 2, ended).await.is_ok());
    }
}
