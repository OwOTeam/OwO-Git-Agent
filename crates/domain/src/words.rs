//! A command line, split into words the way people write it.

/// Spaces separate, and quotes keep together. Nothing is replaced: there is no
/// shell, so `$HOME` and `*` stay what they are. `None` if a quote is open.
pub fn split(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quote: Option<char> = None;
    for letter in line.chars() {
        match (quote, letter) {
            (Some(open), _) if letter == open => quote = None,
            (Some(_), _) => word.get_or_insert_default().push(letter),
            (None, '"' | '\'') => {
                quote = Some(letter);
                word.get_or_insert_default();
            }
            (None, _) if letter.is_whitespace() => words.extend(word.take()),
            (None, _) => word.get_or_insert_default().push(letter),
        }
    }
    words.extend(word);
    quote.is_none().then_some(words)
}

/// Lines such as `NAME=value`. The names of variables are plain letters.
pub fn variables(text: &str) -> Option<Vec<(String, String)>> {
    let lines = text.lines().map(str::trim).filter(|line| !line.is_empty());
    lines
        .map(|line| {
            let (name, value) = line.split_once('=')?;
            let name = name.trim();
            let fits = !name.is_empty()
                && !name.starts_with(|c: char| c.is_ascii_digit())
                && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
            fits.then(|| (name.to_owned(), value.trim().to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keeps_quoted_words_together() {
        let words = split(r#"npx -y  "@a/b c" --dir='D:\My Files' "" $HOME"#).unwrap();
        assert_eq!(
            words,
            ["npx", "-y", "@a/b c", r"--dir=D:\My Files", "", "$HOME"]
        );
        assert_eq!(split("a \"b"), None);
        assert_eq!(split("  "), Some(Vec::new()));
    }

    #[test]
    fn reads_variables_line_by_line() {
        let found = variables("A=1\n\n B_2 = x=y \n").unwrap();
        assert_eq!(
            found,
            [("A".into(), "1".into()), ("B_2".into(), "x=y".into())]
        );
        for wrong in ["A", "=x", "1A=x", "A B=x"] {
            assert_eq!(variables(wrong), None, "{wrong}");
        }
    }
}
