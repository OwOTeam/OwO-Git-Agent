//! What a single line of YAML means.

use super::Yaml;

/// Empty, or only a remark.
pub(super) fn is_blank(line: &str) -> bool {
    let text = line.trim_start();
    text.is_empty() || text.starts_with('#')
}

pub(super) fn is_item(text: &str) -> bool {
    text == "-" || text.starts_with("- ")
}

/// The first line of a text with several lines: `|`, `>-` or `|2`.
pub(super) fn is_header(text: &str) -> bool {
    let signs = without_remark(&text[1..]);
    signs.len() <= 2
        && signs
            .bytes()
            .all(|sign| matches!(sign, b'+' | b'-' | b'1'..=b'9'))
}

/// The name at the beginning of a line, and the value behind its colon.
pub(super) fn name(text: &str) -> Option<(String, &str)> {
    let (name, rest) = match text.as_bytes().first()? {
        b'"' | b'\'' => {
            let (quote, rest) = text.split_at(1);
            let mut name = String::new();
            let after = quoted(quote, rest, &mut name).ok()??;
            (name, after.trim_start())
        }
        // A tab must not be in front of a name.
        b'{' | b'[' | b'\t' => return None,
        _ if is_item(text) => return None,
        _ => {
            let at = colon(without_remark(text))?;
            (text[..at].trim_end().to_owned(), &text[at..])
        }
    };
    // In `https://…`, the colon is part of the word.
    let rest = rest.strip_prefix(':')?;
    if !rest.is_empty() && !rest.starts_with([' ', '\t']) {
        return None;
    }
    let rest = rest.trim_start();
    Some((name, if is_blank(rest) { "" } else { rest }))
}

/// Where a colon ends the name.
fn colon(text: &str) -> Option<usize> {
    let mut colons = text.match_indices(':').map(|(at, _)| at);
    colons.find(|at| text[at + 1..].is_empty() || text[at + 1..].starts_with([' ', '\t']))
}

pub(super) fn without_remark(text: &str) -> &str {
    if text.starts_with('#') {
        return "";
    }
    let end = text.find(" #").or_else(|| text.find("\t#"));
    text[..end.unwrap_or(text.len())].trim_end()
}

pub(super) fn plain(text: String) -> Yaml {
    if matches!(text.as_str(), "" | "~" | "null") {
        Yaml::Nothing
    } else {
        Yaml::Text(text)
    }
}

/// Where a text without quotes ends that is between brackets.
pub(super) fn end_inside(text: &str) -> usize {
    let bytes = text.as_bytes();
    let is_end = |at: usize| match bytes[at] {
        b',' | b'{' | b'}' | b'[' | b']' => true,
        b':' => matches!(
            bytes.get(at + 1),
            None | Some(b' ' | b'\t' | b',' | b'{' | b'}' | b'[' | b']')
        ),
        b'#' => at > 0 && bytes[at - 1] == b' ',
        _ => false,
    };
    (0..bytes.len())
        .find(|at| is_end(*at))
        .unwrap_or(bytes.len())
}

/// Reads on in a text with quotes, and gives what follows it. `None` if it goes
/// on in the next line, and an error for a sign that nobody knows.
pub(super) fn quoted<'a>(
    quote: &str,
    text: &'a str,
    into: &mut String,
) -> Result<Option<&'a str>, ()> {
    let mut rest = text;
    loop {
        let Some(at) = rest.find(|letter: char| letter == '\\' || quote.starts_with(letter)) else {
            into.push_str(rest);
            return Ok(None);
        };
        into.push_str(&rest[..at]);
        let (sign, after) = rest[at..].split_at(1);
        rest = after;
        if sign == "\\" {
            if quote == "'" {
                into.push('\\');
            } else {
                rest = escaped(rest, into).ok_or(())?;
            }
        } else if let Some(after) = rest.strip_prefix('\'').filter(|_| quote == "'") {
            // Two of them stand for one.
            into.push('\'');
            rest = after;
        } else {
            return Ok(Some(rest));
        }
    }
}

/// What a `\` stands for, with the signs after it.
fn escaped<'a>(text: &'a str, into: &mut String) -> Option<&'a str> {
    let sign = text.chars().next()?;
    let rest = &text[sign.len_utf8()..];
    let digits = match sign {
        'x' => 2,
        'u' => 4,
        'U' => 8,
        // Ends of lines and the like. A space is good enough to show them.
        'n' | 'r' | 't' | '0' | 'a' | 'b' | 'e' | 'f' | 'v' | 'N' | '_' | 'L' | 'P' => {
            into.push(' ');
            return Some(rest);
        }
        _ => {
            into.push(sign);
            return Some(rest);
        }
    };
    let number = u32::from_str_radix(rest.get(..digits)?, 16).ok()?;
    into.push(char::from_u32(number).unwrap_or(char::REPLACEMENT_CHARACTER));
    Some(&rest[digits..])
}
