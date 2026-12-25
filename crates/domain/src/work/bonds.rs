//! What two conversations have in common although no record says so, and
//! whether they get in each other's way right now.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use serde::Serialize;

use crate::board::Agent;

/// What so many conversations share says nothing about any two of them. The
/// list of changes is the usual example: everybody writes into it.
const COMMON: usize = 5;

/// A conversation, and all that can connect it with another one. What its
/// helpers did counts as its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reach {
    pub agent: Agent,
    pub id: String,
    /// It is worked on now.
    pub going: bool,
    pub branch: Option<String>,
    /// The files it changed, and when it did so for the first time, in seconds
    /// since 1970. A file is its work tree and the path inside of it.
    pub files: BTreeMap<(String, String), i64>,
    /// The ids of the cards it works on.
    pub cards: BTreeSet<String>,
    /// When something happened there, from its beginning to its end.
    pub moments: Vec<(i64, i64)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Party {
    pub agent: Agent,
    pub id: String,
}

/// What two conversations have in common. At least one of the lists is filled,
/// or the branch is named.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Bond {
    pub between: [Party; 2],
    /// Both are worked on now, and one can spoil what the other one does.
    pub clash: bool,
    /// Files that both changed in the same folder.
    pub files: Vec<String>,
    /// Files that each of them changed in a work tree of its own. Nobody is
    /// disturbed by it, but merging can lead to a conflict.
    pub apart: Vec<String>,
    pub branch: Option<String>,
    pub cards: Vec<String>,
}

impl Bond {
    /// How many reasons there are for it.
    fn weight(&self) -> usize {
        let branch = usize::from(self.branch.is_some());
        self.files.len() + self.apart.len() + self.cards.len() + branch
    }
}

/// Every two conversations with something in common: those that disturb each
/// other come first, then those with the most reasons. `usual` is the branch
/// that everybody starts from, which connects nobody.
pub fn bonds(reaches: &[Reach], usual: Option<&str>) -> Vec<Bond> {
    let mut paths: BTreeMap<&str, usize> = BTreeMap::new();
    let mut branches: BTreeMap<&str, usize> = BTreeMap::new();
    for reach in reaches {
        for path in reach.paths() {
            *paths.entry(path).or_default() += 1;
        }
        if let Some(branch) = reach.branch() {
            *branches.entry(branch).or_default() += 1;
        }
    }
    let is_rare = |count: Option<&usize>| count.is_some_and(|count| *count < COMMON);

    let mut found = Vec::new();
    for (at, one) in reaches.iter().enumerate() {
        for other in &reaches[at + 1..] {
            let together = one
                .files
                .keys()
                .filter(|file| other.files.contains_key(file));
            let together: BTreeSet<&str> = together.map(|(_, path)| &path[..]).collect();
            let branch = one.branch().filter(|name| other.branch() == Some(*name));
            let both_go = one.going && other.going;
            // A branch can only be checked out once. An agent that says it is
            // on the same one from another folder has moved on since then.
            let mix = both_go && branch.is_some() && one.shares_folder(other);
            let clash = both_go && !together.is_empty() || mix;

            let is_told = |path: &&str| is_rare(paths.get(path));
            let (own, others) = (one.paths(), other.paths());
            let apart = own.intersection(&others).copied();
            let apart = apart.filter(|path| !together.contains(path) && is_told(path));
            let apart = apart.map(str::to_owned).collect();
            let files = together.iter().filter(|path| both_go || is_told(path));
            let files = files.map(|path| (*path).to_owned()).collect();
            let branch = branch
                .filter(|name| mix || Some(*name) != usual && is_rare(branches.get(name)))
                .map(str::to_owned);
            let bond = Bond {
                between: [one.party(), other.party()],
                clash,
                files,
                apart,
                branch,
                cards: one.cards.intersection(&other.cards).cloned().collect(),
            };
            if bond.weight() > 0 {
                found.push(bond);
            }
        }
    }
    // Equal ones stay in the order they came in: the latest first.
    found.sort_by_key(|bond| (Reverse(bond.clash), Reverse(bond.weight())));
    found
}

impl Reach {
    pub(super) fn party(&self) -> Party {
        Party {
            agent: self.agent,
            id: self.id.clone(),
        }
    }

    fn paths(&self) -> BTreeSet<&str> {
        self.files.keys().map(|(_, path)| &path[..]).collect()
    }

    /// `HEAD` is what agents write when no branch is checked out.
    pub(super) fn branch(&self) -> Option<&str> {
        self.branch.as_deref().filter(|name| *name != "HEAD")
    }

