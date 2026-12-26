//! The task list of an agent at one moment.

use super::What;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub done: usize,
    pub all: usize,
    /// The step that is worked on.
    pub step: Option<String>,
}

impl Plan {
    /// `None` if the act is about something else.
    pub fn of(what: &What) -> Option<Plan> {
        let What::Planned { done, all, step } = what else {
            return None;
        };
        let (done, all, step) = (*done, *all, step.clone());
        Some(Plan { done, all, step })
    }

    /// Steps that stay open when the agent has said its last words. It leaves
    /// the last one running, and its own program ticks it without a word in the
    /// records.
    pub fn left(&self) -> usize {
        match self.all.saturating_sub(self.done) {
            1 if self.step.is_some() => 0,
            left => left,
        }
    }

    /// The list after the last words.
    pub fn at_rest(self) -> Plan {
        if self.left() > 0 {
            return self;
        }
        Plan {
            done: self.all,
            all: self.all,
            step: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_last_step_ends_with_the_answer() {
        let rests = |done, step: Option<&str>| {
            let step = step.map(str::to_owned);
            let plan = Plan { done, all: 3, step }.at_rest();
            (plan.done, plan.step.is_some())
        };
        assert_eq!(rests(2, Some("Test")), (3, false));
        assert_eq!(rests(3, None), (3, false));
        // Nobody has begun the last one, or it is not the only one.
        assert_eq!(rests(2, None), (2, false));
        assert_eq!(rests(1, Some("Test")), (1, true));
    }
}
