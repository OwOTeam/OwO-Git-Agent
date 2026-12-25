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

    /// Never fails: what is left is known all the same.
    pub fn read(&self, id: &str, windows: &[Window], now: i64) {
        let mut all = lock(&self.all);
        let tracks = all.entry(id.to_owned()).or_default();
        let before = tracks.len();
        tracks.retain(|track| windows.iter().any(|window| track.is_of(window)));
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

    pub fn outlook(&self, id: &str, window: &Window, now: i64) -> Outlook {
        let all = lock(&self.all);
        let tracks = all.get(id).into_iter().flatten();
        let track = tracks.into_iter().find(|track| track.is_of(window));
        track.map_or_else(|| Track::default().outlook(now), |track| track.outlook(now))
    }
}
