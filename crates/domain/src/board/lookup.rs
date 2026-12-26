//! Recognises work that was already done, planned or asked for.

use serde::Serialize;

use super::claim::Worker;
use super::likeness::{Likeness, Parts, parts};
use super::lines::SeenLine;
use super::wording::REACHED;
use super::{Agent, Board, Card, Entry, Source, Stage, Talk, shorten};

/// Good enough to be shown next to a card.
const ALIKE: f64 = 0.6;
/// While the user types, a weaker hint is still welcome.
const WORTH_A_LOOK: f64 = 0.45;
const MAX_HITS: usize = 5;
const QUOTE_CHARS: usize = 160;

/// Another card that may be about the same thing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Alike {
    pub id: String,
    pub title: String,
    pub stage: Stage,
}

/// A card as it is shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Shown {
    #[serde(flatten)]
    pub card: Card,
    /// The number of the board on which it has this id, see `numbering.rs`.
    pub numbering: u64,
    /// The line of a file that it stands for. For a plan, that is its heading.
    pub line: Option<SeenLine>,
    pub alike: Option<Alike>,
    /// Something happened after it was put into the archive.
    pub news: bool,
    /// What it stands for, if it is the card for the old ticks of a file.
    pub finished: Vec<Entry>,
    /// How important it is, from 0 to 3.
    pub weight: u8,
    /// The same as the user chose it. `None` follows the marks.
    pub own_weight: Option<u8>,
    /// Its words are not those of the rules any more.
    pub renamed: bool,
    /// Why a model would do it now.
    pub advice: Option<String>,
    /// The conversations it comes from or was given to, the latest first.
    pub workers: Vec<Worker>,
    /// The conversation that began with a copy of the one of this card, and
    /// went its own way.
    pub fork: Option<Source>,
}

/// An earlier card or request that resembles what the user types.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Hit {
    /// `None` for a request in a conversation.
    pub card: Option<String>,
    pub stage: Option<Stage>,
    pub agent: Option<Agent>,
    /// Title of the card or the conversation.
    pub title: String,
    pub quote: String,
    pub at: String,
}

impl Board {
    /// The cards to show, in the order the user chose. Open ones say if
    /// something like them was already done, begun or decided against.
    pub fn shown(&self) -> Vec<Shown> {
        let cards = self.in_order();
        let advice = |card: &Card| {
            let mut list = self.more.suggested.iter().flat_map(|list| &list.cards);
            list.find(|one| one.id == card.id)
                .map(|one| one.reason.clone())
        };
        let pieces = cards.iter().flat_map(|card| {
            let pieces = pieces(card).into_iter();
            pieces.map(|(title, _)| (*card, title, parts(title)))
        });
        let pieces: Vec<(&Card, &str, Parts)> = pieces.collect();
        let likeness = Likeness::of(pieces.iter().map(|(_, _, parts)| parts));
        let open = |card: &Card| matches!(card.stage, Stage::Idea | Stage::Planned);
        let alike = |card: &Card| {
            let own = parts(&card.title);
            let others = pieces.iter().filter(|(other, _, _)| !open(other));
            let scored =
                others.map(|(card, title, parts)| (likeness.score(&own, parts), card, title));
            let (score, card, title) = scored.max_by(|a, b| a.0.total_cmp(&b.0))?;
            (score >= ALIKE).then(|| Alike {
                id: card.id.clone(),
                title: (*title).to_owned(),
                stage: card.stage,
            })
        };
        let shown = cards.iter().map(|card| Shown {
            card: (*card).clone(),
            alike: if open(card) { alike(card) } else { None },
            news: card.more.news,
            finished: card.more.finished.clone(),
            weight: card.weight(),
            own_weight: card.more.weight,
            numbering: self.more.numbering.number,
            line: card.more.seen.clone(),
            renamed: card.is_renamed(),
            advice: advice(card),
            workers: self.workers(card),
            fork: self.fork_of(card),
        });
        shown.collect()
    }
}

/// Title and note of a card, or of everything it stands for.
fn pieces(card: &Card) -> Vec<(&str, &str)> {
    if card.more.finished.is_empty() {
        return vec![(&card.title, &card.note)];
    }
    let entries = card.more.finished.iter();
    entries
        .map(|entry| (&entry.title[..], &entry.note[..]))
        .collect()
}

