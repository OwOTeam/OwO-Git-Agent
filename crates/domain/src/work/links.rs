//! Who comes from whom, as far as the records say so.

use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

/// So much of the instructions is compared.
const COMPARED: usize = 300;
/// "Go on" says nothing about who said it.
const LEAST: usize = 40;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Parent {
    pub actor: String,
    pub how: How,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum How {
    /// The record of the helper names the conversation that started it.
    Helper,
    /// Both records hold the same instructions.
    Instructions,
    /// Both hold the same answers.
    Copy,
}

/// A conversation told its program to start another one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dispatch {
    /// Of the call. Records can hold a call twice.
    pub id: String,
    pub actor: String,
    pub at: String,
    pub instructions: String,
}

/// How a conversation begins.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opening {
    pub actor: String,
    pub at: String,
    pub text: String,
}

/// The call that started a conversation, and whose it was.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Start {
    pub call: String,
    pub actor: String,
}

/// How conversations were started by others, by child. The instructions stand
/// in both records, mostly with words of the program around them. If they fit
/// several, nobody is named: a wrong line is worse than none.
pub fn dispatched(calls: &[Dispatch], openings: &[Opening]) -> BTreeMap<String, Start> {
    let calls: BTreeMap<&str, &Dispatch> = calls.iter().map(|call| (&call.id[..], call)).collect();
    let texts: Vec<String> = openings.iter().map(|one| squeezed(&one.text)).collect();
    let mut found: BTreeMap<&str, Vec<&Dispatch>> = BTreeMap::new();
    for call in calls.into_values() {
        let Some(wanted) = beginning(&call.instructions) else {
            continue;
        };
        let fits = |(one, text): &(&Opening, &String)| {
            one.actor != call.actor && one.at >= call.at && text.contains(&wanted)
        };
        let mut children: Vec<&str> = openings
            .iter()
            .zip(&texts)
            .filter(fits)
            .map(|(one, _)| &one.actor[..])
            .collect();
        // A conversation that was moved has two files.
        children.sort_unstable();
        children.dedup();
        if let [child] = children[..] {
            found.entry(child).or_default().push(call);
        }
    }
    let only = found.into_iter().filter_map(|(child, calls)| {
        // The same one may have tried it twice.
        let last = calls.iter().max_by_key(|call| &call.at)?;
        let same = calls.iter().all(|call| call.actor == last.actor);
        let start = Start {
            call: last.id.clone(),
            actor: last.actor.clone(),
        };
        same.then(|| (child.to_owned(), start))
    });
    only.collect()
}

/// The part of a text that is looked for in others. `None` if it is too short
/// to say anything.
pub(super) fn beginning(text: &str) -> Option<String> {
    let start: String = squeezed(text).chars().take(COMPARED).collect();
    (start.chars().count() >= LEAST).then_some(start)
}

pub(super) fn squeezed(text: &str) -> String {
    text.chars().filter(|c| !c.is_whitespace()).collect()
}

/// A conversation with everything the agent said in it, as in
/// [`crate::board::trash::Course`].
#[derive(Debug, Clone)]
pub struct Said<'a> {
    pub actor: &'a str,
    pub active_at: &'a str,
    pub answers: &'a BTreeSet<String>,
}

