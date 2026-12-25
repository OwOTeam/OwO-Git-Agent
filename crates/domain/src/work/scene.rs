//! Puts the records of all conversations together: who started whom, who wrote
//! to whom, and which acts are only the history of a copy.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use super::links::{Dispatch, How, Opening, Parent, Said, Start, copied, dispatched};
use super::names::names;
use super::places::placed;
use super::presence::{Presence, presence};
use super::record::{Record, named_helpers};
use super::{Act, Actor, End, What, settle};

/// An actor with everything it did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Played {
    pub actor: Actor,
    pub acts: Vec<Act>,
    /// The step of the task list that is worked on.
    pub step: Option<String>,
    /// How the call ended that started a helper. `None` for a conversation, and
    /// if nobody knows the call.
    pub end: Option<End>,
}

/// Everybody and what they did, whoever was active last first. `roots` are the
/// work trees of the project.
pub fn scene(records: &[Record], roots: &[PathBuf], now: i64) -> Vec<Played> {
    let ties = Ties::new(records);
    let mut played: Vec<Played> = Vec::new();
    // A helper runs as long as the call that started it.
    let mut ends: BTreeMap<String, End> = BTreeMap::new();
    let (talks, mut helpers): (Vec<&Record>, Vec<&Record>) =
        records.iter().partition(|record| record.helps.is_none());
    // A helper can have helpers of its own, and began before them.
    helpers.sort_by(|a, b| a.log.began_at.cmp(&b.log.began_at));
    for record in talks.into_iter().chain(helpers) {
        let presence = match &record.helps {
            Some(_) if ends.get(&record.id) == Some(&End::Running) => Presence::Busy,
            Some(_) => Presence::Quiet,
            None => presence(record.agent, record.open, &record.log.active_at, now),
        };
        let mut acts = settle(record.log.acts.clone(), presence);
        ties.cut_history(record, &mut acts);
        for act in &mut acts {
            act.actor.clone_from(&record.id);
            ties.resolve(record, act);
            if let What::Edited { folder, path } = &mut act.what
                && let Some((root, inside)) = placed(path, roots)
            {
                (*folder, *path) = (Some(root), inside);
            }
        }
        ends.extend(acts.iter().filter_map(|act| match &act.what {
            What::Started { whom, .. } => Some((whom.clone()?, act.end)),
            _ => None,
        }));
        let end = ends.get(&record.id).copied();
        let known = |text: &String| (!text.is_empty()).then(|| text.clone());
        played.push(Played {
            actor: Actor {
                agent: record.agent,
                id: record.id.clone(),
                title: record.title.clone(),
                model: known(&record.log.model),
                folder: record.folder.clone(),
                branch: known(&record.log.branch),
                parent: ties.parents.get(&record.id).cloned(),
                presence,
                began_at: record.log.began_at.clone(),
                active_at: record.log.active_at.clone(),
            },
            acts,
            step: record.log.step.clone(),
            end: end.filter(|_| record.helps.is_some()),
        });
    }
    played.sort_by(|a, b| b.actor.active_at.cmp(&a.actor.active_at));
    played
}

/// What connects the records.
struct Ties<'a> {
    records: BTreeMap<&'a str, &'a Record>,
    parents: BTreeMap<String, Parent>,
    /// Conversations and helpers by the call that started them.
    children: BTreeMap<String, String>,
    names: BTreeMap<String, String>,
}

impl<'a> Ties<'a> {
    fn new(records: &'a [Record]) -> Self {
        let by_id: BTreeMap<&str, &Record> = records
            .iter()
            .map(|record| (&record.id[..], record))
            .collect();
        let calls = |of: fn(&Record) -> &Vec<Dispatch>| {
            let calls = records.iter().flat_map(of);
            calls.cloned().collect::<Vec<_>>()
        };
        let openings = |helpers: bool| {
            let these = records.iter();
            let these = these.filter(|record| record.helps.is_some() == helpers);
            let openings = these.map(|record| Opening {
                actor: record.id.clone(),
                at: record.log.began_at.clone(),
                text: record.log.opening.clone(),
            });
            openings.collect::<Vec<_>>()
        };
        let said: Vec<Said> = records
            .iter()
            .filter(|record| record.helps.is_none())
            .map(|record| Said {
                actor: &record.id,
                active_at: &record.log.active_at,
                answers: &record.answers,
            })
            .collect();
        let starts = dispatched(&calls(|one| &one.log.dispatches), &openings(false));
        let helped = dispatched(&calls(|one| &one.log.helpers), &openings(true));

        let named = named_helpers(records);

        // Whatever is written down counts more than what was compared.
        let mut parents = copied(&said);
        for (child, Start { actor, .. }) in &starts {
            let (actor, how) = (actor.clone(), How::Instructions);
            parents.insert(child.clone(), Parent { actor, how });
        }
        for record in records {
            let compared = helped.get(&record.id).map(|start| &start.actor);
            let caller = named.get(&record.id).copied().or(compared);
            let helps = record.helps.as_ref().map(|talk| Parent {
                actor: caller.unwrap_or(talk).clone(),
                how: How::Helper,
            });
            if let Some(parent) = helps.or_else(|| record.log.parent.clone()) {
                parents.insert(record.id.clone(), parent);
            }
        }

        let all = |letters: fn(&Record) -> &Vec<_>| {
            let letters = records.iter().flat_map(letters);
            letters.cloned().collect::<Vec<_>>()
        };
        let mut names = names(&all(|one| &one.log.sent), &all(|one| &one.log.received));
        for (child, start) in &starts {
            let parent = by_id.get(&start.actor[..]);
            if let Some(name) = parent.and_then(|parent| parent.log.started.get(&start.call)) {
                names.insert(name.clone(), child.clone());
            }
        }
        Ties {
            records: by_id,
            parents,
            children: starts
                .into_iter()
                .chain(helped)
                .map(|(child, start)| (start.call, child))
                .collect(),
            names,
        }
    }

