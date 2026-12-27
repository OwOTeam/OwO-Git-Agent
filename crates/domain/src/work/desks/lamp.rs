//! One light for a whole project: whether agents work in it. It follows from the
//! same states as the desks, so the two never say different things.

use serde::Serialize;

use super::{Doing, Spell, State, Why};
use crate::board::Agent;

/// Seconds. If nobody knows when a plan is there again, it is said for so long.
const DAY: i64 = 24 * 3600;

/// The first that fits counts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Light {
    /// Somebody waits for the user.
    Waits,
    Works,
    /// Nobody works, because the plan or the credit is used up.
    Limit,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Lamp {
    pub light: Light,
    /// Who waits longest, or has worked longest without a break.
    pub agent: Agent,
    pub id: String,
    pub doing: Doing,
    /// Since then without a break, whatever the steps were. Seconds since 1970.
    pub since: i64,
    /// So many others have the same light.
    pub others: usize,
    /// When the plan is there again, if somebody knows it.
    pub back_at: Option<i64>,
    /// The other active desks, including work hidden by a question in the same project.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also: Vec<LitDesk>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LitDesk {
    pub light: Light,
    pub agent: Agent,
    pub id: String,
    pub doing: Doing,
    pub since: i64,
}

/// One desk, as far as a lamp needs it.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    pub agent: Agent,
    pub id: &'a str,
    pub is_helper: bool,
    pub spells: &'a [Spell],
    /// When the plan of this agent is there again.
    pub back_at: Option<i64>,
}

/// `None` if nobody works in the project.
pub fn lamp(places: &[Place], now: i64) -> Option<Lamp> {
    let lit = places.iter().filter_map(|place| {
        let light = light(place, now)?;
        Some((light, since(place.spells, light), place))
    });
    let mut lit: Vec<(Light, i64, &Place)> = lit.collect();
    // A helper works for a conversation, so that one is named first.
    lit.sort_by_key(|(light, since, place)| (*light, place.is_helper, *since));
    let (light, since, place) = *lit.first()?;
    let others = lit.iter().filter(|(other, _, _)| *other == light).count() - 1;
    let also = lit
        .into_iter()
        .skip(1)
        .take_while(|(light, _, _)| *light != Light::Limit)
        .filter_map(|(light, since, place)| {
            Some(LitDesk {
                light,
                agent: place.agent,
                id: place.id.to_owned(),
                doing: place.spells.last()?.doing.clone(),
                since,
            })
        })
        .collect();
    Some(Lamp {
        also,
        light,
        agent: place.agent,
        id: place.id.to_owned(),
        doing: place.spells.last()?.doing.clone(),
        since,
        others,
        back_at: place.back_at.filter(|_| light == Light::Limit),
    })
}

fn light(place: &Place, now: i64) -> Option<Light> {
    let last = place.spells.last().filter(|last| last.to.is_none())?;
    match (last.state, &last.doing) {
        (State::YourTurn, _) => Some(Light::Waits),
        (State::Working | State::InLine, _) => Some(Light::Works),
        (
            _,
            Doing::Broke {
                why: Why::Limit, ..
            },
        ) => {
            let ends = place.back_at.unwrap_or(last.from + DAY);
            (now < ends).then_some(Light::Limit)
        }
        _ => None,
    }
}

fn since(spells: &[Spell], light: Light) -> i64 {
    let is_part = |spell: &&Spell| {
        let is_going = matches!(
            spell.state,
            State::Working | State::InLine | State::YourTurn
        );
        light == Light::Works && is_going
    };
    let stretch = spells.iter().rev().take_while(is_part).last();
    stretch.or(spells.last()).map_or(0, |spell| spell.from)
}
