//! One command while it is read.

use super::InLine;

#[derive(Debug, Default, Clone)]
pub(super) struct Word {
    pub text: String,
    /// Something in it means something else to the shell than itself.
    pub odd: bool,
    pub quoted: bool,
}

#[derive(Default)]
pub(super) struct Command {
    pub words: Vec<Word>,
    pub word: Option<Word>,
    /// What the next word is, if it is none of the command.
    pub target: Option<Target>,
    pub input: Input,
}

/// What a command reads, as far as the line says it.
#[derive(Default, Clone)]
pub(super) struct Input {
    /// Number of the text it reads.
    pub text: Option<usize>,
    /// The word after `<<<`.
    pub said: Option<Word>,
}

#[derive(Clone, Copy)]
pub(super) enum Target {
    File,
    /// `2>&1`
    Stream,
    Input,
    /// `<<<`
    Word,
    /// The mark after `<<`, or `<<-`, where the text can stand behind tabs.
    Mark {
        tabs: bool,
    },
}

pub(super) struct Mark {
    pub word: String,
    /// Nothing in the text means anything to the shell.
    pub literal: bool,
    pub tabs: bool,
    pub text: usize,
    /// Another shell reads the text as its line.
    pub runs: Option<Around>,
}

/// What a command finds around it.
#[derive(Debug, Clone, Default)]
pub(super) struct Around {
    pub place: Place,
    /// It runs, unless something before it has failed.
    pub certain: bool,
}

/// Where the next command runs.
#[derive(Debug, Clone, Default)]
pub(super) struct Place {
    /// Every `cd` so far, one after the other.
    pub folders: Vec<String>,
    /// Only the shell knows.
    pub lost: bool,
}

impl Place {
    /// Goes on from here. Whatever was before does not matter behind a whole path.
    pub fn enter(&mut self, folder: &str) {
        if is_whole(folder) {
            *self = Place::default();
        }
        self.folders.push(folder.to_owned());
    }

    /// The place of a command that was found in a line inside of this one.
    pub fn around(&self, command: &mut InLine) {
        if !command.folders.first().is_some_and(|first| is_whole(first)) {
            command.folders.splice(0..0, self.folders.iter().cloned());
            command.lost |= self.lost;
        }
    }
}

/// A path that begins at the top.
pub(super) fn is_whole(folder: &str) -> bool {
    let mut letters = folder.chars();
    let (first, second) = (letters.next(), letters.next());
    matches!(first, Some('/' | '\\'))
        || (first.is_some_and(|c| c.is_ascii_alphabetic()) && second == Some(':'))
}

impl Command {
    pub fn word(&mut self) -> &mut Word {
        self.word.get_or_insert_default()
    }

    pub fn push(&mut self, letter: char, odd: bool) {
        let word = self.word();
        word.text.push(letter);
        word.odd |= odd;
    }

    /// Something stands here that only the shell knows. Whoever reads the word as
    /// a line of its own has to see that, too.
    pub fn odd(&mut self, shown: &str) {
        let word = self.word();
        word.text.push_str(shown);
        word.odd = true;
    }
}