    /// A copy begins with everything that happened before it was made. That
    /// belongs to the conversation it was copied from.
    fn cut_history(&self, record: &Record, acts: &mut Vec<Act>) {
        let Some(parent) = self.parents.get(&record.id) else {
            return;
        };
        let source = self.records.get(&parent.actor[..]);
        let Some(source) = source.filter(|_| parent.how == How::Copy) else {
            return;
        };
        let known: BTreeSet<&str> = source.log.acts.iter().map(|act| &act.id[..]).collect();
        let shared = acts.iter().filter(|act| known.contains(&act.id[..]));
        if let Some(last) = shared.map(|act| act.from.clone()).max() {
            acts.retain(|act| act.from > last);
        }
    }

    /// Replaces the names of the program by the ids of the conversations.
    fn resolve(&self, record: &Record, act: &mut Act) {
        let talk = record.helps.as_ref().unwrap_or(&record.id);
        let find = |name: &str| {
            let own = format!("{talk}:{name}");
            let ids = [name, &own[..]];
            let id = ids.into_iter().find(|id| self.records.contains_key(id));
            let found = id.map(str::to_owned);
            found.or_else(|| self.names.get(name).cloned())
        };
        match &mut act.what {
            What::Asked { by: name } | What::Told { whom: name } => {
                *name = name.take().and_then(|name| find(&name));
            }
            What::Started { whom, .. } => {
                let child = self.children.get(&act.id).cloned();
                *whom = child.or_else(|| whom.take().and_then(|name| find(&name)));
                let log = &record.log;
                let is_talk = log.dispatches.iter().any(|call| call.id == act.id);
                // Proposed to the user, and nobody took it.
                if is_talk && whom.is_none() && !log.started.contains_key(&act.id) {
                    let name = "proposal".to_owned();
                    act.what = What::Other { name };
                }
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::names::Letter;
    use super::super::presence::Open;
    use super::super::record::Log;
    use super::super::tests::act;
    use super::*;
    use crate::board::Agent;

    const BRIEF: &str =
        "Sort the list of customers by their last order, and write the tests first.";
    const NEWS: &str = "The list is sorted now. Two of the tests still fail, and I look at them.";

    fn record(id: &str, active_at: &str, acts: Vec<Act>) -> Record {
        Record {
            agent: Agent::Claude,
            id: id.to_owned(),
            title: id.to_owned(),
            folder: "/p".to_owned(),
            helps: None,
            open: Some(Open::Busy),
            answers: BTreeSet::new(),
            log: Log {
                began_at: "2026-12-25T10:00:00Z".to_owned(),
                active_at: active_at.to_owned(),
                acts,
                ..Log::default()
            },
        }
    }

    fn started(id: &str, whom: Option<&str>) -> Act {
        let what = super::super::tests::started(whom, false);
        act(id, "2026-12-25T10:00:01Z", what)
    }

    fn told(id: &str, to: &str) -> Act {
        let whom = Some(to.to_owned());
        act(id, "2026-12-25T10:00:02Z", What::Told { whom })
    }

    fn of<'a>(scene: &'a [Played], id: &str) -> &'a Played {
        scene.iter().find(|one| one.actor.id == id).unwrap()
    }

    fn target(act: &Act) -> Option<&str> {
        match &act.what {
            What::Asked { by: name }
            | What::Told { whom: name }
            | What::Started { whom: name, .. } => name.as_deref(),
            _ => None,
        }
    }

    #[test]
    fn a_started_conversation_is_tied_to_its_parent() {
        let mut lead = record(
            "lead",
            "3",
            vec![started("c1", None), told("c2", "local_b")],
        );
        lead.log.dispatches.push(Dispatch {
            id: "c1".to_owned(),
            actor: "lead".to_owned(),
            at: "2026-12-25T09:59:00Z".to_owned(),
            instructions: BRIEF.to_owned(),
        });
        lead.log
            .started
            .insert("c1".to_owned(), "local_b".to_owned());
        let letter = |actor: &str, other: &str| Letter {
            actor: actor.to_owned(),
            other: other.to_owned(),
            text: NEWS.to_owned(),
        };
        let by = Some("local_b".to_owned());
        let asked = act("c4", "2026-12-25T10:00:03Z", What::Asked { by });
        lead.log.acts.push(asked);
        lead.log.received.push(letter("lead", "local_b"));
        let mut child = record(
            "child",
            "4",
            vec![told("c3", "local_a"), told("c5", "nobody")],
        );
        child.log.opening = format!("From another session:\n{BRIEF}");
        child.log.sent.push(letter("child", "local_a"));

        let scene = scene(&[lead, child], &[], 0);
        // Whoever was active last comes first.
        assert_eq!(scene[0].actor.id, "child");
        let parent = scene[0].actor.parent.as_ref().unwrap();
        assert_eq!((&parent.actor[..], parent.how), ("lead", How::Instructions));
        let lead: Vec<_> = of(&scene, "lead").acts.iter().map(target).collect();
        assert_eq!(lead, [Some("child"); 3]);
        let child: Vec<_> = scene[0].acts.iter().map(target).collect();
        assert_eq!(child, [Some("lead"), None]);
    }

    #[test]
    fn a_proposal_started_nothing() {
        let mut lead = record("lead", "3", vec![started("c1", None), started("c2", None)]);
        for id in ["c1", "c2"] {
            lead.log.dispatches.push(Dispatch {
                id: id.to_owned(),
                actor: "lead".to_owned(),
                at: "1".to_owned(),
                instructions: BRIEF.to_owned(),
            });
        }
        // The second one began, but its record is not here.
        lead.log
            .started
            .insert("c2".to_owned(), "local_x".to_owned());
        let scene = scene(&[lead], &[], 0);
        let acts = &scene[0].acts;
        assert!(matches!(acts[0].what, What::Other { .. }));
        assert!(matches!(acts[1].what, What::Started { .. }));
    }

    #[test]
    fn a_helper_runs_as_long_as_its_call() {
        let ended = Act {
            end: End::Done,
            ..started("c2", Some("h2"))
        };
        // The id of the third one is not known before it is done.
        let acts = vec![started("c1", Some("h1")), ended, started("c3", None)];
        let mut talk = record("talk", "3", acts);
        talk.log.helpers.push(Dispatch {
            id: "c3".to_owned(),
            actor: "talk".to_owned(),
            at: "2026-12-25T09:59:00Z".to_owned(),
            instructions: BRIEF.to_owned(),
        });
        let helper = |id: &str| Record {
            helps: Some("talk".to_owned()),
            open: None,
            ..record(id, "2", Vec::new())
        };
        let mut third = helper("talk:h3");
        third.log.opening = BRIEF.to_owned();
        let scene = scene(&[helper("talk:h1"), helper("talk:h2"), third, talk], &[], 0);
        assert_eq!(of(&scene, "talk:h3").actor.presence, Presence::Busy);
        let (first, second) = (of(&scene, "talk:h1"), of(&scene, "talk:h2"));
        assert_eq!(first.actor.presence, Presence::Busy);
        assert_eq!(second.actor.presence, Presence::Quiet);
        assert_eq!(
            (first.end, second.end),
            (Some(End::Running), Some(End::Done))
        );
        assert_eq!(of(&scene, "talk").end, None);
        let parent = first.actor.parent.as_ref().unwrap();
        assert_eq!((&parent.actor[..], parent.how), ("talk", How::Helper));
        assert_eq!(target(&of(&scene, "talk").acts[0]), Some("talk:h1"));
    }

    #[test]
    fn a_copy_shows_only_what_is_its_own() {
        let edit = |id: &str, second: u8| {
            let path = "/p/src/a.rs".to_owned();
            let at = format!("2026-12-25T10:00:0{second}Z");
            act(id, &at, What::Edited { folder: None, path })
        };
        let asked = act("q", "2026-12-25T10:00:01Z", What::Asked { by: None });
        let mut first = record("first", "1", vec![edit("a", 1), edit("b", 2)]);
        let mut second = record(
            "second",
            "2",
            vec![asked, edit("a", 1), edit("b", 2), edit("c", 3)],
        );
        first.answers = ["a", "b"].map(str::to_owned).into();
        second.answers = ["a", "b", "c"].map(str::to_owned).into();
        let scene = scene(&[first, second], &[PathBuf::from("/p")], 0);
        let ids = |id| {
            let acts = of(&scene, id).acts.iter();
            acts.map(|act| &act.id[..]).collect::<Vec<_>>()
        };
        assert_eq!((ids("first"), ids("second")), (vec!["a", "b"], vec!["c"]));
        let own = &of(&scene, "second").acts[0];
        assert_eq!(own.actor, "second");
        let place = What::Edited {
            folder: Some("/p".to_owned()),
            path: "src/a.rs".to_owned(),
        };
        assert_eq!(own.what, place);
    }
}
