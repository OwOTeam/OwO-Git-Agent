//! Lines for the shell, as agents show them when they ask.

/// Whether a line for the shell is one single command of Git. Then the
/// question about the rehearsal is enough, and there is no second one.
pub fn is_only_git(line: &str) -> bool {
    let line = line.trim();
    // Codex says how it calls the shell.
    let inner = ["/bin/bash -lc ", "bash -lc ", "/bin/sh -c ", "sh -c "]
        .iter()
        .find_map(|shell| line.strip_prefix(shell))
        .map_or(line, |rest| rest.trim().trim_matches(['\'', '"']));
    let mut quote = None;
    for letter in inner.chars() {
        match (quote, letter) {
            (None, '\'' | '"') => quote = Some(letter),
            (Some(open), _) if letter == open => quote = None,
            // Also inside of double quotes, these begin another command.
            (None | Some('"'), '$' | '`' | '\\') => return false,
            (None, ';' | '|' | '&' | '<' | '>' | '(' | ')' | '\n') => return false,
            _ => {}
        }
    }
    quote.is_none() && inner.starts_with("git ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_line_with_a_second_command_is_not_only_git() {
        for line in [
            "git commit -m 'fix; done & dusted'",
            "/bin/bash -lc 'git rebase main'",
            " git push ",
        ] {
            assert!(is_only_git(line), "{line}");
        }
        for line in [
            "git add . && rm -rf x",
            "git log | sh",
            "git commit -m \"$(rm x)\"",
            "git commit -m `rm x`",
            "gitk",
            "rm x; git status",
            "git show > a",
            "git commit -m 'open",
        ] {
            assert!(!is_only_git(line), "{line}");
        }
    }
}
