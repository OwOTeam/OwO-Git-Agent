//! Goes through a line once, letter by letter, the way a shell does. What a
//! command means is in `runs.rs`.

use super::launches::Launches;
use super::pieces::{Command, Mark, Place, Target};
use super::words::{has_signs, is_plain, names_git, up_to};
use super::{Found, InLine, Shell};

/// Brackets inside of brackets. Nobody writes more, and each needs memory.
const DEEPEST: usize = 40;

/// How a line is read, also one inside of another.
#[derive(Clone, Copy)]
pub(super) struct Manner<'a> {
    pub shell: Shell,
    /// Record launches and apply the stricter rule for finishing with Git.
    pub reserve: bool,
    /// What `~` stands for, if that is known.
    pub home: Option<&'a str>,
}

pub(super) struct Reader<'a> {
    pub(super) line: &'a str,
    pub(super) at: usize,
    pub(super) manner: Manner<'a>,
    pub(super) depth: usize,
    level: usize,
    pub(super) commands: Vec<(InLine, Option<usize>)>,
    pub(super) launches: Launches,
    pub(super) place: Place,
    /// Where `popd` goes back to.
    pub(super) places: Vec<Place>,
    /// Whether the next command runs does not depend on anything.
    pub(super) certain: bool,
    pub(super) alone: bool,
    /// Texts that begin on the next line.
    pub(super) marks: Vec<Mark>,
    pub(super) texts: Vec<Option<String>>,
    /// From here on, the shell reads something else than what was read here.
    unread: Option<usize>,
    /// Where the row of commands begins that are connected by `|`.
    pub(super) row: usize,
    /// Between `((` and `))`, where `<<` only counts.
    counts: bool,
}

impl<'a> Reader<'a> {
    pub fn new(line: &'a str, manner: Manner<'a>, depth: usize) -> Self {
        Reader {
            line,
            at: 0,
            manner,
            depth,
            level: 0,
            commands: Vec::new(),
            launches: Launches::default(),
            place: Place::default(),
            places: Vec::new(),
            certain: true,
            alone: true,
            marks: Vec::new(),
            texts: Vec::new(),
            unread: None,
            row: 0,
            counts: false,
        }
    }

    pub fn found(mut self) -> Found {
        if let Some(from) = self.unread {
            self.launches.other = true;
            self.alone = false;
            if names_git(&self.line[from..]) {
                self.add_unread();
            }
        }
        let texts = self.texts;
        let commands = self.commands.into_iter().map(|(command, text)| InLine {
            input: text.and_then(|text| texts.get(text).cloned().flatten()),
            ..command
        });
        Found {
            launches: self.launches,
            commands: commands.collect(),
            alone: self.alone,
        }
    }

    /// Something with Git is there, but nobody can say what.
    pub(super) fn add_unread(&mut self) {
        self.alone = false;
        self.commands.push((InLine::unread(), None));
    }

    /// The end of something is missing, so it was no beginning either.
    pub(super) fn lose(&mut self, from: usize) {
        self.unread = Some(self.unread.map_or(from, |other| other.min(from)));
    }

    /// Goes one step further in, unless that is too deep.
    pub(super) fn deep(&mut self, read: impl FnOnce(&mut Self)) {
        if self.level == DEEPEST {
            self.lose(self.at);
            self.at = self.line.len();
            self.certain = false;
            return;
        }
        self.level += 1;
        read(self);
        self.level -= 1;
    }

