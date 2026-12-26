//! What an entry asks for, and where in a command, an address, a variable or a
//! header the answers go.

use serde::Serialize;

use super::text::{is_plain, is_value, plain};
use super::{Input, Refusal, names};

const LONGEST_ANSWER: usize = 8_000;
const LONGEST_HINT: usize = 300;
const MOST_CHOICES: usize = 40;
/// More than this is no entry that somebody wrote for people.
const MOST_ASKED: usize = 240;

/// A field in the window. The answer comes back under `id`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Setting {
    pub id: String,
    pub name: String,
    pub about: String,
    pub required: bool,
    pub secret: bool,
    /// Empty if there is none.
    pub default: String,
    /// Empty if anything can be entered.
    pub choices: Vec<String>,
}

impl Setting {
    /// Whether this can be an answer, once it is not empty.
    pub fn takes(&self, answer: &str) -> bool {
        let chosen = self.choices.is_empty() || self.choices.iter().any(|it| it == answer);
        chosen && is_plain(answer) && answer.len() <= LONGEST_ANSWER
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Fixed(String),
    /// The answer to the setting with this id.
    Asked(String),
}

pub type Text = Vec<Piece>;

/// Words of a command that belong together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub words: Vec<Text>,
    /// Left out as long as one of these settings has no answer.
    pub needs: Vec<String>,
}

impl Part {
    pub fn fixed(words: &[&str]) -> Self {
        let words = words
            .iter()
            .map(|word| vec![Piece::Fixed((*word).to_owned())]);
        Part {
            words: words.collect(),
            needs: Vec::new(),
        }
    }
}

/// Collects the settings while the parts of a command are read.
#[derive(Default)]
pub(super) struct Form {
    pub settings: Vec<Setting>,
    too_many: bool,
}

impl Form {
    /// The text an input stands for. Names in braces become settings, and so
    /// does an input without a value. `name` is what the setting is called; if
    /// it is empty, the name in the braces is.
    pub fn text(&mut self, place: &str, input: &Input, name: &str) -> Text {
        let Some(value) = &input.value else {
            return vec![self.ask(place, input, name)];
        };
        let pieces = pieces(value);
        let only_one = pieces.iter().filter(|(_, asked)| *asked).count() == 1;
        let mut text = Text::new();
        for (piece, asked) in pieces {
            if !asked {
                text.push(Piece::Fixed(piece.to_owned()));
                continue;
            }
            let described = input
                .variables
                .iter()
                .find(|variable| variable.name == piece);
            let mut own = described.cloned().unwrap_or_default();
            own.required |= input.required;
            own.secret |= input.secret;
            if own.about.is_empty() {
                own.about.clone_from(&input.about);
            }
            let name = if only_one && !name.is_empty() {
                name
            } else {
                piece
            };
            text.push(self.ask(place, &own, name));
        }
        text
    }

    fn ask(&mut self, place: &str, input: &Input, name: &str) -> Piece {
        let name = plain(name, 80).0;
        let id = format!("{place}.{name}");
        if let Some(known) = self.settings.iter_mut().find(|setting| setting.id == id) {
            known.required |= input.required;
            known.secret |= input.secret;
            return Piece::Asked(id);
        }
        if self.settings.len() >= MOST_ASKED {
            self.too_many = true;
            return Piece::Fixed(String::new());
        }
        let mut choices: Vec<String> = input.choices.iter().take(MOST_CHOICES).cloned().collect();
        if choices.is_empty() && input.switch {
            choices = vec!["true".to_owned(), "false".to_owned()];
        }
        choices.retain(|choice| is_value(choice) && !choice.is_empty());
        let fits =
            is_value(&input.default) && (choices.is_empty() || choices.contains(&input.default));
        self.settings.push(Setting {
            id: id.clone(),
            name,
            about: plain(&input.about, LONGEST_HINT).0,
            required: input.required,
            secret: input.secret,
            // A default for something secret is an example, and no secret.
            default: if fits && !input.secret {
                input.default.trim().to_owned()
            } else {
                String::new()
            },
            choices,
        });
        Piece::Asked(id)
    }

    pub fn is_secret(&self, text: &Text) -> bool {
        self.any(text, |setting| setting.secret)
    }

    pub fn is_required(&self, text: &Text) -> bool {
        self.any(text, |setting| setting.required)
    }

    fn any(&self, text: &Text, fits: impl Fn(&Setting) -> bool) -> bool {
        let ids = asked(text);
        self.settings
            .iter()
            .any(|setting| ids.contains(&setting.id.as_str()) && fits(setting))
    }

    /// What has to be filled in comes first.
    pub fn done(mut self) -> Result<Vec<Setting>, Refusal> {
        self.settings.sort_by_key(|setting| !setting.required);
        let needed = self.settings.iter().filter(|setting| setting.required);
        if self.too_many || needed.count() > super::MOST_SETTINGS {
            return Err(Refusal::Arguments);
        }
        self.settings.truncate(super::MOST_SETTINGS);
        Ok(self.settings)
    }
}

/// `Bearer {token}` is `Bearer ` and the name `token`. A name never contains a
/// brace, so every letter is looked at only once.
fn pieces(value: &str) -> Vec<(&str, bool)> {
    let mut found = Vec::new();
    // Where the text begins that is not in `found` yet, and the last `{`.
    let (mut from, mut open) = (0, None);
    for (at, brace) in value.match_indices(['{', '}']) {
        let name = open.map(|open: usize| (open, &value[open + 1..at]));
        match name {
            _ if brace == "{" => open = Some(at),
            Some((start, name)) if names::is_blank(name) => {
                found.push((&value[from..start], false));
                found.push((name, true));
                (from, open) = (at + 1, None);
            }
            _ => open = None,
        }
    }
    found.push((&value[from..], false));
    found.retain(|(piece, asked)| *asked || !piece.is_empty());
    found
}

pub(super) fn asked(text: &Text) -> Vec<&str> {
    let ids = text.iter().filter_map(|piece| match piece {
        Piece::Asked(id) => Some(id.as_str()),
        Piece::Fixed(_) => None,
    });
    ids.collect()
}
