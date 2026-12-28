//! What is left of a subscription. Unlike credit, it is a share of a period
//! and comes back by itself.

use serde::{Deserialize, Serialize};

use crate::quota::Level;
use crate::usage::Paid;

/// Without a choice of the user: warn when a fifth is left.
const USUAL_THRESHOLD: u8 = 20;
/// Period lengths for which the user can reserve a share.
pub const FIVE_HOURS: i64 = 5 * 60;
pub const WEEK: i64 = 7 * 24 * 60;
pub const USUAL_KEEP_SESSION: u8 = 10;
pub const USUAL_KEEP_WEEK: u8 = 5;
pub const MAX_KEEP: u8 = 90;

/// One limit of a subscription, such as "per week".
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Window {
    /// Length of the period in minutes, if the provider says so.
    pub minutes: Option<i64>,
    /// What the provider calls it, where it is only for one model.
    pub scope: Option<String>,
    /// Percent.
    pub used: u8,
    /// Seconds since 1970.
    pub resets_at: Option<i64>,
}

impl Window {
    /// Whether both are about the same limit, at whatever time.
    pub fn is_same(&self, other: &Window) -> bool {
        self.minutes == other.minutes && self.scope == other.scope
    }

    /// Percent that is left at that moment. After the reset, all of it is.
    pub fn left(&self, now: i64) -> u8 {
        if self.resets_at.is_some_and(|at| at <= now) {
            return 100;
        }
        100 - self.used.min(100)
    }
}

/// What can be used beside the subscription once it is used up. The providers
/// say different things about it, and what is missing here is not known.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Credits {
    pub unlimited: bool,
    /// How many are left (Codex). They are not money: OpenAI gives no value.
    pub left: Option<String>,
    /// Spent in this period (Claude Code), in the smallest unit of `currency`.
    pub spent: Option<u64>,
    /// How much of it the user allows. Without it, nobody said so, which does
    /// not mean that there is no limit.
    pub cap: Option<u64>,
    /// Such as `USD`.
    pub currency: Option<String>,
}

/// Follows whether the subscription pays, or the credits beside it. For Go
/// readers: `Option<bool>` is a `*bool`, and `None` means that nobody knows.
#[derive(Debug, Clone, Copy, Default)]
pub struct Payer {
    /// Beyond the subscription, since the last numbers.
    beyond: Option<bool>,
    /// The agent itself has said so, not only the last look at the limits.
    is_told: bool,
    /// It has changed since, and nobody says at which request.
    is_mixed: bool,
}

impl Payer {
    /// `beyond` is what the last look at the limits said.
    pub fn new(beyond: Option<bool>) -> Self {
        Payer {
            beyond,
            ..Payer::default()
        }
    }

    pub fn told(&mut self, beyond: Option<bool>) {
        self.is_mixed |= beyond != self.beyond;
        self.beyond = beyond;
        self.is_told = true;
    }

    /// Who paid for what was used since the last time somebody asked.
    pub fn since_last(&mut self) -> Option<Paid> {
        let mixed = std::mem::take(&mut self.is_mixed);
        match self.beyond {
            _ if mixed => None,
            Some(true) if self.is_told => Some(Paid::Credits),
            Some(false) => Some(Paid::Plan),
            _ => None,
        }
    }
}

/// Whether a kind of subscription, as Codex calls it, belongs to one person. An
/// organisation can give the same address limits of its own.
pub fn is_personal(kind: &str) -> bool {
    matches!(kind, "free" | "go" | "plus" | "pro" | "prolite" | "promax")
}

/// What is kept about one subscription.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Plan {
    /// The user does not want to hear about it.
    pub off: bool,
    /// Percent that is left when the warning comes. Entered by the user.
    pub threshold: Option<u8>,
    pub windows: Vec<Window>,
    /// Only if there are some that can be used now. Kept in a second file, see
    /// ADR-0059.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub credits: Option<Credits>,
    /// Percent kept back for the user, in `plans.more.json` (ADR-0059).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_session: Option<u8>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_week: Option<u8>,
    /// Seconds since 1970, or zero.
    pub checked_at: i64,
}

