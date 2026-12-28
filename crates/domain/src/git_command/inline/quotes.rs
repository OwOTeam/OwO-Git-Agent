//! Quotes, and everything that a shell replaces with something else.

use super::pieces::Command;
use super::reader::Reader;
use super::words::{BLANK, has_signs, is_plain, up_to};

impl<'a> Reader<'a> {
    pub(super) fn literal(&mut self, command: &mut Command) {
        let rest = self.rest();
        let end = rest.find('\'');
        let word = command.word();
        word.quoted = true;
        word.text.push_str(&rest[..end.unwrap_or(rest.len())]);
        word.odd |= end.is_none();
        if end.is_none() {
            self.lose(self.at);
        }
        self.at += end.map_or(rest.len(), |end| end + 1);
    }

    /// Between double quotes.
    pub(super) fn quoted(&mut self, command: &mut Command) {
        let start = self.at;
        command.word().quoted = true;
        loop {
            match self.next() {
                Some('"') => return,
                None => {
                    self.lose(start);
                    return command.odd("");
                }
                Some('`') if self.is_power() => {
                    self.next();
                    command.odd("");
                }
                Some('\\') if self.is_power() => command.push('\\', false),
                Some('\\') => match self.rest().chars().next() {
                    Some(letter @ ('$' | '`' | '"' | '\\')) => {
                        self.next();
                        command.push(letter, false);
                    }
                    Some('\n') => {
                        self.next();
                    }
                    _ => command.push('\\', false),
                },
                Some('$') => match self.message() {
                    Some(message) => command.word().text.push_str(message),
                    None if self.rest().starts_with('\'') => command.push('$', true),
                    None => self.replaced(command, true),
                },
                Some('`') => {
                    self.inner('`', false);
                    command.odd("$()");
                }
                Some(letter) => {
                    let odd = letter.is_control() && !matches!(letter, '\n' | '\t');
                    command.push(letter, odd);
                }
            }
        }
    }

    /// Behind a `$`, where the shell puts something else.
    pub(super) fn replaced(&mut self, command: &mut Command, is_quoted: bool) {
        if self.takes_home(command, is_quoted) {
            return;
        }
        if self.take("(") {
            let counts = self.rest().starts_with('(');
            self.inner(')', counts);
            command.odd("$()");
        } else if self.take("{") {
            let start = self.at;
            self.deep(|own| own.braces(is_quoted));
            command.odd(&format!("${{{}", &self.line[start..self.at]));
        } else if self.take("'") {
            // Here, a quote can stand behind a `\`.
            let start = self.at;
            command.odd("");
            while let Some(letter) = self.next() {
                match letter {
                    '\'' => return,
                    '\\' => {
                        self.next();
                    }
                    _ => command.push(letter, true),
                }
            }
            self.lose(start);
        } else {
            command.push('$', true);
        }
    }

    /// `$HOME`, where it stands for one word.
    fn takes_home(&mut self, command: &mut Command, is_quoted: bool) -> bool {
        let is_name = |c: char| c.is_ascii_alphanumeric() || c == '_';
        let plain = |home: &&str| is_quoted || home.chars().all(|c| is_plain(c, Some("x")));
        let Some(home) = self.manner.home.filter(plain) else {
            return false;
        };
        let bare = self.rest().strip_prefix("HOME");
        let is_there = bare.is_some_and(|behind| !behind.starts_with(is_name));
        if (is_there && self.take("HOME")) || self.take("{HOME}") {
            command.word().text.push_str(home);
            return true;
        }
        false
    }

    /// Between `${` and `}`. Commands can stand in there, too.
    fn braces(&mut self, is_quoted: bool) {
        let start = self.at;
        let mut nobody = Command::default();
        while let Some(letter) = self.next() {
            match letter {
                '}' => return,
                '\\' => {
                    self.next();
                }
                '$' => self.replaced(&mut nobody, is_quoted),
                '`' => self.inner('`', false),
                '\'' if !is_quoted => self.literal(&mut nobody),
                '"' if !is_quoted => self.quoted(&mut nobody),
                _ => {}
            }
        }
        self.lose(start);
    }

    /// `$(cat <<'EOF'`, the way agents write a long message. The shell puts the
    /// text there as it is, without the last ends of lines.
    fn message(&mut self) -> Option<&'a str> {
        // Even a literal message from `cat` starts a second command.
        if self.manner.reserve {
            return None;
        }
        let blank = |text: &'a str| text.trim_start_matches(BLANK);
        let rest = blank(self.rest().strip_prefix('(')?).strip_prefix("cat")?;
        let rest = blank(blank(rest).strip_prefix("<<")?);
        let quote = rest.chars().next().filter(|first| "'\"".contains(*first));
        let (mark, rest) = match quote {
            Some(quote) => rest[1..].split_once(quote)?,
            None => rest.split_at(rest.find(|c: char| !c.is_ascii_alphanumeric() && c != '_')?),
        };
        let rest = blank(rest).strip_prefix('\n')?;
        let (text, rest) = up_to(rest, mark, false).filter(|_| !mark.is_empty())?;
        let rest = rest.trim_start().strip_prefix(')')?;
        if quote.is_none() && has_signs(text) {
            return None;
        }
        self.at = self.line.len() - rest.len();
        Some(text.trim_end_matches('\n'))
    }

    /// A text without quotes around its mark. Only what stands in `$(…)` runs.
    pub(super) fn put_in(&mut self, text: &str) {
        let Some(depth) = self.one_less(text) else {
            return;
        };
        let mut reader = Reader::new(text, self.manner, depth);
        let mut nobody = Command::default();
        while let Some(letter) = reader.next() {
            match letter {
                '\\' => {
                    reader.next();
                }
                '$' => reader.replaced(&mut nobody, true),
                '`' => reader.inner('`', false),
                _ => {}
            }
        }
        self.adopt(reader.found(), &self.here(false, false));
    }

    /// Where PowerShell differs so much that something would not be found. Says
    /// whether the letter is done with.
    pub(super) fn other_rules(&mut self, letter: char, command: &mut Command) -> bool {
        match letter {
            '\\' => command.push('\\', false),
            // It does what `\` does elsewhere.
            '`' => match self.next() {
                Some('\n') | None => {}
                Some(letter) => command.push(letter, true),
            },
            '{' | '}' => {
                self.end_row(command);
                self.certain = false;
            }
            '<' if self.take("#") => match self.rest().find("#>") {
                Some(end) => self.at += end + 2,
                None => self.lose(self.at),
            },
            '<' => command.push('<', true),
            '@' if command.word.is_none() && self.rest().starts_with(['\'', '"']) => {
                let start = self.at;
                let end = if self.take("'") { "\n'@" } else { "\n\"@" };
                match self.rest().split_once(end) {
                    Some((text, _)) => {
                        self.at += text.len() + end.len();
                        command.odd(text.trim_start_matches(['\r', '\n']));
                    }
                    None => self.lose(start),
                }
            }
            _ => return false,
        }
        true
    }
}
