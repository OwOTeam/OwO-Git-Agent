//! Changes some lines of a file and leaves every other byte as it is.

use crate::diff::display_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditError {
    /// The file is not valid UTF-8, so its lines were shown with replacements.
    NotText,
    /// Other lines are there than the user saw.
    Outdated,
    /// A single line contains a line break.
    BadLine,
}

/// Replaces the lines `old`, which start at line `first` (counted from one),
/// by the lines `new`. Lines carry no line ends.
///
/// Lines that stay the same at the beginning and the end keep their exact
/// bytes. New ones get the line end that is used around them, so a file from
/// Windows stays one, and a last line without an end stays without.
pub fn replace_lines(
    content: &[u8],
    first: usize,
    old: &[String],
    new: &[String],
) -> Result<Vec<u8>, EditError> {
    if std::str::from_utf8(content).is_err() {
        return Err(EditError::NotText);
    }
    if new.iter().any(|line| line.contains(['\n', '\r'])) {
        return Err(EditError::BadLine);
    }
    let lines: Vec<&[u8]> = content.split_inclusive(|byte| *byte == b'\n').collect();
    let start = first.checked_sub(1).ok_or(EditError::Outdated)?;
    let current = start
        .checked_add(old.len())
        .and_then(|end| lines.get(start..end))
        .ok_or(EditError::Outdated)?;
    if current
        .iter()
        .zip(old)
        .any(|(now, seen)| display_text(now) != *seen)
    {
        return Err(EditError::Outdated);
    }

    let kept_before = old.iter().zip(new).take_while(|(a, b)| a == b).count();
    let shorter = old.len().min(new.len());
    let kept_after = old
        .iter()
        .rev()
        .zip(new.iter().rev())
        .take(shorter - kept_before)
        .take_while(|(a, b)| a == b)
        .count();
    let changed_from = start + kept_before;
    let changed_to = start + old.len() - kept_after;

    let line_end = line_end(&lines, changed_from);
    let mut parts: Vec<Vec<u8>> = Vec::with_capacity(lines.len() + new.len());
    parts.extend(lines[..changed_from].iter().map(|line| line.to_vec()));
    for line in &new[kept_before..new.len() - kept_after] {
        let mut bytes = line.clone().into_bytes();
        bytes.extend_from_slice(line_end);
        parts.push(bytes);
    }
    parts.extend(lines[changed_to..].iter().map(|line| line.to_vec()));

    // Only the last line may lack an end, and it does so if it did before.
    let open_end = lines.last().is_some_and(|line| !line.ends_with(b"\n"));
    let count = parts.len();
    for (index, line) in parts.iter_mut().enumerate() {
        let last = index + 1 == count;
        if last && open_end {
            while line
                .last()
                .is_some_and(|byte| matches!(byte, b'\n' | b'\r'))
            {
                line.pop();
            }
        } else if !line.ends_with(b"\n") {
            line.extend_from_slice(line_end);
        }
    }
    Ok(parts.concat())
}

/// The line end next to the change, or the usual one in an empty file.
fn line_end(lines: &[&[u8]], near: usize) -> &'static [u8] {
    let ended = |line: &&&[u8]| line.ends_with(b"\n");
    let after = lines[near.min(lines.len())..].iter().find(ended);
    let before = lines[..near.min(lines.len())].iter().rev().find(ended);
    match after.or(before) {
        Some(line) if line.ends_with(b"\r\n") => b"\r\n",
        _ => b"\n",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edit(content: &str, first: usize, old: &[&str], new: &[&str]) -> Result<String, EditError> {
        let owned = |lines: &[&str]| -> Vec<String> {
            lines.iter().map(|line| (*line).to_owned()).collect()
        };
        let edited = replace_lines(content.as_bytes(), first, &owned(old), &owned(new))?;
        Ok(String::from_utf8_lossy(&edited).into_owned())
    }

    #[test]
    fn replaces_adds_and_removes_lines() {
        let text = "a\nb\nc\n";
        assert_eq!(edit(text, 2, &["b"], &["B"]).as_deref(), Ok("a\nB\nc\n"));
        assert_eq!(
            edit(text, 1, &["a", "b"], &["a", "x", "", "b"]).as_deref(),
            Ok("a\nx\n\nb\nc\n")
        );
        assert_eq!(edit(text, 2, &["b", "c"], &[]).as_deref(), Ok("a\n"));
        assert_eq!(edit("", 1, &[], &["new"]).as_deref(), Ok("new\n"));
    }

    #[test]
    fn exchanging_both_sides_takes_it_back() {
        for text in ["a\nb\nc\n", "a\r\nb\r\nc\r\n", "a\nb\nc"] {
            let changed = edit(text, 2, &["b", "c"], &["b", "C", "d"]).unwrap_or_default();
            assert_ne!(changed, text);
            let back = edit(&changed, 2, &["b", "C", "d"], &["b", "c"]);
            assert_eq!(back.as_deref(), Ok(text));
        }
    }

    #[test]
    fn keeps_line_ends_and_a_missing_last_one() {
        assert_eq!(
            edit("a\r\nb\r\n", 1, &["a"], &["A", "x"]).as_deref(),
            Ok("A\r\nx\r\nb\r\n")
        );
        assert_eq!(
            edit("a\nb", 2, &["b"], &["B", "c"]).as_deref(),
            Ok("a\nB\nc")
        );
        assert_eq!(edit("a\nb", 1, &["a"], &["A"]).as_deref(), Ok("A\nb"));
        // Mixed ends: lines that were not touched stay exactly as they are.
        assert_eq!(
            edit("a\r\nb\nc\r\n", 1, &["a", "b", "c"], &["a", "b", "C"]).as_deref(),
            Ok("a\r\nb\nC\r\n")
        );
    }

    #[test]
    fn refuses_what_does_not_fit() {
        let text = "a\nb\n";
        for (first, old) in [(1, "b"), (3, "c"), (0, "a"), (usize::MAX, "a")] {
            assert_eq!(edit(text, first, &[old], &["x"]), Err(EditError::Outdated));
        }
        assert_eq!(edit(text, 1, &["a"], &["x\ny"]), Err(EditError::BadLine));
        assert_eq!(
            replace_lines(b"\xff\n", 1, &["\u{fffd}".to_owned()], &[]),
            Err(EditError::NotText)
        );
    }
}