/// Searches cards and every earlier request, best match first.
pub fn lookup(text: &str, board: &Board, talks: &[Talk]) -> Vec<Hit> {
    let wanted = parts(text);
    let mut hits = Vec::new();
    for card in board.cards.iter().filter(|card| !board.is_covered(card)) {
        for (title, note) in pieces(card) {
            let hit = Hit {
                card: Some(card.id.clone()),
                stage: Some(card.stage),
                agent: None,
                title: title.to_owned(),
                quote: shorten(note, QUOTE_CHARS),
                at: card.updated_at.clone(),
            };
            // How far the agent got is not what the user had in mind.
            let wish = note.lines().filter(|line| !line.starts_with(REACHED));
            let words: Vec<&str> = [title].into_iter().chain(wish).collect();
            hits.push((parts(&words.join("\n")), hit));
        }
    }
    for talk in talks {
        for ask in talk.own_requests() {
            for line in ask
                .text
                .lines()
                .filter(|line| !line.trim_start().starts_with('>'))
            {
                let hit = Hit {
                    card: None,
                    stage: None,
                    agent: Some(talk.agent),
                    title: talk.title.clone(),
                    quote: shorten(line, QUOTE_CHARS),
                    at: ask.at.clone(),
                };
                hits.push((parts(line), hit));
            }
        }
    }
    let likeness = Likeness::of(hits.iter().map(|(parts, _)| parts));
    let mut scored: Vec<(f64, Hit)> = hits
        .into_iter()
        .map(|(parts, hit)| (likeness.score(&wanted, &parts), hit))
        .filter(|(score, _)| *score >= WORTH_A_LOOK)
        .collect();
    scored.sort_by(|a, b| b.0.total_cmp(&a.0).then_with(|| b.1.at.cmp(&a.1.at)));
    let mut best: Vec<Hit> = Vec::new();
    for (_, hit) in scored {
        // Copies of a conversation repeat the same words.
        if best.len() < MAX_HITS && !best.iter().any(|known| known.at == hit.at) {
            best.push(hit);
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::super::{Ask, Course, Kin};
    use super::*;

    fn board(cards: &[(&str, Stage)]) -> Board {
        let cards = cards.iter().enumerate().map(|(index, (title, stage))| {
            let at = format!("2026-12-{:02}", index + 1);
            Card::manual(index.to_string(), title, "", *stage, &at)
        });
        Board {
            cards: cards.collect(),
            ..Board::default()
        }
    }

    #[test]
    fn an_open_card_names_the_one_that_was_already_done() {
        let board = board(&[
            ("用户列表按登录时间排序", Stage::Done),
            ("用户列表增加登录时间排序", Stage::Idea),
            ("导出审计日志为表格", Stage::Idea),
        ]);
        let shown = board.shown();
        let alike = |index: usize| shown[index].alike.as_ref().map(|alike| alike.id.as_str());
        assert_eq!((alike(0), alike(1), alike(2)), (None, Some("0"), None));
    }

    #[test]
    fn finds_earlier_requests_while_typing() {
        let talk = Talk {
            agent: Agent::Codex,
            model: String::new(),
            id: "t".to_owned(),
            title: "登录".to_owned(),
            requests: vec![Ask {
                at: "2026-12-05".to_owned(),
                text: "先修登录。\n用户列表里显示上次登录的 IP 地址".to_owned(),
                ..Ask::default()
            }],
            offers: Vec::new(),
            updated_at: "2026-12-05".to_owned(),
            course: Course::default(),
            kin: Kin::default(),
        };
        let board = board(&[("暗色主题", Stage::Done)]);
        let hits = lookup(
            "在用户列表显示登录 IP 地址",
            &board,
            std::slice::from_ref(&talk),
        );
        assert_eq!(hits.len(), 1);
        assert_eq!(
            (hits[0].agent, hits[0].title.as_str()),
            (Some(Agent::Codex), "登录")
        );
        assert!(lookup("支付接口对接", &board, &[talk]).is_empty());
    }
}
