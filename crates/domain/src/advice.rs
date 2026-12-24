//! Decides between fast-forward, merge and rebase from facts, without a model.
//!
//! A model may explain the result in more words, but it never changes it.

use serde::{Deserialize, Serialize};

/// Facts about bringing `source` into the current branch.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Situation {
    /// Commits only the current branch has.
    pub ahead: u32,
    /// Commits only the source has.
    pub behind: u32,
    /// Commits a rebase would rewrite although another remote branch has them.
    pub published: u32,
    /// Merge commits a rebase would flatten.
    pub local_merges: u32,
    pub merge_conflicts: usize,
    pub rebase_conflicts: bool,
    /// The rebase could not be rehearsed to the end.
    pub rebase_unknown: bool,
    /// The current branch is the main line, such as `main`.
    pub on_main_line: bool,
    /// The source is the upstream of the current branch.
    pub source_is_upstream: bool,
    pub shares_history: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Strategy {
    Nothing,
    FastForward,
    Merge,
    Rebase,
}

/// Why a strategy was chosen. The interface has a sentence for each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Reason {
    AlreadyContained,
    NoLocalCommits,
    UnrelatedHistory,
    AlreadyPublished,
    WouldFlattenMerges,
    OnlyRebaseConflicts,
    OnlyMergeConflicts,
    ResolveOnce,
    RebaseNotRehearsed,
    MainLineKeepsBranches,
    KeepsHistoryLinear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Advice {
    pub strategy: Strategy,
    pub reason: Reason,
}

/// The first rule that applies wins. Rules that protect shared history come
/// before rules about convenience.
pub fn recommend(situation: &Situation) -> Advice {
    let advice = |strategy, reason| Advice { strategy, reason };
    let s = situation;
    let merge_conflicts = s.merge_conflicts > 0;

    if s.behind == 0 {
        return advice(Strategy::Nothing, Reason::AlreadyContained);
    }
    if !s.shares_history {
        return advice(Strategy::Merge, Reason::UnrelatedHistory);
    }
    if s.ahead == 0 {
        return advice(Strategy::FastForward, Reason::NoLocalCommits);
    }
    if s.published > 0 {
        return advice(Strategy::Merge, Reason::AlreadyPublished);
    }
    if s.local_merges > 0 {
        return advice(Strategy::Merge, Reason::WouldFlattenMerges);
    }
    if s.rebase_unknown {
        return advice(Strategy::Merge, Reason::RebaseNotRehearsed);
    }
    match (merge_conflicts, s.rebase_conflicts) {
        (false, true) => advice(Strategy::Merge, Reason::OnlyRebaseConflicts),
        (true, false) => advice(Strategy::Rebase, Reason::OnlyMergeConflicts),
        (true, true) => advice(Strategy::Merge, Reason::ResolveOnce),
        (false, false) if s.on_main_line && !s.source_is_upstream => {
            advice(Strategy::Merge, Reason::MainLineKeepsBranches)
        }
        (false, false) => advice(Strategy::Rebase, Reason::KeepsHistoryLinear),
    }
}

/// Usual names of the branch that others start from.
pub fn is_main_line(branch: &str) -> bool {
    matches!(branch, "main" | "master" | "trunk" | "develop" | "dev")
        || branch.starts_with("release/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diverged() -> Situation {
        Situation {
            ahead: 2,
            behind: 3,
            shares_history: true,
            ..Situation::default()
        }
    }

    fn check(situation: Situation, strategy: Strategy, reason: Reason) {
        assert_eq!(recommend(&situation), Advice { strategy, reason });
    }

    #[test]
    fn simple_cases_need_no_choice() {
        check(
            Situation {
                behind: 0,
                ..diverged()
            },
            Strategy::Nothing,
            Reason::AlreadyContained,
        );
        check(
            Situation {
                ahead: 0,
                ..diverged()
            },
            Strategy::FastForward,
            Reason::NoLocalCommits,
        );
    }

    #[test]
    fn shared_history_is_never_rewritten() {
        // Even though only the merge conflicts here.
        let situation = Situation {
            published: 1,
            merge_conflicts: 4,
            ..diverged()
        };
        check(situation, Strategy::Merge, Reason::AlreadyPublished);
        check(
            Situation {
                local_merges: 1,
                ..diverged()
            },
            Strategy::Merge,
            Reason::WouldFlattenMerges,
        );
    }

    #[test]
    fn conflicts_decide_when_history_is_private() {
        check(
            Situation {
                rebase_conflicts: true,
                ..diverged()
            },
            Strategy::Merge,
            Reason::OnlyRebaseConflicts,
        );
        check(
            Situation {
                merge_conflicts: 1,
                ..diverged()
            },
            Strategy::Rebase,
            Reason::OnlyMergeConflicts,
        );
        let both = Situation {
            merge_conflicts: 1,
            rebase_conflicts: true,
            ..diverged()
        };
        check(both, Strategy::Merge, Reason::ResolveOnce);
    }

    #[test]
    fn without_conflicts_the_branch_decides() {
        check(diverged(), Strategy::Rebase, Reason::KeepsHistoryLinear);
        let main = Situation {
            on_main_line: true,
            ..diverged()
        };
        check(main.clone(), Strategy::Merge, Reason::MainLineKeepsBranches);
        let pull = Situation {
            source_is_upstream: true,
            ..main
        };
        check(pull, Strategy::Rebase, Reason::KeepsHistoryLinear);
    }

    #[test]
    fn unknown_or_unrelated_history_falls_back_to_merge() {
        check(
            Situation {
                rebase_unknown: true,
                ..diverged()
            },
            Strategy::Merge,
            Reason::RebaseNotRehearsed,
        );
        check(
            Situation {
                shares_history: false,
                ..diverged()
            },
            Strategy::Merge,
            Reason::UnrelatedHistory,
        );
    }
}
