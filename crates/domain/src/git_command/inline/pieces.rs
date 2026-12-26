//! One command while it is read.

#[derive(Debug, Default)]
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
    /// Number of the text it reads.
    pub text: Option<usize>,
}

#[derive(Clone, Copy)]
pub(super) enum Target {
    File,
    /// `2>&1`
    Stream,
    Input,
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

    /// Something stands here that only the shell knows.
    pub fn odd(&mut self) {
        self.word().odd = true;
    }
}
