//! What is left of a subscription. Unlike credit, it is a share of a period
//! and comes back by itself.

use serde::{Deserialize, Serialize};

use crate::quota::Level;

/// Without a choice of the user: warn when a fifth is left.
const USUAL_THRESHOLD: u8 = 20;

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
    /// Seconds since 1970, or zero.
    pub checked_at: i64,
}

impl Plan {
    pub fn threshold(&self) -> u8 {
        self.threshold.unwrap_or(USUAL_THRESHOLD)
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
}
