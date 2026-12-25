//! Which conversation is meant by a name that only the program of the agent
//! knows. A message stands in the records of both sides, so each side tells who
//! the other one is.

use std::collections::{BTreeMap, BTreeSet};

use super::links::{beginning, squeezed};

/// A message between two conversations, as one side recorded it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Letter {
    /// Whose record it is.
    pub actor: String,
    /// What the program calls the other side.
    pub other: String,
    pub text: String,
}

/// The conversations behind the names, as far as they are clear.
pub fn names(sent: &[Letter], received: &[Letter]) -> BTreeMap<String, String> {
    let texts: Vec<String> = received.iter().map(|one| squeezed(&one.text)).collect();
    let mut meant: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for letter in sent {
        let Some(wanted) = beginning(&letter.text) else {
            continue;
        };
        let fits = received
            .iter()
            .zip(&texts)
            .filter(|(one, text)| one.actor != letter.actor && text.starts_with(&wanted));
        let fits: Vec<&Letter> = fits.map(|(one, _)| one).collect();
        // The same words to several say nothing about a single one.
        let sides: BTreeSet<&str> = fits.iter().map(|one| &one.actor[..]).collect();
        if sides.len() != 1 {
            continue;
        }
        for one in fits {
            meant.entry(&letter.other).or_default().insert(&one.actor);
            meant.entry(&one.other).or_default().insert(&letter.actor);
        }
    }
    let clear = meant.into_iter().filter(|(_, actors)| actors.len() == 1);
    clear
        .flat_map(|(name, actors)| {
            let actor = actors.into_iter().next();
            actor.map(|actor| (name.to_owned(), actor.to_owned()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const NEWS: &str = "The export is finished. Please check the three files before you go on.";

    fn letter(actor: &str, other: &str, text: &str) -> Letter {
        Letter {
            actor: actor.to_owned(),
            other: other.to_owned(),
            text: text.to_owned(),
        }
    }

    #[test]
    fn a_message_names_both_sides() {
        let found = names(
            &[letter("lead", "local_b", NEWS)],
            &[letter("helper", "local_a", &NEWS.replace(". ", ".\n"))],
        );
        let found: Vec<_> = found.iter().map(|(a, b)| (&a[..], &b[..])).collect();
        assert_eq!(found, [("local_a", "lead"), ("local_b", "helper")]);
    }

    #[test]
    fn names_nobody_if_it_is_not_clear() {
        let none = |sent: &[Letter], received: &[Letter]| {
            assert!(names(sent, received).is_empty());
        };
        let sent = [letter("lead", "local_b", NEWS)];
        // Two got the same words, nobody got them, or they are too short.
        none(
            &sent,
            &[letter("x", "local_a", NEWS), letter("y", "local_a", NEWS)],
        );
        none(&sent, &[letter("x", "local_a", "Something else")]);
        none(
            &[letter("lead", "local_b", "Go on")],
            &[letter("x", "local_a", "Go on")],
        );
        // One name for two conversations.
        let more = NEWS.replace("three", "four");
        let found = names(
            &[letter("lead", "main", NEWS), letter("lead", "main", &more)],
            &[letter("x", "local_a", NEWS), letter("y", "local_a", &more)],
        );
        assert_eq!(found.keys().collect::<Vec<_>>(), ["local_a"]);
    }
}
