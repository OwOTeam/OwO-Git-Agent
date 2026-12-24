//! Lines for the shell, as agents show them when they ask.
//!
//! A question about such a line may be left out if it is one command of Git,
//! because another one follows. So a line has to be understood exactly the way
//! a shell does. Where that is not certain, the answer is "not understood".

const SHELLS: [&str; 6] = ["bash", "sh", "zsh", "/bin/bash", "/bin/sh", "/bin/zsh"];
/// Options in front of the command that change nothing but the place and the
/// output. Others can bring settings along, and with them programs.
const HARMLESS: [&str; 3] = ["--no-pager", "-P", "--no-optional-locks"];

/// The words Git gets, if the line is one single command of Git and nothing
/// else. `None` if there is more, or if it is not certain.
pub fn only_git(line: &str) -> Option<Vec<String>> {
    let mut words = split(line)?;
    // Codex says how it calls the shell. The line is one word then.
    if let [shell, option, inner] = &words[..]
        && SHELLS.contains(&shell.as_str())
        && matches!(option.as_str(), "-c" | "-lc")
    {
        words = split(inner)?;
    }
    if words.first()? != "git" {
        return None;
    }
    words.remove(0);
    let mut at = 0;
    while words.get(at)?.starts_with('-') {
        at += match words[at].as_str() {
            "-C" => 2,
            option if HARMLESS.contains(&option) => 1,
            _ => return None,
        };
    }
    Some(words)
}

/// Splits a line without anything that a shell replaces, such as `$` and `*`,
/// and without a second command. Everything that is not plainly a letter of a
/// word makes it "not understood".
fn split(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut letters = line.trim_matches([' ', '\n']).chars();
    while let Some(letter) = letters.next() {
        match letter {
            ' ' | '\t' => words.extend(word.take()),
            '\'' | '"' => {
                let word = word.get_or_insert_default();
                loop {
                    match letters.next()? {
                        end if end == letter => break,
                        // Within double quotes, these still mean something.
                        '$' | '`' | '\\' if letter == '"' => return None,
                        inner => word.push(inner),
                    }
                }
            }
            // At the beginning and after `=` and `:`, a folder stands for `~`.
            '~' if !ends_plainly(word.as_deref()) => return None,
            // A program stands for `=x` at the beginning, in zsh.
            '=' if word.is_none() => return None,
            plain if plain.is_alphanumeric() || "-_./:=@^+,%~".contains(plain) => {
                word.get_or_insert_default().push(plain);
            }
            _ => return None,
        }
    }
    words.extend(word);
    Some(words)
}

/// As in `HEAD~1`.
fn ends_plainly(word: Option<&str>) -> bool {
    word.is_some_and(|word| word.ends_with(|letter: char| letter.is_ascii_alphanumeric()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_words_as_a_shell_does() {
        for (line, words) in [
            (
                "git commit -m 'fix; done & dusted'",
                "commit|-m|fix; done & dusted",
            ),
            ("/bin/bash -lc 'git rebase main'", "rebase|main"),
            (r#"bash -lc "git commit -m 'a b'""#, "commit|-m|a b"),
            (r#"bash -c 'git commit -m '"'"'a'"'"''"#, "commit|-m|a"),
            (" git push ", "push"),
            ("git reset HEAD~1", "reset|HEAD~1"),
            (
                "git -C sub --no-pager add a.txt",
                "-C|sub|--no-pager|add|a.txt",
            ),
            ("git commit -m ''", "commit|-m|"),
            ("git add 'a'b\"c\"", "add|abc"),
        ] {
            assert_eq!(
                only_git(line).map(|w| w.join("|")).as_deref(),
                Some(words),
                "{line}"
            );
        }
    }

    #[test]
    fn does_not_guess() {
        for line in [
            "git add . && rm -rf x",
            "git log | sh",
            "git commit -m \"$(rm x)\"",
            "git commit -m `rm x`",
            "gitk",
            "rm x; git status",
            "git show > a",
            "git commit -m 'open",
            "git add a\ntouch evil",
            "git add a # b",
            // Quotes that only seem to belong together.
            "bash -lc 'git commit -m \"a'; touch EVIL; echo '\"b'",
            "bash -lc 'git status' touch",
            "bash -lc git status",
            "bash -x -c 'git status'",
            // Settings can bring programs along.
            "git -c \"alias.x=!touch commit EVIL\" x",
            "git -c core.hooksPath=evil commit -m x",
            "git --config-env=a=b commit",
            "git --exec-path=evil commit",
            "git --git-dir=evil commit",
            // The shell makes other words of these.
            "git add *",
            "git add {a,b}",
            "git add ~/x",
            "git add =x",
            "git commit a=~",
            "git commit a=b:~",
            "git add a\\ b",
            "git add a\u{a0}b",
            "PATH=x git push",
            "/usr/bin/git push",
            "git",
            "git -C",
        ] {
            assert_eq!(only_git(line), None, "{line}");
        }
    }
}
