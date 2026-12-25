//! The readings of the limits, kept so that a forecast survives a restart. Only
//! times and percent, and only of the present period (ADR-0056).

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::Mutex;

use owo_git_domain::pace::{Outlook, Track};
use owo_git_domain::plan::Window;

use super::lock;
use crate::store::{Home, read_json, write_json};

pub(super) struct Paces {
    file: PathBuf,
    /// For each subscription, one for each of its limits.
    all: Mutex<BTreeMap<String, Vec<Track>>>,
}

impl Paces {
    pub fn open(home: &Home) -> Self {
        let file = home.data.join("paces.json");
        // They come again by themselves, so they are no reason not to start.
        let all = read_json(&file).unwrap_or_else(|error| {
            tracing::warn!(%error, "readings of the limits not read");
            None
        });
        Paces {
            all: Mutex::new(all.unwrap_or_default()),
            file,
        }
    }

    /// Never fails: what is left is known all the same. With `is_all`, limits
    /// that are not among them no longer exist.
    pub fn read(&self, id: &str, windows: &[Window], is_all: bool, now: i64) {
        let mut all = lock(&self.all);
        let tracks = all.entry(id.to_owned()).or_default();
        let before = tracks.len();
        tracks.retain(|track| !is_all || windows.iter().any(|window| track.is_of(window)));
        let mut is_new = tracks.len() != before;
        for window in windows {
            let place = tracks.iter().position(|track| track.is_of(window));
            let place = place.unwrap_or_else(|| {
                tracks.push(Track::default());
                tracks.len() - 1
            });
            is_new |= tracks[place].read(window, now);
        }
        if is_new && let Err(error) = write_json(&self.file, &*all) {
            tracing::warn!(%error, "readings of the limits not written down");
        }
    }

    /// When the limits come back that should be used up by now.
    pub fn overdue(&self, id: &str, now: i64) -> Vec<i64> {
        let all = lock(&self.all);
        let tracks = all.get(id).into_iter().flatten();
        let outlooks = tracks.map(|track| track.outlook(now));
        outlooks
            .filter(|outlook| outlook.runs_out_at.is_some_and(|out| out <= now))
            .filter_map(|outlook| outlook.resets_at)
            .collect()
    }

    pub fn outlook(&self, id: &str, window: &Window, now: i64) -> Outlook {
        let all = lock(&self.all);
        let tracks = all.get(id).into_iter().flatten();
        let track = tracks.into_iter().find(|track| track.is_of(window));
        track.map_or_else(|| Track::default().outlook(now), |track| track.outlook(now))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(scope: Option<&str>, used: u8) -> Window {
        Window {
            minutes: Some(300),
            scope: scope.map(str::to_owned),
            used,
            resets_at: Some(18_000),
        }
    }

    #[test]
    fn only_a_whole_answer_ends_a_limit() {
        let folder = tempfile::tempdir().unwrap();
        let paces = Paces::open(&Home::isolated_in(folder.path()));
        let read = |scope, now| paces.outlook("codex", &window(scope, 0), now).readings;
        let both = [window(None, 10), window(Some("Mini"), 20)];
        paces.read("codex", &both, true, 1_000);
        // As Codex tells it while it works.
        paces.read("codex", &[window(Some("Mini"), 25)], false, 2_000);
        assert_eq!(read(None, 2_000), [(1_000, 10)]);
        assert_eq!(read(Some("Mini"), 2_000), [(1_000, 20), (2_000, 25)]);
        paces.read("codex", &[window(None, 12)], true, 3_000);
        assert_eq!(read(None, 3_000), [(1_000, 10), (3_000, 12)]);
        assert!(read(Some("Mini"), 3_000).is_empty());
    }
}
