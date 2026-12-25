//! What the line says to people, on the standard error and in the list.

use owo_git_engine::queue::{Bytes, End, HOLDS, LONG_WAIT, Notice, Outlook};

pub(super) const GB: f64 = 1e9;

pub(super) fn said(notice: &Notice) -> String {
    match notice {
        Notice::NotQueued(error) => {
            let code = owo_git_domain::codes::find(error.code);
            let detail = [": ", &error.detail].concat();
            let detail = if error.detail.is_empty() { "" } else { &detail };
            format!(
                "running without the queue. {} ({}){detail}",
                code.message,
                code.full()
            )
        }
        Notice::Inside => "already has its turn, running at once".to_owned(),
        Notice::Waits(outlook) => format!(
            "number {} in the queue, {}{}",
            outlook.id,
            prospect(outlook, "waiting for"),
            reason(outlook)
        ),
        Notice::Starts { waited } => format!("starting after {}", length(*waited)),
        Notice::Passed { ago, took } => format!(
            "not run: it passed {} ago on this very commit, in {}. `--again` runs it",
            length(*ago),
            length(*took)
        ),
        Notice::Cleaned(bytes) => format!(
            "{} of old build files of this work tree removed to make room",
            size(*bytes)
        ),
        Notice::LacksSpace { needs, left } => {
            let (folder, needs, left) = short_of(needs, left);
            format!(
                "waiting for space in {folder}: it needs about {}, {} left. `--space` changes that",
                size(needs),
                size(left)
            )
        }
        Notice::NoSpaceCame => "not run: there is still not enough space".to_owned(),
        Notice::TriesWithout => {
            "still too little space, but that is only an estimate. Starting anyway".to_owned()
        }
        Notice::SaysNothing { end, again } => {
            let what = match end {
                End::NoSpace => "there was no space left",
                End::TimedOut => "it took too long",
                _ => "something else ended it",
            };
            let then = if *again { ". Trying once more" } else { "" };
            format!("{what}, so this says nothing about the code{then}")
        }
        Notice::SharesBuilds(folder) => format!(
            "another work tree of this project builds in {}, too. Cargo can mix up their code, \
             so this result will not be used again. Give every work tree a folder of its own",
            folder.display()
        ),
        Notice::Cancelled => "taken out of the queue".to_owned(),
        Notice::GaveWay => format!(
            "running for {} now. It goes on, but the others no longer wait for it",
            length(HOLDS)
        ),
        Notice::TimedOut(limit) => format!(
            "ended, because it took longer than {}",
            length(limit.as_secs() as i64)
        ),
        Notice::CannotStart(error) => format!("the command cannot be started: {error}"),
    }
}

/// The place where more is missing, in words.
fn short_of(needs: &Bytes, left: &Bytes) -> (String, u64, u64) {
    let missing = |needs: u64, left: u64| needs.saturating_sub(left);
    let temporary = missing(needs.temporary, left.temporary);
    if temporary >= missing(needs.project, left.project) {
        let folder = std::env::temp_dir().display().to_string();
        return (folder, needs.temporary, left.temporary);
    }
    ("the project".to_owned(), needs.project, left.project)
}

fn size(bytes: u64) -> String {
    let bytes = bytes as f64;
    match bytes >= GB / 10.0 {
        true => format!("{:.1} GB", bytes / GB),
        false => format!("{:.0} MB", bytes / 1e6),
    }
}

pub(super) fn prospect(outlook: &Outlook, waits_for: &str) -> String {
    let others = match outlook.ahead {
        0 => "next".to_owned(),
        1 => format!("{waits_for} 1 other"),
        more => format!("{waits_for} {more} others"),
    };
    match outlook.starts_in {
        Some(0) => format!("{others}, starts soon"),
        Some(seconds) => format!("{others}, about {}", length(seconds)),
        None => format!("{others}, the queue is paused"),
    }
}

/// Why it goes before others that are shorter, or nothing.
pub(super) fn reason(outlook: &Outlook) -> String {
    match outlook.overdue {
        true => format!(
            ". It has waited for {} hours, so it goes before others as important",
            LONG_WAIT / 3600
        ),
        false => String::new(),
    }
}

/// For people: nobody needs the seconds of an hour.
pub(super) fn length(seconds: i64) -> String {
    match seconds {
        ..60 => format!("{seconds} s"),
        60..3600 => format!("{} min", (seconds + 30) / 60),
        _ => format!("{} h {} min", seconds / 3600, seconds % 3600 / 60),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_lengths_as_people_do() {
        for (seconds, text) in [
            (0, "0 s"),
            (59, "59 s"),
            (89, "1 min"),
            (90, "2 min"),
            (7260, "2 h 1 min"),
        ] {
            assert_eq!(length(seconds), text);
        }
    }

    #[test]
    fn names_the_place_where_space_is_missing() {
        let bytes = |temporary, project| Bytes { temporary, project };
        let (_, needs, left) = short_of(&bytes(9, 9), &bytes(4, 20));
        assert_eq!((needs, left), (9, 4));
        let (folder, _, left) = short_of(&bytes(9, 9), &bytes(20, 4));
        assert_eq!((folder.as_str(), left), ("the project", 4));
        assert_eq!(size(1_540_000_000), "1.5 GB");
        assert_eq!(size(42_000_000), "42 MB");
    }
}
