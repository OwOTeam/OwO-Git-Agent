//! The acts of one record, while it is read.

use std::collections::HashMap;
use std::sync::Arc;

use owo_git_domain::work::{Act, End, What};

/// The acts of one file. A record has one line for the beginning of a tool and
/// another one for its end.
///
/// Whoever reads on in the file later has the same acts as the log that is made
/// now. One that ends meanwhile is copied then, and the log keeps its own.
#[derive(Default, Clone)]
pub(super) struct Acts {
    pub(super) actor: Arc<str>,
    pub(super) all: Vec<Arc<Act>>,
    pub(super) calls: HashMap<String, usize>,
}

impl Acts {
    pub(super) fn of_actor(actor: &str) -> Self {
        Acts {
            actor: actor.into(),
            ..Acts::default()
        }
    }

    /// Something without a duration.
    pub(super) fn note(&mut self, id: String, at: &str, what: What) {
        self.all.push(Arc::new(Act {
            id,
            actor: self.actor.clone(),
            from: at.to_owned(),
            to: Some(at.to_owned()),
            what,
            end: End::Done,
            spent: None,
        }));
    }

    /// The one that was noted last.
    pub(super) fn last(&mut self) -> Option<&mut Act> {
        self.all.last_mut().map(Arc::make_mut)
    }

    /// A tool that begins. Records can say it twice.
    pub(super) fn begin(&mut self, call: &str, at: &str, what: What) {
        if self.calls.contains_key(call) {
            return;
        }
        self.calls.insert(call.to_owned(), self.all.len());
        self.note(call.to_owned(), at, what);
        if let Some(act) = self.last() {
            (act.to, act.end) = (None, End::Running);
        }
    }

    fn shared(&mut self, call: &str) -> Option<&mut Arc<Act>> {
        let index = self.calls.get(call)?;
        self.all.get_mut(*index)
    }

    pub(super) fn of(&mut self, call: &str) -> Option<&mut Act> {
        self.shared(call).map(Arc::make_mut)
    }

    /// The first end counts. Whatever follows is only told again.
    pub(super) fn end(&mut self, call: &str, at: &str, end: End) {
        let running = self.shared(call).filter(|act| act.end == End::Running);
        if let Some(act) = running.map(Arc::make_mut) {
            (act.to, act.end) = (Some(at.to_owned()), end);
        }
    }

    pub(super) fn look(&self, call: &str) -> Option<&Act> {
        let index = self.calls.get(call)?;
        self.all.get(*index).map(|act| &**act)
    }

    /// This command still runs, and the agent does not wait for it any more.
    pub(super) fn go_on(&mut self, call: &str) {
        let Some(act) = self.of(call) else { return };
        if let What::Ran { background, .. } = &mut act.what {
            *background = true;
            (act.to, act.end) = (None, End::Running);
        }
    }

    /// Adds one that is over, in the place of `known` if that is there.
    pub(super) fn put(&mut self, known: Option<&str>, act: Act) {
        let place = known.and_then(|known| self.calls.remove(known));
        let place = place.unwrap_or(self.all.len());
        self.calls.insert(act.id.clone(), place);
        match self.all.get_mut(place) {
            Some(before) => *before = Arc::new(act),
            None => self.all.push(Arc::new(act)),
        }
    }
}