/// What newer conversations were copied from: of the older ones the one that
/// shares the most answers.
pub fn copied(talks: &[Said]) -> BTreeMap<String, Parent> {
    let mut talks: Vec<&Said> = talks.iter().collect();
    talks.sort_by_key(|talk| (talk.active_at, talk.actor));
    let mut holders: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    let mut found = BTreeMap::new();
    for (index, talk) in talks.iter().enumerate() {
        let mut shared: BTreeMap<usize, usize> = BTreeMap::new();
        for answer in talk.answers {
            let known = holders.entry(answer).or_default();
            for other in known.iter() {
                *shared.entry(*other).or_default() += 1;
            }
            known.push(index);
        }
        shared.retain(|other, _| talks[*other].actor != talk.actor);
        // Of two that share as much, the newer one is closer.
        if let Some((from, _)) = shared.into_iter().max_by_key(|(at, count)| (*count, *at)) {
            let parent = Parent {
                actor: talks[from].actor.to_owned(),
                how: How::Copy,
            };
            found.insert(talk.actor.to_owned(), parent);
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const LONG: &str = "Sort the list of customers by their last order.\n\nWrite the tests first.";

    fn call(id: &str, actor: &str, instructions: &str) -> Dispatch {
        Dispatch {
            id: id.to_owned(),
            actor: actor.to_owned(),
            at: "2026-12-25T10:00:00Z".to_owned(),
            instructions: instructions.to_owned(),
        }
    }

    fn opening(actor: &str, text: &str) -> Opening {
        Opening {
            actor: actor.to_owned(),
            at: "2026-12-25T10:00:05Z".to_owned(),
            text: text.to_owned(),
        }
    }

    fn lines(found: &BTreeMap<String, Start>) -> Vec<(&str, &str)> {
        let lines = found.iter();
        lines
            .map(|(child, from)| (&child[..], &from.actor[..]))
            .collect()
    }

    #[test]
    fn the_same_instructions_name_the_parent() {
        let wrapped = format!(
            "You were started by another session.\n{}",
            LONG.replace('\n', "\n  ")
        );
        let openings = [
            opening("child", &wrapped),
            opening("other", "Fix the header"),
        ];
        // The record holds the call twice.
        let calls = [call("1", "lead", LONG), call("1", "lead", LONG)];
        let found = dispatched(&calls, &openings);
        assert_eq!(lines(&found), [("child", "lead")]);
        assert_eq!(found["child"].call, "1");
    }

    #[test]
    fn long_instructions_are_compared_by_their_beginning() {
        let long = LONG.repeat(20);
        let cut = opening("child", &long[..900]);
        let found = dispatched(&[call("1", "lead", &long)], &[cut]);
        assert_eq!(lines(&found), [("child", "lead")]);
    }

    #[test]
    fn draws_no_line_if_it_is_not_clear() {
        let none = |calls: &[Dispatch], openings: &[Opening]| {
            assert!(dispatched(calls, openings).is_empty());
        };
        let one = [opening("child", LONG)];
        // Two children, two parents, nothing in common, too short, or itself.
        none(
            &[call("1", "lead", LONG)],
            &[opening("a", LONG), opening("b", LONG)],
        );
        none(&[call("1", "lead", LONG), call("2", "rival", LONG)], &one);
        none(&[call("1", "lead", &LONG.replace("list", "table"))], &one);
        none(&[call("1", "lead", "Go on")], &[opening("child", "Go on")]);
        none(&[call("1", "child", LONG)], &one);
        // Nobody starts a conversation that is there already.
        let early = Opening {
            at: "2026-12-24T10:00:00Z".to_owned(),
            ..opening("child", LONG)
        };
        none(&[call("1", "lead", LONG)], &[early]);
    }

    #[test]
    fn copies_share_their_answers() {
        let set = |ids: &[&str]| {
            ids.iter()
                .map(|id| (*id).to_owned())
                .collect::<BTreeSet<_>>()
        };
        let (first, second) = (set(&["1", "2"]), set(&["1", "2", "3"]));
        let (third, alone) = (set(&["1", "2", "3", "4"]), set(&["9"]));
        let said = |actor, active_at, answers| Said {
            actor,
            active_at,
            answers,
        };
        let talks = [
            said("third", "3", &third),
            said("first", "1", &first),
            said("alone", "4", &alone),
            said("second", "2", &second),
        ];
        let found = copied(&talks);
        let from = |child: &str| found.get(child).map(|parent| &parent.actor[..]);
        assert_eq!(
            ["first", "second", "third", "alone"].map(from),
            [None, Some("first"), Some("second"), None]
        );
    }
}
