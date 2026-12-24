//! Secrets that are already in the history: how urgent one is, when the user
//! hears about it, and where it can be replaced.

mod notice;
mod replace;

use serde::{Deserialize, Serialize};

pub use notice::{Notice, notice};
pub use replace::page_for;

use crate::secrets::{Care, Kind, Level, care_for};

/// Counts up whenever something is recognized that was not before. Then the
/// whole history is looked at again.
pub const RULES: u32 = 1;

/// One day in milliseconds. Nobody is told more often about the same secret.
pub const DAY: u64 = 24 * 60 * 60 * 1000;

/// Who can have seen it. The later ones are worse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reach {
    /// It has not left this computer.
    Local,
    /// Everybody with access to the repository, and every clone.
    Private,
    /// It was pushed, but who can read it is not known. Treated like `Public`.
    Unknown,
    Public,
}

/// What the user said about it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Answer {
    #[default]
    Open,
    /// Not today.
    Later,
    Replaced,
    NotSecret,
}

/// Whether it is worth an alarm. A false alarm teaches people to click the
/// next one away, so everything else is only in the list.
pub fn is_certain(level: Level, kind: Kind, path: &str) -> bool {
    if level != Level::Stop {
        return false;
    }
    // Keys in tests and examples are mostly made for them.
    let made_up = care_for(path) == Care::Text;
    match kind {
        Kind::Key => true,
        Kind::PrivateKey => !made_up,
        // `.env` and the like are read line by line, and what is in them counts.
        Kind::File => !made_up && holds_keys(path),
        Kind::Address | Kind::Password | Kind::Random | Kind::Login => false,
    }
}

/// Files that exist only to hold keys, and that nobody can look into.
fn holds_keys(path: &str) -> bool {
    let path = path.replace('\\', "/").to_lowercase();
    let name = path.rsplit('/').next().unwrap_or_default();
    // Every Android project has the same one, and its password is known.
    if name == "debug.keystore" {
        return false;
    }
    let endings = [".p12", ".pfx", ".jks", ".keystore", ".kdbx", ".ppk"];
    let names = [
        ".git-credentials",
        ".pgpass",
        ".netrc",
        "_netrc",
        ".vault-token",
    ];
    names.contains(&name) || endings.iter().any(|end| name.ends_with(end))
}

/// What decides about an alarm.
#[derive(Debug, Clone, Copy)]
pub struct Case {
    pub certain: bool,
    pub reach: Reach,
    pub answer: Answer,
    /// In milliseconds, as all times here.
    pub answered_at: u64,
    pub told_at: Option<u64>,
}

impl Case {
    /// Somebody has to replace it.
    pub fn is_urgent(&self) -> bool {
        self.certain
            && self.reach > Reach::Local
            && matches!(self.answer, Answer::Open | Answer::Later)
    }

    /// Urgent, and the user has not put it off.
    pub fn is_pressing(&self, now: u64) -> bool {
        self.is_urgent() && !(self.answer == Answer::Later && now < self.answered_at + DAY)
    }

    /// The system should tell the user, for the first time or once more.
    pub fn is_due(&self, now: u64) -> bool {
        self.is_pressing(now) && self.told_at.is_none_or(|told| now >= told + DAY)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OPEN: Case = Case {
        certain: true,
        reach: Reach::Public,
        answer: Answer::Open,
        answered_at: 0,
        told_at: None,
    };

    #[test]
    fn only_a_pushed_secret_is_urgent() {
        for (reach, urgent) in [
            (Reach::Local, false),
            (Reach::Private, true),
            (Reach::Unknown, true),
            (Reach::Public, true),
        ] {
            assert_eq!(Case { reach, ..OPEN }.is_urgent(), urgent, "{reach:?}");
        }
        let unsure = Case {
            certain: false,
            ..OPEN
        };
        assert!(!unsure.is_urgent());
    }

    #[test]
    fn an_answer_ends_it_and_later_lasts_a_day() {
        for answer in [Answer::Replaced, Answer::NotSecret] {
            assert!(!Case { answer, ..OPEN }.is_urgent());
        }
        let later = Case {
            answer: Answer::Later,
            answered_at: 1_000,
            ..OPEN
        };
        assert!(later.is_urgent(), "the mark stays");
        assert!(!later.is_pressing(1_000 + DAY - 1));
        assert!(later.is_due(1_000 + DAY));
    }

    #[test]
    fn the_user_hears_about_it_once_a_day() {
        assert!(OPEN.is_due(5));
        let told = Case {
            told_at: Some(5),
            ..OPEN
        };
        assert!(told.is_pressing(6) && !told.is_due(6));
        assert!(told.is_due(5 + DAY));
    }

    #[test]
    fn made_up_keys_and_settings_are_no_alarm() {
        let stop = Level::Stop;
        assert!(is_certain(stop, Kind::Key, "tests/login.rs"));
        assert!(is_certain(stop, Kind::PrivateKey, "deploy/server.pem"));
        assert!(!is_certain(stop, Kind::PrivateKey, "tests/keys/server.pem"));
        assert!(is_certain(stop, Kind::File, "app/release.jks"));
        for path in [".env", "certificates/ca.pem", "android/app/debug.keystore"] {
            assert!(!is_certain(stop, Kind::File, path), "{path}");
        }
        assert!(!is_certain(Level::Ask, Kind::Password, "config.yaml"));
    }
}
