//! The same for TOML. The library keeps the order, the comments and the spaces,
//! but it writes the line ends and the end of the file in its own way. So only
//! the lines that the change is about come from it.

use toml_edit::DocumentMut;

/// `text` with a change. `None` if `edit` finds something else than expected.
pub(crate) fn patched_toml(
    text: &str,
    edit: impl Fn(&mut DocumentMut) -> Option<()>,
) -> Option<String> {
    let mut content: DocumentMut = text.parse().ok()?;
    let before = content.to_string();
    edit(&mut content)?;
    let after = content.to_string();
    if after == before {
        return Some(text.to_owned());
    }
    let result = with_lines_of(text, &before, &after)?;
    let found: DocumentMut = result.parse().ok()?;
    found
        .to_string()
        .lines()
        .eq(after.lines())
        .then_some(result)
}

/// `before` and `after` are what the library writes without and with the change.
/// `before` has the same lines as `text`, only their ends can be others.
fn with_lines_of(text: &str, before: &str, after: &str) -> Option<String> {
    let old: Vec<&str> = text.split_inclusive('\n').collect();
    let before: Vec<&str> = before.lines().collect();
    let after: Vec<&str> = after.lines().collect();
    if old.len() != before.len() {
        return None;
    }
    let pairs = before.iter().zip(&after);
    let above = pairs.take_while(|(was, now)| was == now).count();
    let pairs = before[above..]
        .iter()
        .rev()
        .zip(after[above..].iter().rev());
    let below = pairs.take_while(|(was, now)| was == now).count();

    let line_end = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut result = old[..above].concat();
    if !result.is_empty() && !result.ends_with('\n') {
        result.push_str(line_end);
    }
    for line in &after[above..after.len() - below] {
        result.push_str(line);
        result.push_str(line_end);
    }
    result.push_str(&old[old.len() - below..].concat());
    // Without a line end at the end of the file, it stays so.
    if !text.is_empty() && !text.ends_with('\n') && result.ends_with(line_end) {
        result.truncate(result.len() - line_end.len());
    }
    Some(result)
}