impl Plan {
    pub fn threshold(&self) -> u8 {
        self.threshold.unwrap_or(USUAL_THRESHOLD)
    }

    pub fn keep_session(&self) -> u8 {
        self.keep_session.unwrap_or(USUAL_KEEP_SESSION)
    }

    pub fn keep_week(&self) -> u8 {
        self.keep_week.unwrap_or(USUAL_KEEP_WEEK)
    }

    /// Share kept back for this limit, only for five hours and a week.
    pub fn keep_for(&self, window: &Window) -> Option<u8> {
        match window.minutes {
            Some(FIVE_HOURS) => Some(self.keep_session()),
            Some(WEEK) => Some(self.keep_week()),
            _ => None,
        }
    }

    /// Whether what is left has reached the share kept back for the user.
    pub fn reached(&self, window: &Window, now: i64) -> Option<bool> {
        let keep = self.keep_for(window)?;
        Some(keep > 0 && window.scope.is_none() && window.left(now) <= keep)
    }

    /// Takes over some of the limits. The others stay as they were.
    pub fn update(&mut self, windows: &[Window]) {
        for window in windows {
            match self.windows.iter_mut().find(|old| old.is_same(window)) {
                Some(old) => old.clone_from(window),
                None => self.windows.push(window.clone()),
            }
        }
    }

    pub fn level(&self, window: &Window, now: i64) -> Level {
        match window.left(now) {
            0 => Level::Empty,
            left if left <= self.threshold() => Level::Low,
            _ => Level::Ok,
        }
    }

    /// Whether requests are paid with credits now. `None` if everything is used
    /// up and nobody has said that there are credits: something may be charged.
    pub fn is_beyond(&self, now: i64) -> Option<bool> {
        // A limit for one model says nothing about the others.
        let mut all = self.windows.iter().filter(|window| window.scope.is_none());
        if all.any(|window| window.left(now) == 0) {
            return self.credits.is_some().then_some(true);
        }
        Some(false)
    }
}

