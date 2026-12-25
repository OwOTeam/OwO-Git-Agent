//! Finds the commits an agent made in what `git commit` answered.

/// A commit as Git names it, for example in `[main 1a2b3c4] Fix it`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Made {
    pub commit: String,
    /// `None` if no branch was checked out.
    pub branch: Option<String>,
}

/// Whether they exist in the project has to be checked: any text can look like
/// this.
pub fn made(command: &str, output: &str) -> Vec<Made> {
    if !command.contains("git") {
        return Vec::new();
    }
    let mut found: Vec<Made> = Vec::new();
    for line in output.lines() {
        // The words before the id are a branch, or a translated note.
        let made = line
            .strip_prefix('[')
            .and_then(|rest| rest.split_once("] "))
            .and_then(|(place, _)| place.rsplit_once(' '));
        if let Some((place, id)) = made.filter(|(_, id)| is_id(id))
            && !found.iter().any(|known| known.commit == id)
        {
            // The first commit of all has a note behind the name. A name has no
            // spaces, so any other words say that there is no branch.
            let name = place.split_once(" (").map_or(place, |(name, _)| name);
            found.push(Made {
                commit: id.to_owned(),
                branch: (!name.contains(' ')).then(|| name.to_owned()),
            });
        }
    }
    found
}

fn is_id(text: &str) -> bool {
    (7..=64).contains(&text.len())
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_answer_of_git() {
        let output = "[main 1a2b3c4] fix: sort the list\n 2 files changed\n\
            [feature/x (root-commit) 0011223] start\n[分离头指针 abcdef0] 修\n\
            [main 1a2b3c4] fix: sort the list\n";
        let found = made("git add . && git commit -m x", output);
        let found: Vec<_> = found
            .iter()
            .map(|one| (&one.commit[..], one.branch.as_deref()))
            .collect();
        // In other languages, a commit without a branch can look like one with it.
        let wanted = [
            ("1a2b3c4", Some("main")),
            ("0011223", Some("feature/x")),
            ("abcdef0", Some("分离头指针")),
        ];
        assert_eq!(found, wanted);
        let apart = made("git commit", "[detached HEAD 1a2b3c4] x");
        assert_eq!(apart[0].branch, None);
    }

    #[test]
    fn other_brackets_are_no_commits() {
        let output = "[main] x\n[1/3 passed] ok\n[main 1a2b3c] short\n[WIP deadline] x\n  [main 1a2b3c4] x\n";
        assert!(made("git log", output).is_empty());
        assert!(made("cat notes", "[main 1a2b3c4] x").is_empty());
    }
}
