//! Command lines of agents, taken apart so that somebody can see what kind of
//! work they are, and shown without their secrets.
//!
//! This is not how the program decides what may run: `git_command/shell.rs`
//! does that, and it gives up at the first sign it does not know. Here nothing
//! depends on the answer but a word and a picture, so it reads on as well as it
//! can.

use crate::redact::Masked;
use crate::secrets::is_secret_name;

/// Nobody reads more of a command than this.
const SHOWN: usize = 2000;
/// Stands for a secret, and for the text that is given to a command.
const HIDDEN: &str = "•••";

/// A word without its quotes, and where it stands with them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Word {
    pub text: String,
    start: usize,
    end: usize,
}

#[derive(Debug, Default)]
pub struct Line {
    /// The commands in it, each with its words.
    pub commands: Vec<Vec<Word>>,
    /// What gets the output of a command: files, and numbers as in `2>&1`.
    pub written: Vec<String>,
    /// Text between `<<EOF` and `EOF`, which can be a whole file.
    texts: Vec<(usize, usize)>,
}

#[derive(Default)]
struct Reader {
    line: Line,
    command: Vec<Word>,
    word: Option<Word>,
    /// The next word is the target of `>` or the end mark of `<<`.
    target: Option<Target>,
    /// End marks of the texts that begin on the next line.
    marks: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    /// Gets the output.
    File,
    Input,
    Text,
}

impl Reader {
    fn push(&mut self, at: usize, letter: Option<char>, end: usize) {
        let word = self.word.get_or_insert_with(|| Word {
            text: String::new(),
            start: at,
            end,
        });
        word.text.extend(letter);
        word.end = end;
    }

    fn end_word(&mut self) {
        let Some(word) = self.word.take() else { return };
        match self.target.take() {
            Some(Target::Text) => self.marks.push(word.text),
            Some(Target::File) => self.line.written.push(word.text),
            Some(Target::Input) => {}
            None => self.command.push(word),
        }
    }

    fn end_command(&mut self) {
        self.end_word();
        self.target = None;
        if !self.command.is_empty() {
            let command = std::mem::take(&mut self.command);
            self.line.commands.push(command);
        }
    }
}

impl Line {
    pub fn read(text: &str) -> Line {
        let mut reader = Reader::default();
        let mut quote: Option<char> = None;
        let mut at = 0;
        while let Some(letter) = text[at..].chars().next() {
            let next = at + letter.len_utf8();
            let after = text[next..].chars().next();
            if quote == Some(letter) {
                quote = None;
                reader.push(at, None, next);
            } else if letter == '\\' && quote != Some('\'') {
                let end = next + after.map_or(0, char::len_utf8);
                // Before the end of a line, it only joins two lines.
                if after != Some('\n') {
                    reader.push(at, after, end);
                }
                at = end;
                continue;
            } else if quote.is_some() {
                reader.push(at, Some(letter), next);
            } else {
                match letter {
                    '"' | '\'' => {
                        quote = Some(letter);
                        reader.push(at, None, next);
                    }
                    '\n' => {
                        reader.end_command();
                        at = reader.skip_texts(text, next);
                        continue;
                    }
                    '#' if reader.word.is_none() => {
                        at = text[at..].find('\n').map_or(text.len(), |end| at + end);
                        continue;
                    }
                    '<' | '>' => {
                        at = reader.redirect(text, at);
                        continue;
                    }
                    // `&>` sends the output somewhere, and ends nothing.
                    '&' if after == Some('>') => reader.end_word(),
                    ';' | '|' | '&' | '(' | ')' | '`' => reader.end_command(),
                    _ if letter.is_whitespace() => reader.end_word(),
                    _ => reader.push(at, Some(letter), next),
                }
            }
            at = next;
        }
        reader.end_command();
        reader.line
    }
}

impl Reader {
    /// `2>&1`, `>> file`, `<<EOF`. Gives the place behind the signs.
    fn redirect(&mut self, text: &str, at: usize) -> usize {
        // The number in front says which output it is.
        let is_number = |word: &Word| word.text.bytes().all(|byte| byte.is_ascii_digit());
        if self.word.as_ref().is_some_and(is_number) {
            self.word = None;
        }
        self.end_word();
        let rest = &text[at..];
        let signs = rest
            .find(|c| !"<>&|-".contains(c))
            .map_or(rest, |end| &rest[..end]);
        self.target = Some(match signs {
            "<<" | "<<-" => Target::Text,
            _ if signs.starts_with('<') && !signs.contains('>') => Target::Input,
            _ => Target::File,
        });
        at + signs.len()
    }

    /// Goes behind the texts that were announced on the line before.
    fn skip_texts(&mut self, text: &str, mut at: usize) -> usize {
        for mark in std::mem::take(&mut self.marks) {
            let start = at;
            let mut end = text.len();
            at = text.len();
            let mut place = start;
            for line in text[start..].split_inclusive('\n') {
                if line.trim() == mark {
                    (end, at) = (place, place + line.len());
                    break;
                }
                place += line.len();
            }
            self.line.texts.push((start, end));
        }
        at
    }
}

