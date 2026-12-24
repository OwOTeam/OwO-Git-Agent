//! Files that belong to this computer and not to the project.

use super::Git;
use crate::error::Result;

impl Git {
    /// Keeps Git from seeing these paths, or lets it see them again. The rules
    /// are in `info/exclude`: they are never committed, and they also count in
    /// every worktree of the project.
    pub async fn hide(&self, paths: &[String], hidden: bool) -> Result<()> {
        let args = ["rev-parse", "--git-path", "info/exclude"];
        let file = self.path().join(self.line(&args).await?);
        let old = match tokio::fs::read(&file).await {
            Ok(old) => old,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        let new = with_rules(&old, paths, hidden);
        if new != old {
            if let Some(folder) = file.parent() {
                tokio::fs::create_dir_all(folder).await?;
            }
            tokio::fs::write(&file, new).await?;
        }
        Ok(())
    }
}

/// Everything else stays as it is, also what is not UTF-8.
fn with_rules(old: &[u8], paths: &[String], hidden: bool) -> Vec<u8> {
    let rules: Vec<String> = paths.iter().map(|path| format!("/{path}")).collect();
    let is = |line: &[u8], rule: &String| line.trim_ascii_end() == rule.as_bytes();
    let lines = old.split_inclusive(|byte| *byte == b'\n');
    if !hidden {
        let others = lines.filter(|line| !rules.iter().any(|rule| is(line, rule)));
        return others.flatten().copied().collect();
    }
    let mut new = old.to_vec();
    for rule in &rules {
        if lines.clone().any(|line| is(line, rule)) {
            continue;
        }
        if !new.is_empty() && !new.ends_with(b"\n") {
            new.push(b'\n');
        }
        new.extend_from_slice(rule.as_bytes());
        new.push(b'\n');
    }
    new
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rules_come_and_go_and_the_rest_stays() {
        let paths = ["a/b".to_owned(), "c".to_owned()];
        let old = b"# mine\r\n*.log\n/c\n\xff".to_vec();
        let new = with_rules(&old, &paths, true);
        assert_eq!(new, b"# mine\r\n*.log\n/c\n\xff\n/a/b\n");
        assert_eq!(with_rules(&new, &paths, true), new);
        assert_eq!(with_rules(&new, &paths, false), b"# mine\r\n*.log\n\xff\n");
        assert_eq!(with_rules(b"", &paths, true), b"/a/b\n/c\n");
    }
}
