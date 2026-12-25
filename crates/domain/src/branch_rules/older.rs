//! The older branch protection, and whom it binds. It says what is allowed,
//! rulesets say what is forbidden. Here it becomes the same.

use super::{Demand, Exception, PullRequest, Rule};

/// The protection as GitHub describes it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Older {
    pub allows_force_pushes: bool,
    pub allows_deletions: bool,
    pub blocks_creations: bool,
    pub locked: bool,
    pub restricts_pushes: bool,
    pub linear_history: bool,
    pub signatures: bool,
    pub conversations: bool,
    pub pull_request: Option<PullRequest>,
    pub checks: Vec<String>,
    pub up_to_date: bool,
    pub deployments: Vec<String>,
    /// Administrators have to keep to it, too, and so has everybody else.
    pub binds_administrators: bool,
    /// Some may push without a pull request, or with force. Who, is not read.
    pub some_without_pull_request: bool,
    pub some_with_force: bool,
}

/// What GitHub says about the signed-in account.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Account {
    pub administrator: bool,
    /// `None` if GitHub does not tell.
    pub can_push: Option<bool>,
}

impl Older {
    pub fn rules(&self, account: Account) -> Vec<Rule> {
        let free = account.administrator && !self.binds_administrators;
        let usual = match (self.binds_administrators, account.administrator) {
            (true, _) => Exception::Never,
            (false, true) => Exception::Always,
            // There are roles and lists that make others free as well. GitHub
            // does not say whether what it tells already takes them into account.
            (false, false) => Exception::Unknown,
        };
        let some = |listed: bool| match listed && !free {
            true => Exception::Unknown,
            false => usual,
        };
        // GitHub says that administrators are free by default, and also that
        // force pushes and deletions are off for a protected branch. Which of
        // the two counts is not written down.
        let strict = |listed: bool| match free {
            true => Exception::Unknown,
            false => some(listed),
        };
        let may_push = match (account.administrator, account.can_push) {
            (true, _) | (_, Some(true)) => Exception::Always,
            (_, Some(false)) => Exception::Never,
            (_, None) => Exception::Unknown,
        };
        let mut rules = Vec::new();
        let mut add = |wanted: bool, demand: Demand, exception: Exception| {
            if wanted {
                rules.push(Rule { demand, exception });
            }
        };
        add(
            !self.allows_force_pushes,
            Demand::NoForcePush,
            strict(self.some_with_force),
        );
        add(!self.allows_deletions, Demand::NoDeletion, strict(false));
        add(self.locked, Demand::Locked, usual);
        add(self.restricts_pushes, Demand::ChosenPeople, may_push);
        add(self.blocks_creations, Demand::NoCreation, may_push);
        if let Some(wanted) = &self.pull_request {
            let exception = some(self.some_without_pull_request);
            add(true, Demand::PullRequest(wanted.clone()), exception);
        }
        add(self.conversations, Demand::Conversations, usual);
        let checks = Demand::Checks {
            names: self.checks.clone(),
            up_to_date: self.up_to_date,
            not_for_new: false,
        };
        add(!self.checks.is_empty(), checks, usual);
        add(self.signatures, Demand::Signatures, usual);
        add(self.linear_history, Demand::NoMergeCommits, usual);
        let places = Demand::Deployments {
            places: self.deployments.clone(),
        };
        add(!self.deployments.is_empty(), places, usual);
        rules
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exception(older: &Older, account: Account, demand: &Demand) -> Option<Exception> {
        let rules = older.rules(account);
        let found = rules.into_iter().find(|rule| rule.demand == *demand);
        found.map(|rule| rule.exception)
    }

    const ADMINISTRATOR: Account = Account {
        administrator: true,
        can_push: Some(true),
    };
    const WRITER: Account = Account {
        administrator: false,
        can_push: Some(true),
    };

    #[test]
    fn what_is_not_allowed_becomes_a_rule() {
        let bare = Older::default().rules(WRITER);
        let demands: Vec<_> = bare.into_iter().map(|rule| rule.demand).collect();
        assert_eq!(demands, [Demand::NoForcePush, Demand::NoDeletion]);

        let open = Older {
            allows_force_pushes: true,
            allows_deletions: true,
            ..Older::default()
        };
        assert_eq!(open.rules(WRITER), []);
    }

    #[test]
    fn administrators_are_free_unless_they_are_included() {
        let mut older = Older {
            signatures: true,
            ..Older::default()
        };
        let signatures = |older: &Older, account| exception(older, account, &Demand::Signatures);
        assert_eq!(signatures(&older, ADMINISTRATOR), Some(Exception::Always));
        assert_eq!(signatures(&older, WRITER), Some(Exception::Unknown));
        // Not certain, so it is not claimed.
        let force = exception(&older, ADMINISTRATOR, &Demand::NoForcePush);
        assert_eq!(force, Some(Exception::Unknown));

        older.binds_administrators = true;
        for account in [ADMINISTRATOR, WRITER] {
            assert_eq!(signatures(&older, account), Some(Exception::Never));
        }
        let force = exception(&older, ADMINISTRATOR, &Demand::NoForcePush);
        assert_eq!(force, Some(Exception::Never));
    }

    #[test]
    fn lists_of_people_leave_open_who_is_meant() {
        let wanted = PullRequest::default();
        let older = Older {
            pull_request: Some(wanted.clone()),
            some_without_pull_request: true,
            some_with_force: true,
            restricts_pushes: true,
            ..Older::default()
        };
        let of = |account, demand: &Demand| exception(&older, account, demand);
        let pull_request = Demand::PullRequest(wanted);
        assert_eq!(of(WRITER, &pull_request), Some(Exception::Unknown));
        assert_eq!(of(ADMINISTRATOR, &pull_request), Some(Exception::Always));
        assert_eq!(of(WRITER, &Demand::NoForcePush), Some(Exception::Unknown));
        assert_eq!(of(WRITER, &Demand::ChosenPeople), Some(Exception::Always));
        let nobody_knows = Account::default();
        let people = of(nobody_knows, &Demand::ChosenPeople);
        assert_eq!(people, Some(Exception::Unknown));
        let outside = Account {
            can_push: Some(false),
            ..nobody_knows
        };
        assert_eq!(of(outside, &Demand::ChosenPeople), Some(Exception::Never));
    }
}