/// A command as it can be shown: without secrets, without the files that are
/// written in it, and not too long. Rather too much is hidden than too little.
pub fn shown(command: &str) -> String {
    let line = Line::read(command);
    let mut hidden = line.texts.clone();
    for words in &line.commands {
        let program = words.iter().find(|word| !is_assignment(&word.text));
        let is_database = program.is_some_and(|word| {
            let name = word.text.rsplit('/').next().unwrap_or_default();
            ["mysql", "mysqldump", "mariadb", "sshpass"].contains(&name)
        });
        for (index, word) in words.iter().enumerate() {
            let raw = &command[word.start..word.end];
            let before = index.checked_sub(1).map(|at| &words[at].text[..]);
            let from = match raw.split_once('=') {
                Some((name, value)) if is_secret_name(name.trim_start_matches('-')) => {
                    (!value.is_empty()).then(|| name.len() + 1)
                }
                _ if before.is_some_and(is_secret_option) && !raw.starts_with('-') => Some(0),
                // `curl -u name:password`
                _ if matches!(before, Some("-u" | "--user")) => raw.find(':').map(|at| at + 1),
                _ if is_database && raw.starts_with("-p") && raw.len() > 2 => Some(2),
                _ => password(raw),
            };
            if let Some(from) = from {
                let end = match password(raw) {
                    Some(at) if at == from => word.start + raw.rfind('@').unwrap_or(raw.len()),
                    _ => word.end,
                };
                hidden.push((word.start + from, end));
            }
        }
    }
    hidden.sort_unstable();
    let mut safe = String::with_capacity(command.len());
    let mut done = 0;
    for (start, end) in hidden.into_iter().filter(|(start, end)| start < end) {
        if start < done {
            continue;
        }
        safe.push_str(&command[done..start]);
        safe.push_str(HIDDEN);
        if command[start..end].ends_with('\n') {
            safe.push('\n');
        }
        done = end;
    }
    safe.push_str(&command[done..]);
    // What looks like a key is hidden wherever it stands.
    let safe = Masked::default().mask(&safe);
    let safe = without_numbers(&safe);
    match safe.char_indices().nth(SHOWN) {
        Some((end, _)) => format!("{}…", &safe[..end]),
        None => safe,
    }
}

/// Where the password of `https://name:password@host` begins.
fn password(word: &str) -> Option<usize> {
    let start = word.find("://")? + 3;
    let account = &word[start..word.rfind('@').filter(|at| *at > start)?];
    Some(start + account.find(':')? + 1)
}

/// `--token`, but not the name of a variable.
fn is_secret_option(word: &str) -> bool {
    word.starts_with("--") && !word.contains('=') && is_secret_name(&word[2..])
}

/// `NAME=value` in front of a command.
pub fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        !name.is_empty()
            && !name.starts_with(|c: char| c.is_ascii_digit())
            && name
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
    })
}

/// Models need `[[SECRET_1]]` to tell secrets apart. People do not.
fn without_numbers(text: &str) -> String {
    let mut parts = text.split("[[SECRET_");
    let mut result = parts.next().unwrap_or_default().to_owned();
    for part in parts {
        result.push_str(HIDDEN);
        result.push_str(part.split_once("]]").map_or("", |(_, rest)| rest));
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str) -> Vec<Vec<String>> {
        let commands = Line::read(text).commands;
        let words = |command: Vec<Word>| command.into_iter().map(|word| word.text).collect();
        commands.into_iter().map(words).collect()
    }

    #[test]
    fn takes_a_line_apart() {
        assert_eq!(
            read("cd web && FOO='a b' npm run \"build all\" 2>&1 | tee log.txt; echo a\\ b # done"),
            [
                vec!["cd", "web"],
                vec!["FOO=a b", "npm", "run", "build all"],
                vec!["tee", "log.txt"],
                vec!["echo", "a b"],
            ]
        );
        assert_eq!(read("make >> out.txt &"), [vec!["make"]]);
        assert_eq!(read("make &> out.txt test"), [vec!["make", "test"]]);
        assert_eq!(read("a \\\n  b\nc"), [vec!["a", "b"], vec!["c"]]);
        assert_eq!(read("it's not closed"), [vec!["its not closed"]]);
        assert!(read("  ").is_empty());
    }

    #[test]
    fn a_text_for_a_command_is_no_command() {
        let line = "cat > a.sh <<'EOF'\ncargo test\nEOF\nls";
        assert_eq!(read(line), [vec!["cat"], vec!["ls"]]);
        assert_eq!(shown(line), "cat > a.sh <<'EOF'\n•••\nEOF\nls");
        // Nobody wrote the end mark.
        assert_eq!(read("cat <<EOF\ncargo test"), [vec!["cat"]]);
    }

    #[test]
    fn shows_no_secret() {
        for (line, safe) in [
            ("DB_PASSWORD=ab ./run", "DB_PASSWORD=••• ./run"),
            ("tool --token abc --all", "tool --token ••• --all"),
            ("tool --api-key='a b' x", "tool --api-key=••• x"),
            (
                concat!("curl -u ", "ann:pw https://a.example"),
                "curl -u ann:••• https://a.example",
            ),
            ("mysql -pabc -u root", "mysql -p••• -u root"),
            (
                "git clone https://ann:pw@a.example/b",
                "git clone https://ann:•••@a.example/b",
            ),
            ("tool --password", "tool --password"),
            ("mkdir -p src", "mkdir -p src"),
            ("cargo test -p domain", "cargo test -p domain"),
        ] {
            assert_eq!(shown(line), safe);
        }
        let key = format!("ghp_{}", "0123456789abcdefghij");
        assert_eq!(shown(&format!("echo {key} | x")), "echo ••• | x");
        assert_eq!(shown(&"ä".repeat(3000)).chars().count(), SHOWN + 1);
    }
}