/// Short name of a limit period for agents.
pub fn period_name(minutes: Option<i64>) -> String {
    match minutes {
        Some(FIVE_HOURS) => "5h".to_owned(),
        Some(WEEK) => "week".to_owned(),
        Some(m) if m > 0 && m % (24 * 60) == 0 => format!("{}d", m / (24 * 60)),
        Some(m) if m > 0 && m % 60 == 0 => format!("{}h", m / 60),
        Some(m) if m > 0 => format!("{m}m"),
        _ => "unclear".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn window(used: u8, resets_at: Option<i64>) -> Window {
        Window {
            minutes: Some(300),
            scope: None,
            used,
            resets_at,
        }
    }

    #[test]
    fn warns_when_a_fifth_is_left() {
        let mut plan = Plan::default();
        assert_eq!(plan.level(&window(79, None), 0), Level::Ok);
        assert_eq!(plan.level(&window(80, None), 0), Level::Low);
        assert_eq!(plan.level(&window(100, None), 0), Level::Empty);
        plan.threshold = Some(50);
        assert_eq!(plan.level(&window(50, None), 0), Level::Low);
    }

    #[test]
    fn credits_pay_only_when_all_of_it_is_known() {
        let mut payer = Payer::new(Some(false));
        assert_eq!(payer.since_last(), Some(Paid::Plan));
        payer.told(Some(false));
        assert_eq!(payer.since_last(), Some(Paid::Plan));
        // Somewhere in between, it was used up.
        payer.told(Some(true));
        assert_eq!(payer.since_last(), None);
        assert_eq!(payer.since_last(), Some(Paid::Credits));
        payer.told(None);
        assert_eq!((payer.since_last(), payer.since_last()), (None, None));
        // An old look alone does not say that something was charged.
        let mut payer = Payer::new(Some(true));
        assert_eq!(payer.since_last(), None);
        payer.told(Some(true));
        assert_eq!(payer.since_last(), Some(Paid::Credits));
        // Everything was used up, and nobody knew about credits.
        assert_eq!(Payer::new(None).since_last(), None);
    }

    #[test]
    fn credits_follow_when_a_limit_for_everything_is_used_up() {
        let mut plan = Plan {
            windows: vec![window(100, Some(1_000))],
            ..Plan::default()
        };
        // Not said is not the same as none.
        assert_eq!(plan.is_beyond(0), None);
        plan.credits = Some(Credits::default());
        assert_eq!(plan.is_beyond(0), Some(true));
        assert_eq!(plan.is_beyond(1_000), Some(false));
        plan.windows[0].scope = Some("Opus".into());
        assert_eq!(plan.is_beyond(0), Some(false));
    }

    #[test]
    fn knows_which_subscriptions_belong_to_one_person() {
        assert!(["free", "plus", "pro"].into_iter().all(is_personal));
        let shared = ["team", "business", "edu_plus", "unknown", ""];
        assert!(!shared.into_iter().any(is_personal));
    }

    #[test]
    fn news_about_one_limit_leaves_the_others_alone() {
        let model = |used| Window {
            scope: Some("Mini".into()),
            ..window(used, None)
        };
        let mut plan = Plan {
            windows: vec![window(10, None), model(20)],
            ..Plan::default()
        };
        plan.update(&[model(25)]);
        assert_eq!(plan.windows, [window(10, None), model(25)]);
        let week = Window {
            minutes: Some(10_080),
            ..window(5, None)
        };
        plan.update(std::slice::from_ref(&week));
        assert_eq!(plan.windows, [window(10, None), model(25), week]);
    }

    #[test]
    fn everything_is_back_after_the_reset() {
        let window = window(100, Some(1_000));
        assert_eq!((window.left(999), window.left(1_000)), (0, 100));
        assert_eq!(Plan::default().level(&window, 1_000), Level::Ok);
    }

    #[test]
    fn keeps_a_share_only_for_five_hours_and_a_week() {
        let mut plan = Plan::default();
        assert_eq!((plan.keep_session(), plan.keep_week()), (10, 5));
        let five = window(90, Some(1_000));
        assert_eq!(
            (plan.keep_for(&five), plan.reached(&five, 0)),
            (Some(10), Some(true))
        );
        assert_eq!(plan.reached(&window(89, Some(1_000)), 0), Some(false));
        assert_eq!(plan.reached(&five, 1_000), Some(false));

        let week = Window {
            minutes: Some(WEEK),
            ..window(95, None)
        };
        assert_eq!(
            (plan.keep_for(&week), plan.reached(&week, 0)),
            (Some(5), Some(true))
        );

        let month = Window {
            minutes: Some(43_200),
            ..window(99, None)
        };
        assert_eq!(
            (plan.keep_for(&month), plan.reached(&month, 0)),
            (None, None)
        );
        let unknown = Window {
            minutes: None,
            ..window(99, None)
        };
        assert_eq!(
            (plan.keep_for(&unknown), plan.reached(&unknown, 0)),
            (None, None)
        );

        let scoped = Window {
            scope: Some("Mini".into()),
            ..five
        };
        assert_eq!(plan.reached(&scoped, 0), Some(false));
        plan.keep_session = Some(0);
        assert_eq!(plan.reached(&window(95, None), 0), Some(false));
        assert_eq!(plan.reached(&window(100, None), 0), Some(false));
        plan.keep_week = Some(25);
        assert_eq!(
            plan.reached(
                &Window {
                    minutes: Some(WEEK),
                    ..window(75, None)
                },
                0
            ),
            Some(true)
        );
        assert_eq!(period_name(Some(FIVE_HOURS)), "5h");
        assert_eq!(period_name(Some(WEEK)), "week");
        assert_eq!(period_name(Some(43_200)), "30d");
        assert_eq!(period_name(Some(60)), "1h");
        assert_eq!(period_name(Some(45)), "45m");
        assert_eq!(period_name(Some(0)), "unclear");
        assert_eq!(period_name(None), "unclear");
    }
}
