//! Branches and tags that point at a commit.

use serde::Serialize;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LabelKind {
    Branch,
    Remote,
    Tag,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Label {
    pub kind: LabelKind,
    /// `main`, `origin/main` or `v1.0`.
    pub name: String,
    /// The branch that is checked out.
    pub current: bool,
}

/// One line per reference.
pub const LABEL_FORMAT: &str = "--format=%(refname)%1f%(HEAD)%1f%(symref)";

pub fn parse_labels(output: &[u8]) -> Vec<Label> {
    let text = String::from_utf8_lossy(output);
    text.lines().filter_map(parse_label).collect()
}

fn parse_label(line: &str) -> Option<Label> {
    let fields: Vec<&str> = line.splitn(3, '\x1f').collect();
    let [name, marker, points_to] = fields[..] else {
        return None;
    };
    // `origin/HEAD` only repeats another branch.
    if !points_to.is_empty() {
        return None;
    }
    let kinds = [
        ("refs/heads/", LabelKind::Branch),
        ("refs/remotes/", LabelKind::Remote),
        ("refs/tags/", LabelKind::Tag),
    ];
    kinds.into_iter().find_map(|(prefix, kind)| {
        Some(Label {
            kind,
            name: name.strip_prefix(prefix)?.to_owned(),
            current: marker == "*",
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tells_branches_and_tags_apart() {
        let output = "refs/heads/a/b\x1f*\x1f\nrefs/remotes/origin/HEAD\x1f \x1frefs/remotes/origin/main\n\
                      refs/remotes/origin/main\x1f \x1f\nrefs/tags/v1\x1f \x1f\nrefs/stash\x1f \x1f\n";
        let labels = parse_labels(output.as_bytes());
        let short: Vec<_> = labels
            .iter()
            .map(|label| (label.kind, label.name.as_str(), label.current))
            .collect();
        assert_eq!(
            short,
            [
                (LabelKind::Branch, "a/b", true),
                (LabelKind::Remote, "origin/main", false),
                (LabelKind::Tag, "v1", false)
            ]
        );
    }
}
