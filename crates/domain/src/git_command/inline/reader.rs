//! Goes through a line once, letter by letter, the way a shell does.

use super::pieces::{Command, Mark, Target, Word};
use super::words::{BLANK, QUIET, RESERVED, SHELLS, STARTERS, has_signs, is_plain, name_of, up_to};
use super::{Found, InLine, read};
use crate::work::line::is_assignment;

/// Brackets inside of brackets. Nobody writes more, and each needs memory.
const DEEPEST: usize = 40;
pub(super) struct Reader<'a> {
    line: &'a str,
    at: usize,
    depth: usize,
    level: usize,
    commands: Vec<(InLine, Option<usize>)>,
    folders: Vec<String>,
    /// Whether the next command runs, and where, does not depend on anything.
    certain: bool,
    alone: bool,
    /// Texts that begin on the next line.
    marks: Vec<Mark>,
    texts: Vec<Option<String>>,
}

impl<'a> Reader<'a> {
    pub fn new(line: &'a str, depth: usize) -> Self {
        Reader {
            line,
            at: 0,
            depth,
            level: 0,
            commands: Vec::new(),
            folders: Vec::new(),
            certain: true,
            alone: true,
            marks: Vec::new(),
            texts: Vec::new(),
        }
    }

    pub fn found(self) -> Found {
        let texts = self.texts;
        let commands = self.commands.into_iter().map(|(command, text)| InLine {
            input: text.and_then(|text| texts.get(text).cloned().flatten()),
            ..command
        });
        Found {
            commands: commands.collect(),
            alone: self.alone,
        }
    }

