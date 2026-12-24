//! Parses the reflog: where HEAD was before.

use serde::Serialize;

use crate::time::rfc3339_from_git;

/// With `--date=unix`, `%gd` carries the time of the step and not a number.
pub const REFLOG_FORMAT: &str = "--format=%H%x1f%gd%x1f%gs%x1f%s";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Step {
    /// Where HEAD pointed after the step.
    pub commit: String,
    pub date: String,
    /// `commit`, `rebase`, `reset` and so on, as Git calls it.
    pub action: String,
    pub detail: String,
    /// Subject of the commit.
    pub subject: String,
}

/// Records end with NUL.
pub fn parse_reflog(output: &[u8]) -> Vec<Step> {
    let text = String::from_utf8_lossy(output);
    text.split('\0').filter_map(parse_step).collect()
}

fn parse_step(record: &str) -> Option<Step> {
    let fields: Vec<&str> = record.splitn(4, '\x1f').collect();
    let [commit, place, message, subject] = fields[..] else {
        return None;
    };
    let time = place.split_once("@{")?.1.strip_suffix('}')?;
    let (action, detail) = message.split_once(": ").unwrap_or((message, ""));
    // `commit (amend)`, `rebase (finish)`, `merge origin/main`
    let action = action.split([' ', '(']).next().unwrap_or_default();
    Some(Step {
        commit: commit.to_owned(),
        date: rfc3339_from_git(time),
        action: action.to_owned(),
        detail: detail.to_owned(),
        subject: subject.to_owned(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_what_happened_and_when() {
        let output = "aa\x1fHEAD@{0}\x1fcommit (amend): feat: x\x1ffeat: x\0bb\x1fHEAD@{86400}\x1fmerge origin/main: Fast-forward\x1ffix\0";
        let steps = parse_reflog(output.as_bytes());
        assert_eq!(steps.len(), 2);
        assert_eq!(
            (steps[0].action.as_str(), steps[0].detail.as_str()),
            ("commit", "feat: x")
        );
        assert_eq!(
            (steps[1].action.as_str(), steps[1].date.as_str()),
            ("merge", "1970-01-02T00:00:00Z")
        );
    }
}
