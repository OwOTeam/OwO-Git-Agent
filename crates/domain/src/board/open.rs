//! Collects what conversations left open, and drops what was taken up later: by
//! a quote, a request, a finished step or a commit about the same thing.

use super::find::{Context, QUOTE_CHARS, TITLE_CHARS, source};
use super::leftover::{self, Leftover};
use super::likeness::{Likeness, Parts, parts};
use super::reply::{in_one_language, in_reply};
use super::wording::{beyond, headline, squeezed, tongue};
use super::{Ask, Finding, Findings, Origin, Reason, Source, Stage, Talk, shorten, title};
use crate::diff::fingerprint;

/// From here on, a later text is taken as dealing with the leftover.
const TAKEN_UP: f64 = 0.62;
/// Two leftovers that agree this much are one.
const SAME: f64 = 0.8;

/// Something open, before it is known whether it was taken up.
struct Candidate {
    found: Leftover,
    reason: Reason,
    source: Source,
    parts: Parts,
    /// The user agreed to it at once.
    agreed: bool,
}

impl Candidate {
    fn id(&self) -> String {
        fingerprint(format!("open {}", squeezed(&self.found.key)).as_bytes())
    }
}

pub(super) fn leftovers(talks: &[Talk], context: &Context) -> Findings {
    let later = Evidence::collect(talks, context);
    let mut settled = Vec::new();
    let mut kept: Vec<Candidate> = Vec::new();
    for talk in talks {
        for candidate in candidates(talk) {
            if candidate.agreed || later.takes_up(&candidate) {
                settled.push(candidate.id());
                continue;
            }
            // Copies of a conversation and repeated reminders are one card.
            let same = kept.iter_mut().find(|other| {
                other.found.quote == candidate.found.quote
                    || later.likeness.score(&other.parts, &candidate.parts) >= SAME
            });
            match same {
                Some(other) if other.source.at < candidate.source.at => *other = candidate,
                Some(_) => {}
                None => kept.push(candidate),
            }
        }
    }
    // Agreed to in one copy of a conversation is agreed to in all.
    kept.retain(|candidate| !settled.contains(&candidate.id()));
    let named = |candidate: &Candidate| (candidate.id(), candidate.found.former.clone());
    let former = kept.iter().map(named).collect();
    let open = kept
        .into_iter()
        .map(|candidate| Finding {
            id: candidate.id(),
            title: candidate.found.title,
            note: candidate.found.note,
            stage: candidate.found.stage,
            origin: Origin::Leftover,
            reason: Some(candidate.reason),
            labels: candidate.found.labels,
            weight: candidate.found.weight,
            open_steps: Vec::new(),
            at: candidate.source.at.clone(),
            sources: vec![candidate.source],
            file: None,
            seen: None,
            unsorted: false,
            finished: Vec::new(),
        })
        .collect();
    Findings {
        open,
        settled,
        former,
    }
}

fn candidates(talk: &Talk) -> Vec<Candidate> {
    let mut all = Vec::new();
    let mut add = |found: Leftover, reason, at: &str, agreed| {
        let shown = found.display_quote.as_deref().unwrap_or(&found.quote);
        all.push(Candidate {
            agreed,
            parts: parts(&found.quote),
            source: source(talk, at, format!("{}\n{shown}", found.lead).trim()),
            found,
            reason,
        });
    };
    for ask in &talk.requests {
        if !ask.summary {
            for found in leftover::in_request(&ask.text) {
                add(found, Reason::Postponed, &ask.at, false);
            }
        }
    }
    let said: Vec<&str> = talk.own_requests().map(|ask| ask.text.as_str()).collect();
    let own = tongue(&said.join("\n"));
    let mut asked: Vec<usize> = Vec::new();
    let mut lists: Vec<Vec<Leftover>> = Vec::new();
    for (index, ask) in talk.requests.iter().enumerate() {
        for list in in_reply(&ask.reply, own) {
            asked.push(index);
            lists.push(list);
        }
    }
    let kept = in_one_language(&lists, own, 2);
    let lists = asked.into_iter().zip(lists).zip(kept);
    for ((index, list), _) in lists.filter(|(_, kept)| *kept) {
        // "Yes, do that" right after the answer takes up all of it.
        let next: Option<&Ask> = talk.requests.get(index + 1);
        let agreed = next.is_some_and(|next| leftover::agrees(&next.text));
        for found in list {
            add(found, Reason::Mentioned, &talk.requests[index].at, agreed);
        }
    }
    for offer in &talk.offers {
        let quote = shorten(&format!("{}\n{}", offer.title, offer.note), QUOTE_CHARS);
        let found = Leftover {
            lead: String::new(),
            stage: Stage::Idea,
            labels: Vec::new(),
            weight: 0,
            title: headline(&offer.title),
            note: beyond("", &offer.note),
            key: quote.clone(),
            former: shorten(&offer.title, TITLE_CHARS),
            quote,
            display_quote: None,
        };
        // The background explains more than the task, so only the title counts.
        all.push(Candidate {
            parts: parts(&offer.title),
            source: source(talk, &offer.at, &found.quote),
            found,
            reason: Reason::Offered,
            agreed: false,
        });
    }
    all
}

/// Everything that shows what was asked for or done, with its time.
struct Evidence {
    texts: Vec<(String, Parts)>,
    quotes: Vec<(String, String)>,
    likeness: Likeness,
}

impl Evidence {
    fn collect(talks: &[Talk], context: &Context) -> Self {
        let mut texts = Vec::new();
        let mut quotes = Vec::new();
        for talk in talks {
            for (index, ask) in talk.requests.iter().enumerate() {
                if index == 0 {
                    // The title of a later conversation says what it is about.
                    texts.push((ask.at.clone(), parts(title::read(&talk.title).name)));
                }
                // A summary repeats what is open, and that does not take it up.
                let own = if ask.summary { "" } else { &ask.text };
                for line in own
                    .lines()
                    .filter(|line| !line.trim_start().starts_with('>'))
                {
                    texts.push((ask.at.clone(), parts(line)));
                }
                for step in ask.steps.iter().filter(|step| step.done) {
                    texts.push((ask.at.clone(), parts(&step.text)));
                }
                let quoted = squeezed(&leftover::quotes(own));
                if !quoted.is_empty() {
                    quotes.push((ask.at.clone(), quoted));
                }
            }
        }
        for (at, subject) in &context.commits {
            texts.push((at.clone(), parts(subject)));
        }
        texts.retain(|(_, parts)| !parts.is_empty());
        let likeness = Likeness::of(texts.iter().map(|(_, parts)| parts));
        Evidence {
            texts,
            quotes,
            likeness,
        }
    }

    fn takes_up(&self, candidate: &Candidate) -> bool {
        let since = candidate.source.at.as_str();
        let words = squeezed(&candidate.found.quote);
        let start: String = words.chars().take(16).collect();
        let quoted = self
            .quotes
            .iter()
            .any(|(at, quote)| at.as_str() > since && !start.is_empty() && quote.contains(&start));
        quoted
            || self.texts.iter().any(|(at, parts)| {
                at.as_str() > since && self.likeness.score(&candidate.parts, parts) >= TAKEN_UP
            })
    }
}