    /// Whether both changed anything in the same work tree.
    fn shares_folder(&self, other: &Reach) -> bool {
        let folders: BTreeSet<&String> = other.files.keys().map(|(folder, _)| folder).collect();
        self.files
            .keys()
            .any(|(folder, _)| folders.contains(folder))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Files are written as `folder:path`.
    fn reach(id: &str, going: bool, branch: &str, files: &[&str]) -> Reach {
        let split = |file: &&str| {
            let (folder, path) = file.split_once(':').unwrap();
            ((folder.to_owned(), path.to_owned()), 0)
        };
        Reach {
            agent: Agent::Claude,
            id: id.to_owned(),
            going,
            branch: Some(branch.to_owned()),
            files: files.iter().map(split).collect(),
            cards: BTreeSet::new(),
            moments: Vec::new(),
        }
    }

    fn only(reaches: &[Reach]) -> Bond {
        let mut found = bonds(reaches, Some("main"));
        assert_eq!(found.len(), 1, "{found:?}");
        found.remove(0)
    }

    #[test]
    fn the_same_file_in_the_same_folder_is_a_clash_while_both_go_on() {
        let one = reach("a", true, "main", &["/p:a.rs", "/p:b.rs"]);
        let mut other = reach("b", true, "x", &["/p:a.rs"]);
        let bond = only(&[one.clone(), other.clone()]);
        assert!(bond.clash);
        assert_eq!((bond.files, bond.apart), (vec!["a.rs".to_owned()], vec![]));
        let names = bond.between.map(|party| party.id);
        assert_eq!(names, ["a", "b"]);

        other.going = false;
        let bond = only(&[one, other]);
        assert!(!bond.clash);
        assert_eq!(bond.files, ["a.rs"]);
    }

    #[test]
    fn work_trees_of_their_own_only_meet_when_merging() {
        let one = reach("a", true, "x", &["/p:a.rs"]);
        let other = reach("b", true, "y", &["/p/.trees/y:a.rs"]);
        let bond = only(&[one, other]);
        assert!(!bond.clash);
        assert_eq!((bond.files, bond.apart), (vec![], vec!["a.rs".to_owned()]));
        assert_eq!(bond.branch, None);
    }

    #[test]
    fn one_branch_is_a_clash_if_both_change_something_there() {
        let one = reach("a", true, "main", &["/p:a.rs"]);
        let other = reach("b", true, "main", &["/p:b.rs"]);
        let bond = only(&[one.clone(), other.clone()]);
        assert!(bond.clash);
        assert_eq!(bond.branch.as_deref(), Some("main"));

        // The usual branch connects nobody, and neither does no branch at all.
        let reader = reach("b", true, "main", &[]);
        assert_eq!(bonds(&[one.clone(), reader], Some("main")), []);
        let over = Reach {
            going: false,
            ..other
        };
        assert_eq!(bonds(&[one, over], Some("main")), []);
        let lost = |id| reach(id, true, "HEAD", &[]);
        assert_eq!(bonds(&[lost("a"), lost("b")], None), []);

        // Another branch does, but nobody is disturbed by one who only reads.
        let bond = only(&[
            reach("a", true, "x", &["/p:a.rs"]),
            reach("b", true, "x", &[]),
        ]);
        assert_eq!((bond.clash, bond.branch.as_deref()), (false, Some("x")));
        // One of them has left the branch since: it can only be checked out once.
        let one = reach("a", true, "x", &["/p:a.rs"]);
        let other = reach("b", true, "x", &["/q:b.rs"]);
        assert!(!only(&[one, other]).clash);
    }

    #[test]
    fn what_everybody_shares_connects_nobody() {
        let all = |going, branch: &str| -> Vec<Reach> {
            let ids = ["a", "b", "c", "d", "e"];
            let one = |id: &&str| reach(id, going, branch, &["/p:CHANGELOG.md"]);
            ids.iter().map(one).collect()
        };
        assert_eq!(bonds(&all(false, "x"), None), []);
        assert_eq!(bonds(&all(false, "x")[1..], None).len(), 6);
        // Now they do write over each other, however many they are.
        let found = bonds(&all(true, "main"), Some("main"));
        assert_eq!(found.len(), 10);
        assert!(
            found
                .iter()
                .all(|bond| bond.clash && !bond.files.is_empty())
        );
    }

    #[test]
    fn the_strongest_come_first() {
        let card = |mut reach: Reach, id: &str| {
            reach.cards.insert(id.to_owned());
            reach
        };
        let reaches = [
            card(reach("a", true, "main", &["/a:1", "/a:2", "/a:3"]), "k"),
            card(reach("b", true, "main", &["/b:1", "/b:2"]), "k"),
            card(reach("c", true, "main", &["/a:3"]), "k"),
        ];
        let found = bonds(&reaches, Some("main"));
        let told: Vec<String> = found
            .iter()
            .map(|bond| {
                format!(
                    "{}{} {}",
                    bond.between[0].id,
                    bond.between[1].id,
                    bond.weight()
                )
            })
            .collect();
        assert_eq!(told, ["ac 3", "ab 3", "bc 1"]);
        assert_eq!(found[2].cards, ["k"]);
    }
}
