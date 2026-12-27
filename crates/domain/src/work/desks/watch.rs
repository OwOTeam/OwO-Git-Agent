//! An actor that has sent out others and has said its words does not rest: it
//! waits for them.

use super::{Doing, Spell, State};

/// `others` are the spells of those it sent out.
pub fn watch(own: Vec<Spell>, others: &[&[Spell]]) -> Vec<Spell> {
    let is_at_work = |spell: &&Spell| matches!(spell.state, State::Working | State::InLine);
    let at_work: Vec<Vec<(i64, i64)>> = others
        .iter()
        .map(|spells| {
            let spells = spells.iter().filter(is_at_work);
            let spans = spells.map(|one| (one.from, one.to.unwrap_or(i64::MAX)));
            spans.collect()
        })
        .collect();
    let mut cuts: Vec<i64> = at_work
        .iter()
        .flatten()
        .flat_map(|(from, to)| [*from, *to])
        .filter(|at| *at != i64::MAX)
        .collect();
    cuts.sort_unstable();
    cuts.dedup();
    let count = |at: i64| {
        let going = |spans: &&Vec<(i64, i64)>| {
            let mut spans = spans.iter();
            spans.any(|(from, to)| (*from..*to).contains(&at))
        };
        at_work.iter().filter(going).count()
    };

    let mut made: Vec<Spell> = Vec::new();
    let mut add = |spell: Spell| match made.last_mut() {
        Some(last) if last.state == spell.state && last.doing == spell.doing => last.to = spell.to,
        _ => made.push(spell),
    };
    for spell in own {
        // Something that is left can wait. A question to the user and what failed
        // can not.
        let is_at_rest = matches!(
            spell.doing,
            Doing::Finished | Doing::Asked { .. } | Doing::Left { .. } | Doing::Unfinished
        );
        if !is_at_rest || spell.state == State::YourTurn {
            add(spell);
            continue;
        }
        let until = spell.to.unwrap_or(i64::MAX);
        let inside = cuts.iter().copied();
        let inside = inside.filter(|at| (spell.from + 1..until).contains(at));
        let starts: Vec<i64> = std::iter::once(spell.from).chain(inside).collect();
        for (at, from) in starts.iter().enumerate() {
            let to = starts.get(at + 1).copied().or(spell.to);
            let part = Spell {
                from: *from,
                to,
                ..spell.clone()
            };
            add(match count(*from) {
                0 => part,
                count => Spell {
                    state: State::Working,
                    doing: Doing::Watches { count },
                    ..part
                },
            });
        }
    }
    made
}
