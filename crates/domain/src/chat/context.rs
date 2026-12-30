use serde::{Deserialize, Serialize};

/// Parts that can be told apart using the counts the model returned.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContextBreakdown {
    pub looked_up: u64,
    pub conversation: u64,
    pub base: u64,
    pub other: u64,
}

impl ContextBreakdown {
    pub fn from_counts(
        input: u64,
        output: u64,
        first: Option<u64>,
        base: Option<u64>,
        omitted: usize,
    ) -> Option<Self> {
        let total = input.checked_add(output)?;
        let mut parts = Self {
            other: total,
            ..Self::default()
        };
        let Some(first) = first.filter(|first| *first <= input) else {
            return Some(parts);
        };
        parts.looked_up = input - first;
        if let Some(base) = base.filter(|base| *base <= first) {
            parts.base = base;
            if omitted == 0 {
                parts.conversation = first - base + output;
            }
        }
        parts.other = total - parts.looked_up - parts.base - parts.conversation;
        Some(parts)
    }

    pub fn accounts_for(&self, total: u64) -> bool {
        self.looked_up
            .checked_add(self.conversation)
            .and_then(|sum| sum.checked_add(self.base))
            .and_then(|sum| sum.checked_add(self.other))
            == Some(total)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_parts_always_account_for_every_reported_token() {
        let counts = [0, 1, 2, 8, 63, 512, 16_000, u64::MAX - 1, u64::MAX];
        let optional = [None].into_iter().chain(counts.into_iter().map(Some));
        for input in counts {
            for output in counts {
                for first in optional.clone() {
                    for base in optional.clone() {
                        for omitted in [0, 1, 50] {
                            let parts =
                                ContextBreakdown::from_counts(input, output, first, base, omitted);
                            assert_eq!(parts.is_some(), input.checked_add(output).is_some());
                            if let Some(parts) = parts {
                                assert!(parts.accounts_for(input + output));
                            }
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn keeps_only_the_parts_that_can_be_compared() {
        let parts = |first, base, omitted| {
            let parts = ContextBreakdown::from_counts(200, 30, first, base, omitted).unwrap();
            [parts.looked_up, parts.conversation, parts.base, parts.other]
        };
        assert_eq!(parts(Some(150), Some(100), 0), [50, 80, 100, 0]);
        assert_eq!(parts(Some(150), Some(100), 2), [50, 0, 100, 80]);
        assert_eq!(parts(Some(150), None, 0), [50, 0, 0, 180]);
        assert_eq!(parts(Some(150), Some(160), 0), [50, 0, 0, 180]);
        assert_eq!(parts(Some(210), Some(100), 0), [0, 0, 0, 230]);
        assert_eq!(parts(None, Some(100), 0), [0, 0, 0, 230]);
    }
}
