//! Puts what the user fills in into its places.

use std::collections::{BTreeMap, HashSet};

use serde::Serialize;

use super::form::{Piece, Setting, Text, asked};
use super::packed::{self, Field};
use super::program::line;
use super::text::plain;
use super::{Way, address};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    Line(String),
    Url(String),
}

impl Place {
    pub fn text(&self) -> &str {
        match self {
            Place::Line(text) | Place::Url(text) => text,
        }
    }
}

/// Variables or headers whose value comes from the entry, so that everybody may
/// read it. By their names.
pub type Clear = BTreeMap<String, String>;

/// What would run or be contacted, as people see it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    /// The whole command or address. What is still missing stands in braces.
    pub place: String,
    /// Every variable as `NAME=value`, or every header as `Name: value`. What
    /// somebody typed is covered.
    pub with: Vec<String>,
}

impl Shown {
    pub fn of(place: &Place, pairs: &[(String, String)], clear: &Clear) -> Self {
        let between = match place {
            Place::Line(_) => "=",
            Place::Url(_) => ": ",
        };
        let one = |(name, value): &(String, String)| {
            let open = clear.get(name).is_some_and(|known| known == value);
            let value = if open { value.as_str() } else { "•••" };
            format!("{name}{between}{value}")
        };
        Shown {
            place: place.text().to_owned(),
            with: pairs.iter().map(one).collect(),
        }
    }
}

/// Ready to be kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filled {
    pub place: Place,
    /// The same, for whoever has agreed to it.
    pub shown: Shown,
    pub clear: Clear,
    /// Lines such as `NAME=value` for a program. For an address see `pack`.
    pub secret: String,
    /// Names of the headers in `secret`. Empty for a token alone.
    pub headers: Vec<String>,
    /// What can be filled in anew later.
    pub fields: Vec<Field>,
    /// The answers that count, defaults included. An empty one means that
    /// something was left out on purpose.
    pub answers: Answers,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Wrong {
    /// The names of the settings.
    Missing(Vec<String>),
    /// The name of one.
    Invalid(String),
}

pub type Answers = BTreeMap<String, String>;

/// The text with the answers in it. What is needed and missing stands in
/// braces. `None` if something optional is missing: then all of it is left out.
fn written(text: &Text, settings: &[Setting], answers: &Answers) -> Option<String> {
    let piece = |piece: &Piece| match piece {
        Piece::Fixed(text) => Some(text.clone()),
        Piece::Asked(id) => answers.get(id).cloned().or_else(|| {
            let mut settings = settings.iter();
            let setting = settings.find(|setting| setting.id == *id && setting.required)?;
            Some(format!("{{{}}}", setting.name))
        }),
    };
    text.iter().map(piece).collect()
}

/// A way with answers in it. What people see and what is kept both come from
/// here, so that they cannot differ.
struct Built {
    place: Place,
    pairs: Vec<(String, String)>,
    clear: Clear,
}

impl Built {
    fn shown(&self) -> Shown {
        Shown::of(&self.place, &self.pairs, &self.clear)
    }
}

impl Way {
    /// Puts the answers in their places. The keys of `answers` are the ids of
    /// the settings. Without an answer the default counts, and an empty answer
    /// means that there is none.
    pub fn fill(&self, answers: &Answers) -> Result<Filled, Wrong> {
        let (answers, missing) = checked(self.settings(), answers)?;
        if !missing.is_empty() {
            return Err(Wrong::Missing(missing));
        }
        let built = self.built(&answers)?;
        let shown = built.shown();
        let (secret, headers) = match self {
            Way::Program { .. } => (packed::lines(&built.pairs), Vec::new()),
            Way::Address { .. } => packed::pack(&built.pairs),
        };
        let all = self.settings().iter().map(|setting| {
            let answer = answers.get(&setting.id).cloned();
            (setting.id.clone(), answer.unwrap_or_default())
        });
        Ok(Filled {
            place: built.place,
            shown,
            clear: built.clear,
            secret,
            headers,
            fields: self.fields(),
            answers: all.collect(),
        })
    }

    /// What `fill` would keep. Something may still be missing.
    pub fn shown(&self, answers: &Answers) -> Result<Shown, Wrong> {
        let (answers, _) = checked(self.settings(), answers)?;
        Ok(self.built(&answers)?.shown())
    }

    fn built(&self, answers: &Answers) -> Result<Built, Wrong> {
        let settings = self.settings();
        let write = |text: &Text| written(text, settings, answers);
        let place = match self {
            Way::Program { parts, .. } => {
                let sure = |id: &String| {
                    let needed = |setting: &Setting| setting.id == *id && setting.required;
                    answers.contains_key(id) || settings.iter().any(needed)
                };
                let known = parts.iter().filter(|part| part.needs.iter().all(sure));
                let words = known.flat_map(|part| part.words.iter().filter_map(write));
                line(&words.collect::<Vec<_>>()).map(Place::Line)
            }
            Way::Address { address, .. } => {
                let complete = asked(address).iter().all(|id| answers.contains_key(*id));
                let url = write(address).filter(|url| !complete || address::is_fine(url));
                url.map(Place::Url)
            }
        };
        let (mut pairs, mut clear) = (Vec::new(), Clear::new());
        for (name, text) in self.texts() {
            let Some(value) = write(text) else { continue };
            let value = match self {
                Way::Program { .. } => value,
                Way::Address { .. } => packed::credential(name, &value),
            };
            if asked(text)
                .iter()
                .all(|id| is_public(id, settings, answers))
            {
                clear.insert(name.clone(), value.clone());
            }
            pairs.push((name.clone(), value));
        }
        Ok(Built {
            place: place.ok_or_else(|| Wrong::Invalid(String::new()))?,
            pairs,
            clear,
        })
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
    let fixed = |pieces: &[Piece]| {
        let texts = pieces.iter().map(|piece| match piece {
            Piece::Fixed(text) => text.as_str(),
            Piece::Asked(_) => "",
        });
        texts.collect::<String>()
    };
    Some(Field {
        name: name.to_owned(),
        before: fixed(&text[..at]),
        after: fixed(&text[at + 1..]),
    })
}

/// Whether the answer is one that the entry itself names, or still missing.
/// Everything else was typed, and may be a key that the entry does not call one.
fn is_public(id: &str, settings: &[Setting], answers: &Answers) -> bool {
    let setting = settings.iter().find(|setting| setting.id == id);
    match (answers.get(id), setting) {
        (None, _) => true,
        (Some(answer), Some(setting)) => {
            !setting.secret && (*answer == setting.default || setting.choices.contains(answer))
        }
        (Some(_), None) => false,
    }
}

/// The answers that count, and the names of what is needed and missing.
fn checked(settings: &[Setting], answers: &Answers) -> Result<(Answers, Vec<String>), Wrong> {
    let known: HashSet<&str> = settings.iter().map(|setting| setting.id.as_str()).collect();
    if let Some(strange) = answers.keys().find(|id| !known.contains(id.as_str())) {
        return Err(Wrong::Invalid(plain(strange, 80).0));
    }
    let (mut fine, mut missing) = (Answers::new(), Vec::new());
    for setting in settings {
        let answer = answers.get(&setting.id).unwrap_or(&setting.default).trim();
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
    Ok((fine, missing))
}
