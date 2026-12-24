//! What happened to the credit on one day, worked out from the answers of a
//! provider. Amounts are billionths of the currency, as in `quota`.

use serde::{Deserialize, Serialize};

/// What a provider said was left with one key in one currency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seen {
    /// Seconds since 1970.
    pub at: i64,
    pub provider: String,
    /// The id of the key, never the key.
    pub key: String,
    pub currency: String,
    /// `None` if the key was replaced. What follows can be another account.
    pub amount: Option<i64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Movement {
    /// The last amount before the day, or the first one on it.
    pub before: i64,
    pub after: i64,
    /// Everything it went down, also through other programs with that account.
    pub used: i64,
    /// Everything it went up.
    pub added: i64,
}

/// `seen` is about one purse, oldest first. An answer from before the day
/// counts as its beginning. `None` if nobody asked on that day.
pub fn movement(seen: &[(i64, Option<i64>)], from: i64, to: i64) -> Option<Movement> {
    let mut last = None;
    let mut day: Option<Movement> = None;
    for (at, amount) in seen {
        if *at >= to {
            break;
        }
        if let (Some(amount), true) = (*amount, *at >= from) {
            let before = last.unwrap_or(amount);
            let day = day.get_or_insert(Movement {
                before,
                after: amount,
                used: 0,
                added: 0,
            });
            day.after = amount;
            day.used += (before - amount).max(0);
            day.added += (amount - before).max(0);
        }
        last = *amount;
    }
    day
}

#[cfg(test)]
mod tests {
    use super::*;

    fn moved(seen: &[(i64, Option<i64>)]) -> Option<(i64, i64, i64, i64)> {
        let day = movement(seen, 100, 200)?;
        Some((day.before, day.after, day.used, day.added))
    }

    #[test]
    fn adds_up_what_was_used_and_paid_in() {
        let seen = [(90, Some(50)), (110, Some(45)), (120, Some(80))];
        assert_eq!(moved(&seen), Some((50, 80, 5, 35)));
        // Without an earlier answer the day begins with its own first one.
        assert_eq!(moved(&seen[1..]), Some((45, 80, 0, 35)));
        assert_eq!(moved(&[(150, Some(7))]), Some((7, 7, 0, 0)));
    }

    #[test]
    fn says_nothing_about_a_day_on_which_nobody_asked() {
        assert_eq!(moved(&[]), None);
        assert_eq!(moved(&[(99, Some(50)), (200, Some(40))]), None);
    }

    #[test]
    fn does_not_compare_two_accounts() {
        let seen = [
            (90, Some(50)),
            (110, Some(45)),
            (120, None),
            (130, Some(9)),
            (140, Some(8)),
        ];
        assert_eq!(moved(&seen), Some((50, 8, 6, 0)));
    }
}
