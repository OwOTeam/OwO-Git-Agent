//! Goes through the commits of one project after the other. Only reads, and
//! goes on where it stopped.

use std::collections::BTreeSet;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use owo_git_domain::address::{github_repository, remote_host};
use owo_git_domain::leaks::{DAY, Reach, is_certain};
use owo_git_domain::secrets::{Found, Kind};

use super::super::fetching::now;
use super::super::screening::{digest, hint_of};
use super::super::{Workspace, lock};
use super::record::{Failure, Leak, Spot, add};
use crate::error::Result;
use crate::git::{Git, Reachable};

/// The first page should not have to wait for it.
const REST: Duration = Duration::from_secs(20);
/// Commits also come from the terminal and from agents.
const EVERY: Duration = Duration::from_secs(600);
/// After each part, it is written down how far it is.
const PART: usize = 2_000;

impl Workspace {
    /// Runs until the program ends.
    pub async fn look_back_regularly(self: Arc<Self>) {
        tokio::select! {
            () = self.leaks.ended.notified() => {}
            () = self.look_back_forever() => {}
        }
    }

    /// The program ends. Nothing is lost: it goes on there the next time.
    pub fn stop_looking_back(&self) {
        self.leaks.ended.notify_one();
    }

    async fn look_back_forever(&self) {
        self.forget_removed();
        self.wait_for_work(REST).await;
        loop {
            for repo in self.repos() {
                if !self.leaks.is_at(&repo.id) {
                    self.look_back(&repo.id, false);
                }
            }
            let next = tokio::time::Instant::now() + EVERY;
            while let Some(rest) = next.checked_duration_since(tokio::time::Instant::now()) {
                while let Some((id, asked)) = self.leaks.next() {
                    self.look_at_history(&id, asked).await;
                }
                let again = self.speak_up().await;
                self.wait_for_work(rest.min(again)).await;
            }
        }
    }

    async fn wait_for_work(&self, most: Duration) {
        let _ = tokio::time::timeout(most, self.leaks.wake.notified()).await;
    }

