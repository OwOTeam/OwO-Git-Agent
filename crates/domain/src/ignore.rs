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

/// Names of folders that hold what was built or downloaded. Nobody looks for
/// projects there, and nobody misses them.
const GENERATED: [&str; 19] = [
    "node_modules",
    "target",
    "vendor",
    "dist",
    "build",
    "venv",
    ".venv",
    "__pycache__",
    ".pytest_cache",
    ".mypy_cache",
    ".ruff_cache",
    ".tox",
    ".gradle",
    ".next",
    ".nuxt",
    ".svelte-kit",
    ".turbo",
    ".parcel-cache",
    ".dart_tool",
];

/// Whether a folder with this name can be made again, as far as names tell.
pub fn is_generated(name: &str) -> bool {
    GENERATED.contains(&name)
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
    /// A folder with everything in it. There is a rule for each folder around
    /// a file, so this alone does not tell which one is meant.
    Folder,
}

/// A rule that could be added.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Offer {
    pub scope: Scope,
    /// Which folder it is about, as the project names it, with a slash at the
    /// end. The same folder has another rule in another file.
    pub folder: Option<String>,
    pub rule: String,
}

/// Possible rules for a file, or for a folder if `path` ends with a slash. They
/// are written for a file with rules in `folder`, which is empty at the top of
/// the project. Folders come last, from the outside in. Empty if there is
/// nothing that such a file could say about the path.
pub fn rules_for(path: &str, folder: &str) -> Vec<Offer> {
    let inside = match folder {
        "" => Some(path),
        _ => path
            .strip_prefix(folder)
            .and_then(|rest| rest.strip_prefix('/')),
    };
    let Some(inside) = inside else {
        return Vec::new();
    };
    let outside = path.len() - inside.len();
    let (around, name) = inside.split_at(inside.rfind('/').map_or(0, |end| end + 1));
    let mut rules = Vec::new();
    let mut offer = |scope, folder, rule| {
        rules.push(Offer {
            scope,
            folder,
            rule,
        });
    };
    if !name.is_empty() {
        offer(Scope::File, None, format!("/{}", literal(inside)));
    }
    // `.env` is a name and not an ending.
    if let Some((start, ending)) = name.rsplit_once('.')
        && !start.is_empty()
        && !ending.is_empty()
    {
        offer(Scope::Ending, None, format!("*.{}", literal(ending)));
    }
    for (slash, _) in around.match_indices('/') {
        let folder = path[..=outside + slash].to_owned();
        let rule = format!("/{}", literal(&around[..=slash]));
        offer(Scope::Folder, Some(folder), rule);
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
pub(crate) fn literal(name: &str) -> String {
    let mut text = String::new();
    for letter in name.chars() {
        match letter {
            '*' | '?' | '[' | '\\' => text.extend(['\\', letter]),
            // The end of a line would end the rule, and what is left of the
            // name would be a second one. This stands for any one letter.
            '\n' | '\r' => text.push('?'),
            _ => text.push(letter),
        }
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

    /// Every rule as text: what it covers, the folder it means, the rule.
    fn offers(path: &str, folder: &str) -> Vec<String> {
        let offers = rules_for(path, folder).into_iter();
        offers
            .map(
                |Offer {
                     scope,
                     folder,
                     rule,
                 }| match folder {
                    Some(folder) => format!("{scope:?} {folder} {rule}"),
                    None => format!("{scope:?} {rule}"),
                },
            )
            .collect()
    }

    #[test]
    fn writes_rules_of_different_reach() {
        assert_eq!(
            offers("a/b c/x[1].log", ""),
            [
                "File /a/b c/x\\[1].log",
                "Ending *.log",
                "Folder a/ /a/",
                "Folder a/b c/ /a/b c/"
            ]
        );
        assert_eq!(offers("a/b/x.log", "a/b"), ["File /x.log", "Ending *.log"]);
        assert_eq!(offers(".env", ""), ["File /.env"]);
        assert_eq!(offers("x ", ""), ["File /x\\ "]);
        assert!(offers("ab/x", "a").is_empty() && offers("a", "a").is_empty());
        assert_eq!(with_rule("", "/x"), "/x\n");
        assert_eq!(with_rule("a", "/x"), "a\n/x\n");
        assert_eq!(with_rule("a\r\n", "/x"), "a\r\n/x\r\n");
    }

    #[test]
    fn offers_each_folder_from_the_outside_in() {
        assert_eq!(
            offers("node_modules/x/deep/", ""),
            [
                "Folder node_modules/ /node_modules/",
                "Folder node_modules/x/ /node_modules/x/",
                "Folder node_modules/x/deep/ /node_modules/x/deep/"
            ]
        );
        // In a file further in, the same folder has a shorter rule, and what
        // is around that file cannot be named.
        assert_eq!(
            offers("a/b/c/x", "a"),
            ["File /b/c/x", "Folder a/b/ /b/", "Folder a/b/c/ /b/c/"]
        );
        assert_eq!(offers("a/b/", "a"), ["Folder a/b/ /b/"]);
        assert!(offers("a/b/", "a/b").is_empty() && offers("a/b/", "a/c").is_empty());
        // The folder is named as it is. Only the rule marks its letters.
        assert_eq!(
            offers("#a*/[b] /ä?\\/", ""),
            [
                "Folder #a*/ /#a\\*/",
                "Folder #a*/[b] / /#a\\*/\\[b] /",
                "Folder #a*/[b] /ä?\\/ /#a\\*/\\[b] /ä\\?\\\\/"
            ]
        );
        assert_eq!(offers("a\nb/", ""), ["Folder a\nb/ /a?b/"]);
    }

    #[test]
    fn knows_files_with_rules() {
        assert!(has_rules(".gitignore") && has_rules("a/b/.gitignore"));
        assert!(!has_rules("a.gitignore") && !has_rules(".gitignore/a"));
    }
}
