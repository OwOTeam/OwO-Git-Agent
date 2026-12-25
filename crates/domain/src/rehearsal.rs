//! What a Git command will do, as two pictures of the history: before and
//! after. Each shows the files that are not staged, those that are, and the
//! commits. The interface moves from one to the other.

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::hidden::revealed;
use crate::history::Commit;
use crate::secrets::Kind;
use crate::submodule::{Step, Unpushed};

/// More than this cannot be followed with the eyes.
const MOST_COMMITS: usize = 40;

/// A branch or tag and where it points.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pointer {
    pub name: String,
    pub commit: String,
}

/// Everything about the commits at one moment.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moment {
    pub pointers: Vec<Pointer>,
    /// Commit that is checked out, and the branch if there is one.
    pub head: Option<String>,
    pub branch: Option<String>,
    /// Files that differ from the last commit: not staged yet, and staged.
    pub unstaged: Vec<Touched>,
    pub staged: Vec<Touched>,
    /// Tags with a text or a signature are objects of their own: which one,
    /// and the commit behind it.
    pub tags: HashMap<String, String>,
}

impl Moment {
    /// With the commits instead of the tags, as they are drawn. `origin/HEAD` is
    /// only another word for a branch, and must not keep a commit alive that the
    /// branch has left.
    pub fn to_commits(&self, tags: &HashMap<String, String>) -> Moment {
        let mut all = self.clone();
        let again = |name: &str| name.starts_with("refs/remotes/") && name.ends_with("/HEAD");
        all.pointers.retain(|pointer| !again(&pointer.name));
        for pointer in &mut all.pointers {
            if let Some(commit) = tags.get(&pointer.commit) {
                pointer.commit.clone_from(commit);
            }
        }
        all
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Dot {
    pub id: String,
    pub parents: Vec<String>,
    pub subject: String,
    /// The commit this one is a new version of, after a rebase for example.
    pub from: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Picture {
    /// Newest first.
    pub dots: Vec<Dot>,
    /// Only those that matter here.
    pub pointers: Vec<Pointer>,
    pub head: Option<String>,
    pub branch: Option<String>,
    /// The first ones, see `LISTED_FILES`.
    pub unstaged: Vec<Touched>,
    pub staged: Vec<Touched>,
    /// All of them. Older previews were kept without a number.
    #[serde(default)]
    pub unstaged_total: usize,
    #[serde(default)]
    pub staged_total: usize,
}

/// A preview is kept with the task and read again every second, so it lists no
/// more files than anybody looks at.
pub const LISTED_FILES: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Rehearsal {
    pub before: Picture,
    pub after: Picture,
    /// Files in the folder that will be different: a letter and the path. The
    /// first ones, see `LISTED_FILES`.
    pub files: Vec<Touched>,
    /// All of them, and how many of those are deleted.
    #[serde(default)]
    pub files_total: usize,
    #[serde(default)]
    pub deleted_total: usize,
    /// Tags that a push sends, replaces or deletes on the remote: a letter as
    /// for files, and the name. No picture shows them.
    #[serde(default)]
    pub tags: Vec<Touched>,
    /// Files that will be in conflict. Git then stops halfway.
    pub conflicts: Vec<String>,
    /// Why the command will fail, in the words of Git.
    pub fails: Option<String>,
    /// Why there are no pictures, as a word for the interface.
    pub unknown: Option<String>,
    /// None if nothing was found, or nothing is committed or pushed.
    #[serde(default)]
    pub secrets: Option<Traces>,
    /// Submodules that the project notes at another commit afterwards. Their
    /// folders stay as they are.
    #[serde(default)]
    pub submodules: Vec<Step>,
    /// After a push, others would look for commits that are only here.
    #[serde(default)]
    pub unpushed: Vec<Unpushed>,
}

impl Rehearsal {
    /// For showing it: names and words come from the project, or from an agent.
    #[must_use]
    pub fn revealed(mut self) -> Self {
        for picture in [&mut self.before, &mut self.after] {
            for dot in &mut picture.dots {
                dot.subject = revealed(&dot.subject);
            }
            for pointer in &mut picture.pointers {
                pointer.name = revealed(&pointer.name);
            }
            picture.branch = picture.branch.take().map(|branch| revealed(&branch));
            for file in picture.unstaged.iter_mut().chain(&mut picture.staged) {
                file.path = revealed(&file.path);
            }
        }
        for file in self.files.iter_mut().chain(&mut self.tags) {
            file.path = revealed(&file.path);
        }
        for path in &mut self.conflicts {
            *path = revealed(path);
        }
        for trace in self
            .secrets
            .iter_mut()
            .flat_map(|secrets| &mut secrets.places)
        {
            trace.path = revealed(&trace.path);
        }
        self.fails = self.fails.take().map(|why| revealed(&why));
        self
    }
}

/// What looks like a secret in what a command commits or pushes. Says where it
/// is, never what it is.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Traces {
    pub places: Vec<Trace>,
    /// Further ones that are not in the list.
    pub more: usize,
    /// Nobody could look. That is not the same as nothing found.
    pub failed: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Trace {
    pub path: String,
    /// None if the whole file is meant.
    pub line: Option<usize>,
    pub kind: Kind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Touched {
    pub kind: char,
    pub path: String,
}

/// Names whose commit is another one, new, or gone.
pub fn moved(before: &Moment, after: &Moment) -> HashSet<String> {
    let place = |moment: &Moment| -> HashMap<String, String> {
        let pairs = moment.pointers.iter();
        pairs
            .map(|pointer| (pointer.name.clone(), pointer.commit.clone()))
            .collect()
    };
    let (old, new) = (place(before), place(after));
    old.keys()
        .chain(new.keys())
        .filter(|name| old.get(*name) != new.get(*name))
        .cloned()
        .collect()
}

/// Draws both moments from the same commits, newest first. `commits` holds
/// everything that is reachable from the names that moved, down to where both
/// moments are the same.
pub fn draw(before: &Moment, after: &Moment, commits: &[Commit]) -> (Picture, Picture) {
    let commits = &commits[..commits.len().min(MOST_COMMITS)];
    let moved = moved(before, after);
    let known: HashMap<&str, &Commit> = commits.iter().map(|c| (c.id.as_str(), c)).collect();
    let reach = |moment: &Moment| -> HashSet<String> {
        // Also branches that stay where they are: a rebase only makes sense if
        // the place it goes to is there from the beginning.
        let mut open: Vec<String> = moment.head.iter().cloned().collect();
        open.extend(moment.pointers.iter().map(|p| p.commit.clone()));
        let mut seen = HashSet::new();
        while let Some(id) = open.pop() {
            if let Some(commit) = known.get(id.as_str())
                && seen.insert(id)
            {
                open.extend(commit.parents.iter().cloned());
            }
        }
        seen
    };
    let (old, new) = (reach(before), reach(after));
    let picture = |moment: &Moment, here: &HashSet<String>, origins: bool| {
        let dots = commits.iter().filter(|commit| here.contains(&commit.id));
        let pointers = moment.pointers.iter();
        Picture {
            dots: dots
                .map(|commit| Dot {
                    id: commit.id.clone(),
                    parents: commit.parents.clone(),
                    subject: commit.subject.clone(),
                    from: if origins && !old.contains(&commit.id) {
                        origin(commit, commits, &old)
                    } else {
                        None
                    },
                })
                .collect(),
            pointers: pointers
                .filter(|p| here.contains(&p.commit) || moved.contains(&p.name))
                .cloned()
                .collect(),
            head: moment.head.clone(),
            branch: moment.branch.clone(),
            unstaged: first(&moment.unstaged),
            staged: first(&moment.staged),
            unstaged_total: moment.unstaged.len(),
            staged_total: moment.staged.len(),
        }
    };
    (picture(before, &old, false), picture(after, &new, true))
}

fn first(files: &[Touched]) -> Vec<Touched> {
    files.iter().take(LISTED_FILES).cloned().collect()
}

impl Rehearsal {
    pub fn with_files(self, files: &[Touched]) -> Rehearsal {
        Rehearsal {
            files: first(files),
            files_total: files.len(),
            deleted_total: files.iter().filter(|file| file.kind == 'D').count(),
            ..self
        }
    }
}

/// A new version keeps its author and the time it was written.
fn origin(commit: &Commit, all: &[Commit], old: &HashSet<String>) -> Option<String> {
    // A merge is new, even if it was written in the same second.
    if commit.parents.len() > 1 {
        return None;
    }
    let same = |other: &&Commit| {
        old.contains(&other.id)
            && other.parents.len() < 2
            && other.date == commit.date
            && other.author == commit.author
    };
    let candidates: Vec<&Commit> = all.iter().filter(same).collect();
    let named = candidates.iter().find(|c| c.subject == commit.subject);
    let only = (candidates.len() == 1).then(|| candidates[0]);
    named.copied().or(only).map(|c| c.id.clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn commit(id: &str, parents: &[&str], date: &str) -> Commit {
        Commit {
            id: id.to_owned(),
            parents: parents.iter().map(|&p| p.to_owned()).collect(),
            author: "Ann".to_owned(),
            email: String::new(),
            date: date.to_owned(),
            refs: Vec::new(),
            subject: format!("at {date}"),
        }
    }

    fn at(branch: &str, commits: &[(&str, &str)]) -> Moment {
        let pointers = commits.iter().map(|&(name, commit)| Pointer {
            name: name.to_owned(),
            commit: commit.to_owned(),
        });
        let pointers: Vec<_> = pointers.collect();
        let own = pointers.iter().find(|p| p.name == branch);
        Moment {
            head: own.map(|p| p.commit.clone()),
            branch: Some(branch.to_owned()),
            pointers,
            ..Moment::default()
        }
    }

    fn ids(picture: &Picture) -> Vec<&str> {
        picture.dots.iter().map(|dot| dot.id.as_str()).collect()
    }

    #[test]
    fn a_rebase_shows_where_each_commit_went() {
        // base - m on main, base - t1 - t2 on topic, then t1' and t2' on m.
        let before = at("topic", &[("main", "m"), ("topic", "t2")]);
        let after = at("topic", &[("main", "m"), ("topic", "n2")]);
        let commits = [
            commit("n2", &["n1"], "3"),
            commit("n1", &["m"], "2"),
            commit("t2", &["t1"], "3"),
            commit("t1", &["base"], "2"),
            commit("m", &["base"], "4"),
            commit("base", &[], "1"),
        ];
        let (old, new) = draw(&before, &after, &commits);
        assert_eq!(ids(&old), ["t2", "t1", "m", "base"]);
        assert_eq!(ids(&new), ["n2", "n1", "m", "base"]);
        let from = |at: usize| new.dots[at].from.as_deref();
        assert_eq!((from(0), from(1), from(2)), (Some("t2"), Some("t1"), None));
    }

    #[test]
    fn a_deleted_branch_is_gone_afterwards() {
        let before = at("main", &[("main", "a"), ("old", "b")]);
        let after = at("main", &[("main", "a")]);
        let commits = [commit("b", &["a"], "2"), commit("a", &[], "1")];
        let (old, new) = draw(&before, &after, &commits);
        assert_eq!((ids(&old), ids(&new)), (vec!["b", "a"], vec!["a"]));
        assert_eq!((old.pointers.len(), new.pointers.len()), (2, 1));
    }

    #[test]
    fn a_merge_is_not_a_new_version_of_a_commit() {
        let before = at("main", &[("main", "a")]);
        let after = at("main", &[("main", "x")]);
        let commits = [
            commit("x", &["a", "b"], "1"),
            commit("b", &["o"], "2"),
            commit("a", &["o"], "1"),
        ];
        let (_, new) = draw(&before, &after, &commits);
        assert_eq!(new.dots[0].from, None);
    }
}
