//! What the user fills in, and where it goes.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use super::packed::{self, Field};
use super::program::{line, shown_line};
use super::text::{is_plain, plain};
use super::{Input, Refusal, Way, address, names};

const LONGEST_ANSWER: usize = 8_000;
const LONGEST_HINT: usize = 300;
const MOST_CHOICES: usize = 40;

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

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Line(String),
    Url(String),
}

/// Ready to be kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filled {
    pub place: Place,
    /// Lines such as `NAME=value` for a program. For an address see `pack`.
    pub secret: String,
    /// Names of the headers in `secret`. Empty for a token alone.
    pub headers: Vec<String>,
    /// What can be filled in anew later.
    pub fields: Vec<Field>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wrong {
    /// The names of the settings.
    Missing(Vec<String>),
    /// The name of one.
    Invalid(String),
}

pub type Answers = BTreeMap<String, String>;

/// Collects the settings while the parts of a command are read.
#[derive(Default)]
pub(super) struct Form {
    pub settings: Vec<Setting>,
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
        let mut choices: Vec<String> = input.choices.iter().take(MOST_CHOICES).cloned().collect();
        if choices.is_empty() && input.switch {
            choices = vec!["true".to_owned(), "false".to_owned()];
        }
        choices.retain(|choice| is_plain(choice) && !choice.is_empty());
        let fits =
            is_plain(&input.default) && (choices.is_empty() || choices.contains(&input.default));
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
        if needed.count() > super::MOST_SETTINGS {
            return Err(Refusal::Arguments);
        }
        self.settings.truncate(super::MOST_SETTINGS);
        Ok(self.settings)
    }
}

/// `Bearer {token}` is `Bearer ` and the name `token`.
fn pieces(value: &str) -> Vec<(&str, bool)> {
    let mut found = Vec::new();
    let mut rest = value;
    let mut from = 0;
    while let Some(open) = rest[from..].find('{').map(|at| from + at) {
        let end = rest[open..].find('}').map(|at| open + at);
        match end {
            Some(end) if names::is_blank(&rest[open + 1..end]) => {
                found.push((&rest[..open], false));
                found.push((&rest[open + 1..end], true));
                rest = &rest[end + 1..];
                from = 0;
            }
            _ => from = open + 1,
        }
    }
    found.push((rest, false));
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

/// With names in braces where something is not filled in yet.
pub(super) fn shown(text: &Text, settings: &[Setting], answers: &Answers) -> String {
    let piece = |piece: &Piece| match piece {
        Piece::Fixed(text) => text.clone(),
        Piece::Asked(id) => answers.get(id).cloned().unwrap_or_else(|| {
            let setting = settings.iter().find(|setting| setting.id == *id);
            format!("{{{}}}", setting.map_or(id.as_str(), |it| it.name.as_str()))
        }),
    };
    text.iter().map(piece).collect()
}

/// `None` as long as an answer is missing.
fn filled(text: &Text, answers: &Answers) -> Option<String> {
    let piece = |piece: &Piece| match piece {
        Piece::Fixed(text) => Some(text.clone()),
        Piece::Asked(id) => answers.get(id).cloned(),
    };
    text.iter().map(piece).collect()
}

impl Way {
    /// Puts the answers in their places. The keys of `answers` are the ids of
    /// the settings; what is empty counts as not answered.
    pub fn fill(&self, answers: &Answers) -> Result<Filled, Wrong> {
        let answers = checked(self.settings(), answers)?;
        let odd = || Wrong::Invalid(String::new());
        let fields = self.fields();
        match self {
            Way::Program {
                parts, variables, ..
            } => {
                let words = parts
                    .iter()
                    .filter(|part| part.needs.iter().all(|id| answers.contains_key(id)))
                    .flat_map(|part| part.words.iter().filter_map(|word| filled(word, &answers)));
                Ok(Filled {
                    place: Place::Line(line(&words.collect::<Vec<_>>()).ok_or_else(odd)?),
                    secret: packed::lines(&pairs(variables, &answers)),
                    headers: Vec::new(),
                    fields,
                })
            }
            Way::Address {
                address, headers, ..
            } => {
                let url = filled(address, &answers).filter(|url| address::is_fine(url));
                let (secret, headers) = packed::pack(&pairs(headers, &answers));
                Ok(Filled {
                    place: Place::Url(url.ok_or_else(odd)?),
                    secret,
                    headers,
                    fields,
                })
            }
        }
    }

    /// The command or address with these answers. What is missing stands in
    /// braces, or not at all if it is optional. `None` if it cannot be written
    /// on one line.
    pub fn preview(&self, answers: &Answers) -> Option<String> {
        match self {
            Way::Program {
                parts, settings, ..
            } => shown_line(parts, settings, answers),
            Way::Address {
                address, settings, ..
            } => Some(shown(address, settings, answers)),
        }
    }

    /// What the user can still change later: variables or headers.
    fn fields(&self) -> Vec<Field> {
        let texts = self.texts().iter();
        texts.filter_map(|(name, text)| field(name, text)).collect()
    }

    /// Finds the answers again in what was kept, for a newer version of the
    /// same entry. What does not fit any more is asked again.
    pub fn recover(&self, kept: &[(String, String)]) -> Answers {
        let found = self.texts().iter().filter_map(|(name, text)| {
            let (_, value) = kept.iter().find(|(known, _)| known == name)?;
            let Field { before, after, .. } = field(name, text)?;
            let answer = value.strip_prefix(&before)?.strip_suffix(&after)?;
            let id = asked(text).first().map(|id| (*id).to_owned())?;
            let setting = self.settings().iter().find(|setting| setting.id == id)?;
            setting.takes(answer).then(|| (id, answer.to_owned()))
        });
        found.collect()
    }

    fn texts(&self) -> &[(String, Text)] {
        match self {
            Way::Program { variables, .. } => variables,
            Way::Address { headers, .. } => headers,
        }
    }
}

/// `None` where nothing is asked, or more than one thing.
fn field(name: &str, text: &Text) -> Option<Field> {
    let at = text
        .iter()
        .position(|piece| matches!(piece, Piece::Asked(_)))?;
    if asked(text).len() > 1 {
        return None;
    }
    let fixed = |pieces: &[Piece]| shown(&pieces.to_vec(), &[], &Answers::new());
    Some(Field {
        name: name.to_owned(),
        before: fixed(&text[..at]),
        after: fixed(&text[at + 1..]),
    })
}

/// Only the ones with an answer.
fn pairs(texts: &[(String, Text)], answers: &Answers) -> Vec<(String, String)> {
    let pair = |(name, text): &(String, Text)| Some((name.clone(), filled(text, answers)?));
    texts.iter().filter_map(pair).collect()
}

fn checked(settings: &[Setting], answers: &Answers) -> Result<Answers, Wrong> {
    let known: HashSet<&str> = settings.iter().map(|setting| setting.id.as_str()).collect();
    if let Some(strange) = answers.keys().find(|id| !known.contains(id.as_str())) {
        return Err(Wrong::Invalid(plain(strange, 80).0));
    }
    let (mut fine, mut missing) = (Answers::new(), Vec::new());
    for setting in settings {
        let answer = answers.get(&setting.id).map_or("", |answer| answer.trim());
        if answer.is_empty() {
            if setting.required {
                missing.push(setting.name.clone());
            }
            continue;
        }
        if !setting.takes(answer) {
            return Err(Wrong::Invalid(setting.name.clone()));
        }
        fine.insert(setting.id.clone(), answer.to_owned());
    }
    match missing.is_empty() {
        true => Ok(fine),
        false => Err(Wrong::Missing(missing)),
    }
}
