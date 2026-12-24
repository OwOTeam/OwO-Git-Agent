//! How much credit is left with a provider, and when to say so. Amounts are
//! billionths of the currency, as in `prices`.

use serde::{Deserialize, Serialize};

/// Without a choice of the user: warn when a fifth is left.
const PART: i64 = 5;

/// An amount as a provider reported it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Balance {
    pub amount: i64,
    /// Such as `CNY`.
    pub currency: String,
}

/// What is kept about one provider.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Quota {
    /// The user does not want to hear about it.
    pub off: bool,
    /// Entered by the user. Otherwise it is `first`.
    pub start: Option<i64>,
    /// Entered by the user. Otherwise it is a part of the start.
    pub threshold: Option<i64>,
    /// When the start was entered, in seconds since 1970. What was used before
    /// does not count.
    pub since: i64,
    /// The first amount that was seen, or the highest one after paying in.
    pub first: Option<Balance>,
    pub last: Option<Balance>,
    pub checked_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Ok,
    Low,
    Empty,
}

impl Quota {
    /// Remembers what a provider answered.
    pub fn see(&mut self, seen: Balance, at: i64) {
        let more = self
            .first
            .as_ref()
            .is_none_or(|first| first.currency != seen.currency || seen.amount > first.amount);
        if more {
            self.first = Some(seen.clone());
        }
        self.last = Some(seen);
        self.checked_at = at;
    }

    pub fn start(&self) -> Option<i64> {
        let first = self.first.as_ref().map(|first| first.amount);
        self.start.or(first)
    }

    pub fn threshold(&self) -> Option<i64> {
        self.threshold.or_else(|| Some(self.start()? / PART))
    }

    pub fn level(&self, left: i64) -> Level {
        if left <= 0 {
            Level::Empty
        } else if self.threshold().is_some_and(|threshold| left <= threshold) {
            Level::Low
        } else {
            Level::Ok
        }
    }
}

/// Reads `110.00` exactly. A number with a point would lose something.
pub fn read_amount(text: &str) -> Option<i64> {
    let (minus, digits) = match text.trim().strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text.trim()),
    };
    let (whole, part) = digits.split_once('.').unwrap_or((digits, ""));
    let numbers = |text: &str| text.bytes().all(|byte| byte.is_ascii_digit());
    if whole.is_empty() || !numbers(whole) || !numbers(part) {
        return None;
    }
    let part = &format!("{part:0<9}")[..9];
    let whole: i64 = whole.parse().ok()?;
    let amount = whole
        .checked_mul(1_000_000_000)?
        .checked_add(part.parse().ok()?)?;
    Some(if minus { -amount } else { amount })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: i64 = 1_000_000_000;

    fn yuan(amount: i64) -> Balance {
        Balance {
            amount: amount * ONE,
            currency: "CNY".to_owned(),
        }
    }

    #[test]
    fn reads_amounts_exactly() {
        assert_eq!(read_amount("110.00"), Some(110 * ONE));
        assert_eq!(read_amount("0.1"), Some(ONE / 10));
        assert_eq!(read_amount("-3.000000001"), Some(-3 * ONE - 1));
        assert_eq!(read_amount("7"), Some(7 * ONE));
        for wrong in ["", ".", "1,5", "1e9", "99999999999999999999"] {
            assert_eq!(read_amount(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn begins_with_what_was_seen_first_and_warns_at_a_fifth() {
        let mut quota = Quota::default();
        assert_eq!((quota.start(), quota.threshold()), (None, None));
        quota.see(yuan(50), 1);
        quota.see(yuan(30), 2);
        assert_eq!(quota.start(), Some(50 * ONE));
        assert_eq!(quota.level(30 * ONE), Level::Ok);
        assert_eq!(quota.level(10 * ONE), Level::Low);
        assert_eq!(quota.level(0), Level::Empty);
        // Somebody paid in: that is the new beginning.
        quota.see(yuan(80), 3);
        assert_eq!(quota.start(), Some(80 * ONE));
        // What the user entered stays.
        quota.start = Some(100 * ONE);
        quota.threshold = Some(40 * ONE);
        quota.see(yuan(200), 4);
        assert_eq!(
            (quota.start(), quota.threshold()),
            (Some(100 * ONE), Some(40 * ONE))
        );
    }
}
