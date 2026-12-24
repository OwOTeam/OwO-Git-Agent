//! Which files Git leaves out, and which rule is the reason. Whether a rule
//! fits is always decided by Git itself.

use serde::Serialize;

/// The rule that decides about a path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reason {
    pub path: String,
    /// The file with the rule, as Git names it.
    pub source: String,
    pub line: u32,
    /// Begins with `!` if it takes the path back in.
    pub rule: String,
}

/// Reads `git check-ignore -z --verbose`: four fields for every path.
pub fn parse_reasons(output: &str) -> Vec<Reason> {
    let fields: Vec<&str> = output.split('\0').collect();
    let (reasons, _) = fields.as_chunks::<4>();
    reasons
        .iter()
        .filter(|[source, ..]| !source.is_empty())
        .map(|[source, line, rule, path]| Reason {
            source: (*source).to_owned(),
            line: line.parse().unwrap_or(0),
            rule: (*rule).to_owned(),
            path: (*path).to_owned(),
        })
        .collect()
}

/// Reads a list of `git ls-files --ignored --directory -z`. Folders end with a
/// slash. Git also names what is inside of some of them, which says nothing
/// new.
pub fn parse_ignored(output: &str) -> Vec<String> {
    let mut names: Vec<&str> = output.split('\0').filter(|name| !name.is_empty()).collect();
    // A folder comes right before everything in it.
    names.sort_unstable();
    let mut kept: Vec<String> = Vec::new();
    for name in names {
        let inside = kept
            .last()
            .is_some_and(|folder| folder.ends_with('/') && name.starts_with(folder.as_str()));
        if !inside {
            kept.push(name.to_owned());
        }
    }
    kept
}

/// How much a new rule covers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Scope {
    File,
    /// All files with the same ending.
    Ending,
    /// The folder the file is in, with everything in it.
    Folder,
}

/// Possible rules for a file, written for a file with rules in `folder`, which
/// is empty at the top of the project. Empty if the file is not below it.
pub fn rules_for(path: &str, folder: &str) -> Vec<(Scope, String)> {
    let inside = match folder {
        "" => Some(path),
        _ => path
            .strip_prefix(folder)
            .and_then(|rest| rest.strip_prefix('/')),
    };
    let Some(inside) = inside.filter(|inside| !inside.is_empty()) else {
        return Vec::new();
    };
    let mut rules = vec![(Scope::File, format!("/{}", literal(inside)))];
    let (around, name) = inside.rsplit_once('/').unwrap_or(("", inside));
    // `.env` is a name and not an ending.
    if let Some((start, ending)) = name.rsplit_once('.')
        && !start.is_empty()
        && !ending.is_empty()
    {
        rules.push((Scope::Ending, format!("*.{}", literal(ending))));
    }
    if !around.is_empty() {
        rules.push((Scope::Folder, format!("/{}/", literal(around))));
    }
    rules
}

/// The text of a file with one more rule at its end.
pub fn with_rule(text: &str, rule: &str) -> String {
    let line = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let gap = if text.is_empty() || text.ends_with('\n') {
        ""
    } else {
        line
    };
    format!("{text}{gap}{rule}{line}")
}

/// Marks what would otherwise be a pattern.
fn literal(name: &str) -> String {
    let mut text = String::new();
    for letter in name.chars() {
        if matches!(letter, '*' | '?' | '[' | '\\') {
            text.push('\\');
        }
        text.push(letter);
    }
    // Git ignores spaces at the end unless they are marked.
    if text.ends_with(' ') {
        text.pop();
        text.push_str("\\ ");
    }
    text
}

/// Whether this is a file with rules for the folder it is in.
pub fn has_rules(path: &str) -> bool {
    path.rsplit('/').next() == Some(".gitignore")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_reasons_of_git() {
        let output = ".gitignore\u{0}3\u{0}.env\u{0}.env\u{0}\u{0}\u{0}\u{0}logs/\u{0}\
                      a b/.gitignore\u{0}12\u{0}!*.log\u{0}a b/new\nline.log\u{0}";
        let reasons = parse_reasons(output);
        assert_eq!(reasons.len(), 2);
        assert_eq!((reasons[0].line, reasons[0].path.as_str()), (3, ".env"));
        assert_eq!(reasons[1].source, "a b/.gitignore");
        assert_eq!(reasons[1].rule, "!*.log");
        assert_eq!(reasons[1].path, "a b/new\nline.log");
        assert!(parse_reasons("").is_empty());
    }

    #[test]
    fn a_folder_stands_for_what_is_in_it() {
        let list = "b/\u{0}b/.gitignore\u{0}b/x/\u{0}b.txt\u{0}a/c/1.log\u{0}b-2/\u{0}";
        assert_eq!(
            parse_ignored(list),
            ["a/c/1.log", "b-2/", "b.txt", "b/"].map(str::to_owned)
        );
    }

    #[test]
    fn writes_rules_of_different_reach() {
        use Scope::{Ending, File, Folder};
        let rules = |path, folder| {
            let rules = rules_for(path, folder);
            rules
                .into_iter()
                .map(|(scope, rule)| (scope, rule.leak() as &str))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            rules("a/b c/x[1].log", ""),
            [
                (File, "/a/b c/x\\[1].log"),
                (Ending, "*.log"),
                (Folder, "/a/b c/")
            ]
        );
        assert_eq!(
            rules("a/b/x.log", "a/b"),
            [(File, "/x.log"), (Ending, "*.log")]
        );
        assert_eq!(rules(".env", ""), [(File, "/.env")]);
        assert_eq!(rules("x ", ""), [(File, "/x\\ ")]);
        assert!(rules("ab/x", "a").is_empty() && rules("a", "a").is_empty());
        assert_eq!(with_rule("", "/x"), "/x\n");
        assert_eq!(with_rule("a", "/x"), "a\n/x\n");
        assert_eq!(with_rule("a\r\n", "/x"), "a\r\n/x\r\n");
    }

    #[test]
    fn knows_files_with_rules() {
        assert!(has_rules(".gitignore") && has_rules("a/b/.gitignore"));
        assert!(!has_rules("a.gitignore") && !has_rules(".gitignore/a"));
    }
}
