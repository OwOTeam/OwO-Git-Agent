//! What is needed from where on, for lock files that say what every package
//! needs but not what it is there for.

/// Everything that is needed by the entries at the start, these included.
/// `needs` has the places of what every entry needs.
pub(super) fn reach(start: Vec<usize>, needs: &[Vec<usize>]) -> Vec<bool> {
    let mut seen = vec![false; needs.len()];
    let mut open = start;
    while let Some(at) = open.pop() {
        if !seen[at] {
            seen[at] = true;
            open.extend(&needs[at]);
        }
    }
    seen
}

/// The ways into the packages of others.
pub(super) struct Uses {
    pub for_use: Vec<bool>,
    pub for_dev: Vec<bool>,
    /// Nothing is missing that could need a package, too.
    pub complete: bool,
}

impl Uses {
    pub fn only_dev(&self, at: usize) -> Option<bool> {
        if self.for_use[at] {
            Some(false)
        } else if self.for_dev[at] && self.complete {
            Some(true)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn follows_every_way_once() {
        // 0 → 1 → 2 → 0 is a ring, and nobody needs 3.
        let needs = vec![vec![1], vec![2], vec![0], vec![2]];
        assert_eq!(reach(vec![1], &needs), [true, true, true, false]);
        assert_eq!(reach(Vec::new(), &needs), [false; 4]);
    }

    #[test]
    fn says_only_what_is_certain() {
        let mut uses = Uses {
            for_use: vec![true, false, false],
            for_dev: vec![true, true, false],
            complete: true,
        };
        let all = |uses: &Uses| [0, 1, 2].map(|at| uses.only_dev(at));
        assert_eq!(all(&uses), [Some(false), Some(true), None]);
        uses.complete = false;
        assert_eq!(all(&uses), [Some(false), None, None]);
    }
}