    pub(super) fn rest(&self) -> &'a str {
        &self.line[self.at..]
    }

    pub(super) fn next(&mut self) -> Option<char> {
        let letter = self.rest().chars().next()?;
        self.at += letter.len_utf8();
        Some(letter)
    }

    pub(super) fn take(&mut self, words: &str) -> bool {
        let is_there = self.rest().starts_with(words);
        self.at += if is_there { words.len() } else { 0 };
        is_there
    }

    pub(super) fn is_power(&self) -> bool {
        self.manner.shell == Shell::PowerShell
    }

    /// Reads up to `end`, and over it.
    pub fn commands(&mut self, end: Option<char>) {
        let start = self.at;
        let mut is_whole = end.is_none();
        let mut command = Command::default();
        while let Some(letter) = self.next() {
            if Some(letter) == end {
                is_whole = true;
                break;
            }
            match letter {
                _ if self.is_power() && self.other_rules(letter, &mut command) => {}
                ' ' | '\t' => self.end_word(&mut command),
                '\n' => {
                    self.end_row(&mut command);
                    self.skip_texts();
                    self.row = self.at;
                }
                ';' => self.end_row(&mut command),
                '&' if self.take("&") => self.end_row(&mut command),
                // `&>` sends the output somewhere, and ends nothing.
                '&' if self.rest().starts_with('>') => self.end_word(&mut command),
                '|' if self.take("|") => {
                    self.end_row(&mut command);
                    self.certain = false;
                }
                '&' => {
                    self.end_row(&mut command);
                    self.alone = false;
                }
                '|' => {
                    self.end(&mut command);
                    self.alone = false;
                }
                '(' => {
                    let counts = self.counts || self.rest().starts_with('(');
                    self.end(&mut command);
                    self.inner(')', counts);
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
                '<' | '>' if self.counts => command.push(letter, true),
                '<' | '>' => self.redirect(&mut command, letter),
                '\\' => match self.next() {
                    // It only joins two lines.
                    Some('\n') => {}
                    Some(letter) => {
                        command.push(letter, letter.is_control());
                        command.word().quoted = true;
                    }
                    None => command.odd(""),
                },
                '\'' => self.literal(&mut command),
                '"' => self.quoted(&mut command),
                '$' => self.replaced(&mut command, false),
                '`' => {
                    self.inner('`', false);
                    command.odd("$()");
                }
                other => self.plain(other, &mut command),
            }
        }
        self.end(&mut command);
        if !is_whole {
            self.lose(start);
        }
    }

    fn plain(&mut self, letter: char, command: &mut Command) {
        let ends = |c: char| c.is_whitespace() || "/;&|()<>".contains(c);
        if letter == '~'
            && command.word.is_none()
            && let Some(home) = self.manner.home
            && (self.rest().is_empty() || self.rest().starts_with(ends))
        {
            command.word().text.push_str(home);
            return;
        }
        let before = command.word.as_ref().map(|word| &word.text[..]);
        let odd = !is_plain(letter, before);
        command.push(letter, odd);
    }

    /// Commands in brackets. A `cd` in there does not count outside.
    pub(super) fn inner(&mut self, end: char, counts: bool) {
        self.alone = false;
        let before = (self.place.clone(), self.places.clone());
        let (certain, row) = (self.certain, self.row);
        let outer = std::mem::replace(&mut self.counts, counts);
        self.row = self.at;
        self.deep(|own| {
            own.commands(Some(end));
            own.certain = certain;
        });
        (self.place, self.places) = before;
        (self.row, self.counts) = (row, outer);
    }

    /// `2>&1`, `>> file`, `<<EOF`.
    fn redirect(&mut self, command: &mut Command, sign: char) {
        // A number in front says which output it is, unless it has quotes. For zsh,
        // more than one digit is a word, and for bash it is not.
        if let Some(word) = &mut command.word
            && !word.quoted
            && !word.odd
            && is_number(&word.text)
        {
            match word.text.len() {
                1 => command.word = None,
                _ => word.odd = true,
            }
        }
        self.end_word(command);
        if self.take("(") {
            self.inner(')', false);
            return command.odd("");
        }
        let is_input = sign == '<';
        command.target = Some(if is_input && self.take("<<") {
            Target::Word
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
        // A literal here-document can be the commit message itself.
        if self.manner.reserve && !matches!(command.target, Some(Target::Mark { .. })) {
            self.alone = false;
        }
    }

    fn end_word(&mut self, command: &mut Command) {
        let Some(word) = command.word.take() else {
            return;
        };
        match command.target.take() {
            None => command.words.push(word),
            // What the shell puts behind it can be the rest of the name of a file.
            Some(Target::Stream) if !word.odd && is_number(&word.text) => {}
            Some(Target::File) if !word.odd && word.text == "/dev/null" => {}
            Some(Target::File | Target::Stream | Target::Input) => self.alone = false,
            Some(Target::Word) => {
                self.alone = false;
                command.input.said = Some(word);
            }
            Some(Target::Mark { tabs }) => {
                command.input.text = Some(self.texts.len());
                self.marks.push(Mark {
                    word: word.text,
                    literal: word.quoted,
                    tabs,
                    text: self.texts.len(),
                    runs: None,
                });
                self.texts.push(None);
            }
        }
    }

    /// Goes behind the texts that were announced on the line before.
    fn skip_texts(&mut self) {
        for mark in std::mem::take(&mut self.marks) {
            let found = up_to(self.rest(), &mark.word, mark.tabs);
            if found.is_none() {
                self.lose(self.at);
            }
            // Without the mark, it goes on to the end.
            let (text, rest) = found.unwrap_or((self.rest(), ""));
            self.at = self.line.len() - rest.len();
            // In such a text, the shell runs what stands in `$(…)`.
            let is_known = mark.literal || !has_signs(text);
            self.alone &= is_known;
            if let Some(mut around) = mark.runs {
                around.certain &= is_known && !mark.tabs;
                self.deeper(text, self.manner.shell, &around);
            } else if !is_known {
                self.put_in(text);
            }
            if is_known && found.is_some() && !mark.tabs {
                self.texts[mark.text] = Some(text.to_owned());
            }
        }
    }

    /// Ends the command, and with it everything that hands something on to it.
    pub(super) fn end_row(&mut self, command: &mut Command) {
        self.end(command);
        self.row = self.at;
    }

    fn end(&mut self, command: &mut Command) {
        self.end_word(command);
        let Command { words, input, .. } = std::mem::take(command);
        self.run(&words, &input, self.here(true, false));
    }
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}
