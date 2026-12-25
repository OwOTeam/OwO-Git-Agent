//! Finds the commits an agent made in what `git commit` answered.

/// The ids Git names, such as `1a2b3c4` in `[main 1a2b3c4] Fix it`. Whether
/// they exist in the project has to be checked: any text can look like this.
pub fn made(command: &str, output: &str) -> Vec<String> {
    if !command.contains("git") {
        return Vec::new();
    }
    let mut found: Vec<String> = Vec::new();
    for line in output.lines() {
        // The words before the id are a branch, or a translated note.
        let id = line
            .strip_prefix('[')
            .and_then(|rest| rest.split_once("] "))
            .and_then(|(place, _)| place.rsplit_once(' '))
            .map(|(_, id)| id);
        if let Some(id) = id.filter(|id| is_id(id))
            && !found.iter().any(|known| known == id)
        {
            found.push(id.to_owned());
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
        assert_eq!(
            made("git add . && git commit -m x", output),
            ["1a2b3c4", "0011223", "abcdef0"]
        );
    }

    #[test]
    fn other_brackets_are_no_commits() {
        let output = "[main] x\n[1/3 passed] ok\n[main 1a2b3c] short\n[WIP deadline] x\n  [main 1a2b3c4] x\n";
        assert_eq!(made("git log", output), Vec::<String>::new());
        assert_eq!(made("cat notes", "[main 1a2b3c4] x"), Vec::<String>::new());
    }
}