    /// Files of projects that are not in the list any more. They stay until the
    /// next start, so that removing a project can be undone.
    fn forget_removed(&self) {
        let repos = self.repos();
        for folder in [&self.leaks.folder, &self.server_tags_folder()] {
            let Ok(files) = std::fs::read_dir(folder) else {
                continue;
            };
            for file in files.flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                let known = |id: &str| repos.iter().any(|repo| repo.id == id);
                if name.strip_suffix(".json").is_some_and(|id| !known(id)) {
                    let _ = std::fs::remove_file(file.path());
                }
            }
        }
    }

    /// Looks at everything that is new since the last time, at once.
    pub async fn look_at_history(&self, id: &str, asked: bool) {
        let Ok(repo) = self.project(id) else {
            return;
        };
        let id = repo.id.as_str();
        if !asked && !self.settings().check_history || !Path::new(&repo.path).is_dir() {
            return;
        }
        // What cannot be read now cannot be read in ten minutes.
        let tired = self.leaks.record(id, |record| {
            let failure = record.failure.as_ref();
            failure.is_some_and(|failure| now() < failure.at + DAY)
        });
        if !asked && tired.unwrap_or(false) {
            return;
        }
        let result = self.look_through(id, asked).await;
        let failure = result.as_ref().err().map(|error| Failure {
            code: error.code.to_owned(),
            at: now(),
        });
        if let Err(error) = result {
            tracing::warn!(project = %repo.name, code = error.code, "history not checked");
        }
        match self.leaks.record(id, |record| record.failure = failure) {
            Ok(()) => {
                lock(&self.leaks.looked_at).insert(id.to_owned(), now());
            }
            Err(error) => tracing::error!(code = error.code, "leaks not saved"),
        }
    }

    async fn look_through(&self, id: &str, asked: bool) -> Result<()> {
        let git = self.git(id)?;
        let ends = git.ends().await?;
        let cut_at = git.cut_at().await?;
        let key = self.marks_key().await?;
        let cut_at = match cut_at.as_str() {
            "" => String::new(),
            text => digest(&key, &[text]),
        };
        self.leaks
            .record(id, |record| record.begin(&ends, &cut_at))?;
        while let Some(mut job) = self.leaks.record(id, |record| record.job.clone())? {
            // The project can be removed while this runs.
            self.repo(id)?;
            let these = Reachable {
                from: &job.ends,
                without: &job.without,
            };
            let total = match job.total {
                Some(total) => total,
                None => git.count_commits(these).await?,
            };
            job.total = Some(total);
            let (mut leaks, mut more) = (Vec::new(), 0);
            let each = |found: Found| more += add(&mut leaks, leak(&key, found));
            let last = job.done >= total;
            let unread = if last {
                git.screen_large_merges(these, each).await?
            } else {
                let part = job.done..job.done + PART;
                git.screen_commits(these, part, each).await?
            };
            self.leaks.record(id, |record| {
                record.take_in(leaks, more, unread);
                if last {
                    record.finish();
                } else {
                    job.done += PART;
                    record.job = Some(job);
                }
            })?;
        }
        self.find_out_who_reads(id, &git, asked).await
    }

    /// Which secrets were pushed, and who can read them there.
    async fn find_out_who_reads(&self, id: &str, git: &Git, asked: bool) -> Result<()> {
        let commits = |certain: bool, missing: &str| {
            self.leaks.record(id, |record| {
                let leaks = record.leaks.iter();
                let leaks = leaks.filter(|leak| match missing {
                    "" => leak.remotes.is_empty() && (leak.certain || !certain),
                    remote => !leak.remotes.contains(remote),
                });
                let spots = leaks.flat_map(|leak| &leak.places);
                let commits: BTreeSet<String> = spots.map(|spot| spot.commit.clone()).collect();
                commits.into_iter().collect::<Vec<String>>()
            })
        };
        let remotes = git.remotes().await?;
        for remote in &remotes {
            let open = commits(false, &remote.name)?;
            if open.is_empty() {
                continue;
            }
            let there = git.within(&open, &git.ends_on(&remote.name).await?).await?;
            self.were_pushed(id, &remote.name, &|commit| there.contains(commit))?;
        }

        // Branches are often deleted after a release, and the tag stays.
        let open = commits(true, "")?;
        let may_ask = asked || self.settings().fetch_minutes > 0;
        let long_ago = |at: u64| asked || now() >= at + DAY;
        let tags_at = self.leaks.record(id, |record| record.tags_at)?;
        if !open.is_empty()
            && !remotes.is_empty()
            && may_ask
            && long_ago(tags_at)
            && let Ok(remote) = git.default_remote().await
        {
            let guard = self.lock_remote(id).await;
            let tags = git.remote_tags(&remote, true).await;
            drop(guard);
            // Without a connection, the next look asks again.
            if let Ok(tags) = tags {
                let tags: Vec<String> = tags.into_iter().map(|tag| tag.commit).collect();
                let there = git.within(&open, &tags).await?;
                self.were_pushed(id, &remote, &|commit| there.contains(commit))?;
                self.leaks.record(id, |record| record.tags_at = now())?;
            }
        }

        let (used, readers_at) = self.leaks.record(id, |record| {
            let used = record.leaks.iter().flat_map(|leak| leak.remotes.clone());
            let used: BTreeSet<String> = used.collect();
            let unknown = used.iter().any(|name| !record.readers.contains_key(name));
            (used, if unknown { 0 } else { record.readers_at })
        })?;
        if used.is_empty() || !long_ago(readers_at) {
            return Ok(());
        }
        let mut readers = Vec::new();
        let mut unanswered = false;
        for remote in remotes.iter().filter(|remote| used.contains(&remote.name)) {
            let address = git.address_of(&remote.name).await?;
            match self.readers_of(&address).await {
                Some(reach) => readers.push((remote.name.clone(), reach)),
                None => unanswered = true,
            }
        }
        self.leaks.record(id, |record| {
            record.readers.extend(readers);
            // A remote that is gone, or nobody to ask. It is unknown until then.
            for name in used {
                record.readers.entry(name).or_insert(Reach::Unknown);
            }
            record.readers_at = if unanswered { 0 } else { now() };
        })
    }

    fn were_pushed(&self, id: &str, remote: &str, there: &dyn Fn(&str) -> bool) -> Result<()> {
        self.leaks.record(id, |record| {
            for leak in &mut record.leaks {
                if leak.places.iter().any(|spot| there(&spot.commit)) {
                    leak.remotes.insert(remote.to_owned());
                }
            }
        })
    }

    /// `None` if GitHub could not be asked now, and what was known stays.
    pub(in crate::workspace) async fn readers_of(&self, address: &str) -> Option<Reach> {
        let Some(place) = github_repository(address) else {
            let folder = remote_host(address).is_empty();
            return Some(if folder {
                Reach::Private
            } else {
                Reach::Unknown
            });
        };
        let client = match self.github_client().await {
            Ok(client) => client,
            Err(error) if error.code == "github_signed_out" => return Some(Reach::Unknown),
            Err(_) => return None,
        };
        let found = client.standings(&[place]).await.ok()?;
        Some(match found.first()? {
            Some(standing) if standing.private => Reach::Private,
            Some(_) => Reach::Public,
            None => Reach::Unknown,
        })
    }
}

/// The same secret has the same id, wherever it is. If the file is what counts,
/// its name stands for it.
pub(super) fn id_of(key: &[u8], found: &Found) -> String {
    match found.kind {
        Kind::File => digest(key, &[&found.path, ""]),
        _ => digest(key, &[&found.secret]),
    }
}

fn leak(key: &[u8], found: Found) -> Leak {
    Leak {
        id: id_of(key, &found),
        kind: found.kind,
        service: found.service.map(str::to_owned),
        hint: hint_of(&found),
        certain: is_certain(found.level, found.kind, &found.path),
        places: vec![Spot {
            mark: digest(key, &[&found.path, &found.secret]),
            commit: found.commit.unwrap_or_default(),
            path: found.path,
            line: found.line,
        }],
        more_places: 0,
        remotes: BTreeSet::new(),
        answer: Default::default(),
        answered_at: 0,
        told_at: None,
    }
}