    fn rest(&self) -> &'a str {
        &self.line[self.at..]
    }

    fn next(&mut self) -> Option<char> {
        let letter = self.rest().chars().next()?;
        self.at += letter.len_utf8();
        Some(letter)
    }

    fn take(&mut self, words: &str) -> bool {
        let is_there = self.rest().starts_with(words);
        self.at += if is_there { words.len() } else { 0 };
        is_there
    }

    /// Reads up to `end`, and over it.
    pub fn commands(&mut self, end: Option<char>) {
        let mut command = Command::default();
        while let Some(letter) = self.next() {
            if Some(letter) == end {
                break;
            }
            match letter {
                ' ' | '\t' => self.end_word(&mut command),
                '\n' => {
                    self.end(&mut command);
                    self.skip_texts();
                }
                ';' => self.end(&mut command),
                '&' if self.take("&") => self.end(&mut command),
                // `&>` sends the output somewhere, and ends nothing.
                '&' if self.rest().starts_with('>') => self.end_word(&mut command),
                '|' if self.take("|") => {
                    self.end(&mut command);
                    self.certain = false;
                }
                '&' | '|' => {
                    self.end(&mut command);
                    self.alone = false;
                }
                '(' => {
                    self.end(&mut command);
                    self.inner(')');
                }
                // Of a `case`, for example.
                ')' => {
                    self.end(&mut command);
                    (self.certain, self.alone) = (false, false);
                }
                '#' if command.word.is_none() => {
                    let end = self.rest().find('\n');
                    self.at = end.map_or(self.line.len(), |end| self.at + end);
                }
                '<' | '>' => self.redirect(&mut command, letter),
                '\\' => match self.next() {
                    // It only joins two lines.
                    Some('\n') => {}
                    Some(letter) => {
                        command.push(letter, letter.is_control());
                        command.word().quoted = true;
                    }
                    None => command.odd(),
                },
                '\'' => self.literal(&mut command),
                '"' => self.quoted(&mut command),
                '$' => self.replaced(&mut command),
                '`' => {
                    self.inner('`');
                    command.odd();
                }
                other => {
                    let before = command.word.as_ref().map(|word| &word.text[..]);
                    let odd = !is_plain(other, before);
                    command.push(other, odd);
                }
            }
        }
        self.end(&mut command);
    }

    /// Commands in brackets. A `cd` in there does not count outside.
    fn inner(&mut self, end: char) {
        self.alone = false;
        if self.level == DEEPEST {
            self.at = self.line.len();
            self.certain = false;
            return;
        }
        self.level += 1;
        let (folders, certain) = (self.folders.clone(), self.certain);
        self.commands(Some(end));
        (self.folders, self.certain) = (folders, certain);
        self.level -= 1;
    }

    fn literal(&mut self, command: &mut Command) {
        command.word().quoted = true;
        let rest = self.rest();
        let end = rest.find('\'');
        command
            .word()
            .text
            .push_str(&rest[..end.unwrap_or(rest.len())]);
        command.word().odd |= end.is_none();
        self.at += end.map_or(rest.len(), |end| end + 1);
    }

    /// Between double quotes.
    fn quoted(&mut self, command: &mut Command) {
        command.word().quoted = true;
        loop {
            match self.next() {
                Some('"') => return,
                None => return command.odd(),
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
                    None => self.replaced(command),
                },
                Some('`') => {
                    self.inner('`');
                    command.odd();
                }
                Some(letter) => {
                    let odd = letter.is_control() && !matches!(letter, '\n' | '\t');
                    command.push(letter, odd);
                }
            }
        }
    }

    /// Behind a `$`, where the shell puts something else.
    fn replaced(&mut self, command: &mut Command) {
        command.odd();
        if self.take("(") {
            self.inner(')');
        } else if self.take("{") {
            let end = self.rest().find('}');
            self.at = end.map_or(self.line.len(), |end| self.at + end + 1);
        } else if self.take("'") {
            // Here, a quote can stand behind a `\`.
            while let Some(letter) = self.next() {
                match letter {
                    '\'' => return,
                    '\\' => {
                        self.next();
                    }
                    _ => command.push(letter, true),
                }
            }
        } else {
            command.push('$', true);
        }
    }

    /// `$(cat <<'EOF'`, the way agents write a long message. The shell puts the
    /// text there as it is, without the last ends of lines.
    fn message(&mut self) -> Option<&'a str> {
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

    /// `2>&1`, `>> file`, `<<EOF`.
    fn redirect(&mut self, command: &mut Command, sign: char) {
        // The number in front says which output it is.
        let is_number = |word: &mut Word| {
            !word.text.is_empty() && word.text.bytes().all(|byte| byte.is_ascii_digit())
        };
        command.word.take_if(is_number);
        self.end_word(command);
        if self.take("(") {
            self.inner(')');
            return command.odd();
        }
        let is_input = sign == '<';
        command.target = Some(if is_input && self.take("<<") {
            Target::Input
        } else if is_input && self.take("<-") {
            Target::Mark { tabs: true }
        } else if is_input && self.take("<") {
            Target::Mark { tabs: false }
        } else {
            let _ = self.take(">") || self.take("|");
            match self.take("&") {
                true => Target::Stream,
                false if is_input => Target::Input,
                false => Target::File,
            }
        });
    }

    fn end_word(&mut self, command: &mut Command) {
        let Some(word) = command.word.take() else {
            return;
        };
        match command.target.take() {
            None => command.words.push(word),
            Some(Target::Stream) if word.text.bytes().all(|byte| byte.is_ascii_digit()) => {}
            Some(Target::File) if word.text == "/dev/null" => {}
            Some(Target::File | Target::Stream | Target::Input) => self.alone = false,
            Some(Target::Mark { tabs }) => {
                command.text = Some(self.texts.len());
                self.marks.push(Mark {
                    word: word.text,
                    literal: word.quoted,
                    tabs,
                    text: self.texts.len(),
                });
                self.texts.push(None);
            }
        }
    }

    /// Goes behind the texts that were announced on the line before.
    fn skip_texts(&mut self) {
        for mark in std::mem::take(&mut self.marks) {
            let found = up_to(self.rest(), &mark.word, mark.tabs);
            // Without the mark, it goes on to the end.
            let (text, rest) = found.unwrap_or((self.rest(), ""));
            self.at = self.line.len() - rest.len();
            // In such a text, the shell runs what stands in `$(…)`.
            let is_known = mark.literal || !has_signs(text);
            self.alone &= is_known;
            if is_known && found.is_some() && !mark.tabs {
                self.texts[mark.text] = Some(text.to_owned());
            }
        }
    }

    fn end(&mut self, command: &mut Command) {
        self.end_word(command);
        let Command { words, text, .. } = std::mem::take(command);
        let mut words = &words[..];
        let mut certain = true;
        while let Some((first, rest)) = words.split_first() {
            let name = name_of(&first.text);
            if is_assignment(&first.text) {
                certain &= !first.odd && QUIET.contains(&&first.text[..]);
                self.alone &= certain;
                words = rest;
            } else if RESERVED.contains(&name) {
                (self.certain, self.alone) = (false, false);
                words = rest;
            } else if name == "git" {
                self.alone &= first.text == "git";
                let certain = certain && self.certain && words.iter().all(|word| !word.odd);
                let command = InLine {
                    args: rest.iter().map(|word| word.text.clone()).collect(),
                    input: None,
                    folders: self.folders.clone(),
                    certain,
                };
                return self.commands.push((command, text));
            } else if STARTERS.contains(&name) {
                (certain, self.alone) = (false, false);
                let runs = |word: &Word| {
                    let name = name_of(&word.text);
                    name == "git" || SHELLS.contains(&name)
                };
                let start = rest.iter().position(runs);
                words = &rest[start.unwrap_or(rest.len())..];
            } else if name == "cd" {
                return match rest {
                    [folder] if !folder.odd && !folder.text.starts_with('-') => {
                        self.folders.push(folder.text.clone());
                    }
                    _ => self.certain = false,
                };
            } else {
                self.alone = false;
                if SHELLS.contains(&name) {
                    // `-c`, or together with others, such as `-lc`.
                    let gets_line = |word: &Word| {
                        let letters = word.text.strip_prefix('-');
                        letters.is_some_and(|all| !all.starts_with('-') && all.ends_with('c'))
                    };
                    let at = rest.iter().position(gets_line);
                    if let Some(line) = at.and_then(|at| rest.get(at + 1)) {
                        self.deeper(&line.text, certain && !line.odd);
                    }
                } else if name == "eval" {
                    let words: Vec<&str> = rest.iter().map(|word| &word.text[..]).collect();
                    self.deeper(&words.join(" "), false);
                }
                return;
            }
        }
    }

    /// Another line inside of this one.
    fn deeper(&mut self, line: &str, certain: bool) {
        if self.depth == 0 {
            return;
        }
        let certain = certain && self.certain;
        for mut command in read(line, self.depth - 1).commands {
            command.certain &= certain;
            command.folders.splice(0..0, self.folders.iter().cloned());
            // Its input is known already, or it is not.
            let text = command.input.take().map(|input| {
                self.texts.push(Some(input));
                self.texts.len() - 1
            });
            self.commands.push((command, text));
        }
    }
}
