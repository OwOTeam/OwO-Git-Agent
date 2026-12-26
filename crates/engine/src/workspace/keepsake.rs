//! A star for this program, and what stays of it in the window: one on the
//! wall of the office, and an owl with a star on its cap.
//!
//! What is remembered has a file of its own. Released versions refuse settings
//! with anything they do not know (ADR-0059), and never open this file.

use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::github::own_place;
use super::{Workspace, lock};
use crate::error::Result;
use crate::github::GitHub;
use crate::store::{Home, read_json, write_json};

/// The number is not worth more waiting. The star itself is still to come.
const PATIENCE: Duration = Duration::from_secs(3);

pub(super) struct Keepsake {
    file: PathBuf,
    /// Reading and writing belong together.
    turn: Mutex<()>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Kept {
    has_star: bool,
    /// Stays, also when the star is taken back: nobody is thanked twice.
    thanked: bool,
    put_away: bool,
}

/// What a star that was just given is answered with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Thanks {
    /// The first one from here. Taking it back and giving it again is none.
    pub first: bool,
    /// Which star it is. `None` if GitHub did not say, or had it already.
    pub number: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct KeepsakeView {
    /// As far as this program knows. It does not ask GitHub for that.
    pub has_star: bool,
    /// The user does not want to see what stays of it.
    pub put_away: bool,
}

impl Keepsake {
    pub fn new(home: &Home) -> Self {
        Keepsake {
            file: home.config.join("star.json"),
            turn: Mutex::default(),
        }
    }

    fn read(&self) -> Result<Kept> {
        Ok(read_json(&self.file)?.unwrap_or_default())
    }

    /// Returns what it was before.
    fn change(&self, change: impl FnOnce(&mut Kept)) -> Result<Kept> {
        let _turn = lock(&self.turn);
        let before = self.read()?;
        let mut kept = before;
        change(&mut kept);
        if kept != before {
            write_json(&self.file, &kept)?;
        }
        Ok(before)
    }

    /// Whether this is the first time. GitHub has the star by now, so a file
    /// that cannot be written only costs the celebration.
    fn give(&self) -> bool {
        let given = self.change(|kept| {
            kept.has_star = true;
            kept.thanked = true;
        });
        match given {
            Ok(before) => !before.thanked,
            Err(error) => {
                tracing::warn!(%error, "the star is not remembered");
                false
            }
        }
    }

    fn note(&self, has_star: bool) {
        if let Err(error) = self.change(|kept| kept.has_star = has_star) {
            tracing::warn!(%error, "the star is not remembered");
        }
    }
}

impl Workspace {
    /// Whether the user has given this program a star. `None` without a
    /// sign-in, and then nobody is asked.
    pub async fn star(&self) -> Result<Option<bool>> {
        let client = match self.github_client().await {
            Ok(client) => client,
            Err(error) if error.code == "github_signed_out" => return Ok(None),
            Err(error) => return Err(error),
        };
        let has_star = client.has_star(&own_place()).await?;
        if has_star {
            // Given on the page of GitHub, or before there was a keepsake. A
            // "no" changes nothing: it can be about another account.
            self.keepsake.note(true);
        }
        Ok(Some(has_star))
    }

    /// Everybody can see on GitHub who has given a star, so only a click of the
    /// user leads here.
    pub async fn give_star(&self) -> Result<Thanks> {
        let client = self.github_client().await?;
        // Without a celebration, nobody needs the number.
        let before = match self.keepsake.read() {
            Ok(kept) if !kept.thanked => stars_before(&client).await,
            _ => None,
        };
        client.set_star(&own_place(), true).await?;
        let first = self.keepsake.give();
        let number = before.filter(|_| first).map(|count| count + 1);
        Ok(Thanks { first, number })
    }

    pub async fn take_star(&self) -> Result<()> {
        let client = self.github_client().await?;
        client.set_star(&own_place(), false).await?;
        self.keepsake.note(false);
        Ok(())
    }

    /// The user says so. Without a sign-in, GitHub cannot be asked.
    pub fn had_star(&self) -> Thanks {
        Thanks {
            first: self.keepsake.give(),
            number: None,
        }
    }

    pub fn keepsake(&self) -> Result<KeepsakeView> {
        let Kept {
            has_star, put_away, ..
        } = self.keepsake.read()?;
        Ok(KeepsakeView { has_star, put_away })
    }

    pub fn put_keepsake_away(&self, put_away: bool) -> Result<()> {
        self.keepsake
            .change(|kept| kept.put_away = put_away)
            .map(|_| ())
    }
}

/// How many stars there are without the one of the user. Asked before it is
/// given: right afterwards, GitHub may not have counted it yet.
async fn stars_before(client: &GitHub) -> Option<u64> {
    let place = own_place();
    let ask = async {
        let (has_star, repository) =
            tokio::join!(client.has_star(&place), client.repository(&place));
        // One from elsewhere is counted already, and nobody knows which it was.
        if has_star.ok()? {
            return None;
        }
        repository.ok()?.stars
    };
    tokio::time::timeout(PATIENCE, ask).await.ok().flatten()
}
