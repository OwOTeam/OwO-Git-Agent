//! Parses a unified diff of one file and rebuilds a patch from a single hunk.

use serde::Serialize;

use crate::submodule::Step;

/// Lines shown for one file. Longer diffs are cut and marked as such.
const MAX_LINES: usize = 6000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LineKind {
    Context,
    Added,
    Removed,
    /// The "no newline at end of file" remark.
    NoNewline,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiffLine {
    pub kind: LineKind,
    pub old_no: Option<u32>,
    pub new_no: Option<u32>,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hunk {
    pub header: String,
    pub lines: Vec<DiffLine>,
    /// Identifies the content, so that a click on an outdated view is refused
    /// instead of staging something else.
    pub fingerprint: String,
    /// Exact bytes. `text` above is only for display: it may have replaced
    /// bytes that are not valid UTF-8.
    #[serde(skip)]
    raw: Vec<u8>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct FileDiff {
    pub path: String,
    pub binary: bool,
    pub truncated: bool,
    pub hunks: Vec<Hunk>,
    /// Changes whenever one of the two sides does, also for binary files.
    pub version: String,
    /// It is no file, but a submodule at another commit.
    pub submodule: Option<Step>,
    #[serde(skip)]
    raw_header: Vec<u8>,
}

impl FileDiff {
    /// A file whose content is not shown, because it is no text or too large.
    pub fn without_content(path: &str, too_large: bool, version: String) -> Self {
        FileDiff {
            path: path.to_owned(),
            binary: !too_large,
            truncated: too_large,
            version,
            ..FileDiff::default()
        }
    }

    /// Builds a patch with one hunk, ready for `git apply`.
    pub fn patch_for(&self, fingerprint: &str) -> Option<Vec<u8>> {
        let hunk = self
            .hunks
            .iter()
            .find(|hunk| hunk.fingerprint == fingerprint)?;
        let mut patch = self.raw_header.clone();
        patch.extend_from_slice(&hunk.raw);
        Some(patch)
    }
}

pub fn parse_diff(path: &str, output: &[u8]) -> FileDiff {
    let mut file = FileDiff {
        path: path.to_owned(),
        // For binary files, the header names both contents by their hash.
        version: fingerprint(output),
        ..FileDiff::default()
    };
    let (mut old_no, mut new_no) = (0, 0);
    let mut shown = 0;

    for raw_line in output.split_inclusive(|byte| *byte == b'\n') {
        let text = display_text(raw_line);
        if raw_line.starts_with(b"@@ ") {
            (old_no, new_no) = hunk_start(&text);
            file.hunks.push(Hunk {
                header: text,
                lines: Vec::new(),
                fingerprint: String::new(),
                raw: raw_line.to_vec(),
            });
            continue;
        }
        let Some(hunk) = file.hunks.last_mut() else {
            file.binary |=
                raw_line.starts_with(b"Binary files ") || raw_line.starts_with(b"GIT binary patch");
            file.raw_header.extend_from_slice(raw_line);
            continue;
        };
        hunk.raw.extend_from_slice(raw_line);
        shown += 1;
        let kind = match raw_line.first() {
            Some(b'+') => LineKind::Added,
            Some(b'-') => LineKind::Removed,
            Some(b'\\') => LineKind::NoNewline,
            _ => LineKind::Context,
        };
        let old = matches!(kind, LineKind::Context | LineKind::Removed).then_some(old_no);
        let new = matches!(kind, LineKind::Context | LineKind::Added).then_some(new_no);
        old_no += u32::from(old.is_some());
        new_no += u32::from(new.is_some());
        if shown <= MAX_LINES {
            hunk.lines.push(DiffLine {
                kind,
                old_no: old,
                new_no: new,
                text: text.get(1..).unwrap_or_default().to_owned(),
            });
        } else {
            file.truncated = true;
        }
    }
    for hunk in &mut file.hunks {
        hunk.fingerprint = fingerprint(&hunk.raw);
    }
    file.submodule = step_in(&file);
    file
}

/// For a submodule, Git writes the two commits as if they were the content.
fn step_in(file: &FileDiff) -> Option<Step> {
    let header = display_text(&file.raw_header);
    let starts = ["index ", "new file mode ", "deleted file mode "];
    let kinds = header.lines();
    let mut kinds = kinds.filter(|line| starts.iter().any(|start| line.starts_with(start)));
    // If only files inside have changed, Git leaves this line out. It never does
    // for a file of which the content is different.
    let same = kinds.clone().next().is_none() && header.starts_with("diff --git ");
    if !same && !kinds.any(|line| line.ends_with(" 160000")) {
        return None;
    }
    let mut step = Step {
        path: file.path.clone(),
        from: None,
        to: None,
    };
    for line in file.hunks.iter().flat_map(|hunk| &hunk.lines) {
        let commit = line.text.strip_prefix("Subproject commit ")?;
        // Git adds this if something inside is not committed.
        let commit = commit.trim_end_matches("-dirty").to_owned();
        match line.kind {
            LineKind::Added => step.to = Some(commit),
            LineKind::Removed => step.from = Some(commit),
            _ => return None,
        }
    }
    let told = step.from.is_some() || step.to.is_some();
    (told && (!same || step.from == step.to)).then_some(step)
}

/// Shows a file that Git does not track yet as if every line was added.
pub fn untracked_diff(path: &str, content: &[u8]) -> FileDiff {
    let mut file = FileDiff {
        path: path.to_owned(),
        binary: is_binary(content),
        version: fingerprint(content),
        ..FileDiff::default()
    };
    if file.binary || content.is_empty() {
        return file;
    }
    let mut lines = Vec::new();
    for (index, raw_line) in content.split_inclusive(|byte| *byte == b'\n').enumerate() {
        if index >= MAX_LINES {
            file.truncated = true;
            break;
        }
        lines.push(DiffLine {
            kind: LineKind::Added,
            old_no: None,
            new_no: Some(index as u32 + 1),
            text: display_text(raw_line),
        });
    }
    file.hunks.push(Hunk {
        header: String::new(),
        lines,
        fingerprint: fingerprint(content),
        raw: Vec::new(),
    });
    file
}

/// Git's own rule: a NUL byte near the start means binary.
pub fn is_binary(content: &[u8]) -> bool {
    content.iter().take(8000).any(|byte| *byte == 0)
}

/// FNV-1a. It only has to notice changed content, not resist an attacker.
pub fn fingerprint(bytes: &[u8]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// A line as it is shown: without its end, and always valid text.
pub(crate) fn display_text(raw_line: &[u8]) -> String {
    String::from_utf8_lossy(raw_line)
        .trim_end_matches(['\n', '\r'])
        .to_owned()
}

/// Reads the first line numbers from `@@ -12,5 +14,6 @@`.
fn hunk_start(header: &str) -> (u32, u32) {
    let number = |sign: char| {
        header
            .split(' ')
            .find_map(|part| part.strip_prefix(sign))
            .and_then(|part| part.split(',').next())
            .and_then(|digits| digits.parse().ok())
            .unwrap_or(0)
    };
    (number('-'), number('+'))
}

#[cfg(test)]
mod tests {
    use super::*;

    const DIFF: &[u8] = b"diff --git a/a b/a\nindex 1..2 100644\n--- a/a\n+++ b/a\n\
@@ -1,2 +1,2 @@ fn x\n one\n-two\n+TWO\n@@ -9 +9,2 @@\n nine\n+ten\n\\ No newline at end of file\n";

    #[test]
    fn numbers_lines_on_both_sides() {
        let file = parse_diff("a", DIFF);
        assert_eq!(file.hunks.len(), 2);
        let lines = &file.hunks[0].lines;
        assert_eq!((lines[1].old_no, lines[1].new_no), (Some(2), None));
        assert_eq!((lines[2].old_no, lines[2].new_no), (None, Some(2)));
        assert_eq!(file.hunks[1].lines[2].kind, LineKind::NoNewline);
    }

    #[test]
    fn a_patch_holds_the_header_and_only_the_chosen_hunk() {
        let file = parse_diff("a", DIFF);
        let patch = file
            .patch_for(&file.hunks[1].fingerprint)
            .unwrap_or_default();
        let text = String::from_utf8_lossy(&patch);
        assert!(text.starts_with("diff --git a/a b/a\n"));
        assert!(text.contains("+ten") && !text.contains("+TWO"));
        assert!(file.patch_for("outdated").is_none());
    }

    #[test]
    fn knows_a_submodule_from_a_file_that_only_looks_like_one() {
        let change = |header: &str, lines: &str| {
            let text =
                format!("diff --git a/l b/l\n{header}\n--- a/l\n+++ b/l\n@@ -1 +1 @@\n{lines}");
            let step = parse_diff("l", text.as_bytes()).submodule;
            step.map(|step| (step.from, step.to))
        };
        let (old, new) = ("-Subproject commit aa\n", "+Subproject commit bb\n");
        let at = |commit: &str| Some(commit.to_owned());
        let both = format!("{old}{new}");
        assert_eq!(
            change("index 1..2 160000", &both),
            Some((at("aa"), at("bb")))
        );
        assert_eq!(change("new file mode 160000", new), Some((None, at("bb"))));
        assert_eq!(
            change("deleted file mode 160000", old),
            Some((at("aa"), None))
        );
        let dirty = format!("{old}+Subproject commit aa-dirty\n");
        assert_eq!(
            change("index 1..2 160000", &dirty),
            Some((at("aa"), at("aa")))
        );
        assert_eq!(change("index 1..2 100644", &both), None);
        assert_eq!(change("index 1..2 100644", &dirty), None);

        // This is all that Git writes if only files inside have changed.
        let quiet = |lines: &str| {
            let text = format!("diff --git a/l b/l\n--- a/l\n+++ b/l\n@@ -1 +1 @@\n{lines}");
            let step = parse_diff("l", text.as_bytes()).submodule;
            step.map(|step| (step.from, step.to))
        };
        assert_eq!(quiet(&dirty), Some((at("aa"), at("aa"))));
        assert_eq!(quiet(&both), None);
        assert_eq!(quiet("-one\n+two\n"), None);
        let moved = "diff --git a/k b/l\nsimilarity index 100%\nrename from k\nrename to l\n";
        assert_eq!(parse_diff("l", moved.as_bytes()).submodule, None);
    }

    #[test]
    fn keeps_bytes_that_are_not_utf8_in_the_patch() {
        let file = parse_diff("a", b"--- a/a\n+++ b/a\n@@ -1 +1 @@\n-\xff\n+\xfe\n");
        let patch = file
            .patch_for(&file.hunks[0].fingerprint)
            .unwrap_or_default();
        assert!(patch.contains(&0xff) && patch.contains(&0xfe));
    }

    #[test]
    fn long_diffs_are_cut_for_display_but_not_in_the_patch() {
        let mut diff = b"--- a/a\n+++ b/a\n@@ -0,0 +1,7000 @@\n".to_vec();
        for _ in 0..7000 {
            diff.extend_from_slice(b"+x\n");
        }
        let file = parse_diff("a", &diff);
        assert!(file.truncated);
        assert_eq!(file.hunks[0].lines.len(), MAX_LINES);
        assert_eq!(file.patch_for(&file.hunks[0].fingerprint), Some(diff));
    }

    #[test]
    fn recognises_binary_content() {
        assert!(
            parse_diff(
                "a",
                b"diff --git a/a b/a\nBinary files a/a and b/a differ\n"
            )
            .binary
        );
        assert!(untracked_diff("a", b"PNG\0").binary);
    }
}
