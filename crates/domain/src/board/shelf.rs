//! Finds the files in which a project keeps plans and to-do lists.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Every box is a piece of work of its own.
    List,
    /// The boxes are steps of one piece of work.
    Plan,
}

/// A file that can be on the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Candidate {
    pub path: String,
    pub kind: Kind,
    /// Read without being asked for. The others wait until the user picks them.
    pub usual: bool,
}

/// Finds the plans among the files of a project.
pub fn candidates(paths: &[String]) -> Vec<Candidate> {
    let texts: Vec<(&String, String, String, bool)> = paths
        .iter()
        .filter_map(|path| {
            let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
            let (name, translated) = names(file)?;
            Some((path, folder.to_lowercase(), name, translated))
        })
        .collect();
    let found = texts.iter().filter_map(|(path, folder, name, translated)| {
        // `PLAN.zh-CN.md` says the same as `PLAN.md`.
        let original = |other: &&(&String, String, String, bool)| {
            !other.3 && other.1 == *folder && other.2 == *name
        };
        if *translated && texts.iter().any(|other| original(&other)) {
            return None;
        }
        let first = name.split(['-', '_', ' ', '.']).next().unwrap_or_default();
        let kind = match first {
            "todo" | "todos" | "backlog" | "tasks" => Some(Kind::List),
            "plan" | "plans" | "roadmap" => Some(Kind::Plan),
            _ => None,
        };
        let among_plans = folder.split('/').any(|part| part == "plans");
        let near = matches!(folder.as_str(), "" | "docs" | "doc");
        Some(Candidate {
            path: (*path).clone(),
            usual: near && kind.is_some() && name == first,
            kind: kind.or(among_plans.then_some(Kind::Plan))?,
        })
    });
    let mut found: Vec<Candidate> = found.collect();
    found.sort_by_key(|file| (!file.usual, file.path.to_lowercase()));
    found
}

/// `plan` of `PLAN.zh-CN.md`, and whether a language follows it.
fn names(file: &str) -> Option<(String, bool)> {
    let lower = file.to_lowercase();
    let stem = lower
        .strip_suffix(".md")
        .or_else(|| lower.strip_suffix(".markdown"))
        .or_else(|| lower.strip_suffix(".txt"))?;
    let is_language = |part: &str| {
        let main = part.split(['-', '_']).next().unwrap_or_default();
        main.len() == 2 && part.len() <= 7 && main.bytes().all(|byte| byte.is_ascii_lowercase())
    };
    match stem.rsplit_once('.') {
        Some((name, part)) if is_language(part) => Some((name.to_owned(), true)),
        _ => Some((stem.to_owned(), false)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_plans_by_name_and_place() {
        let all: Vec<String> = [
            "README.md",
            "docs/PLAN.md",
            "docs/PLAN.zh-CN.md",
            "docs/plans/2026-12-24-window.md",
            "docs/superpowers/plans/x.md",
            "Todo.md",
            "web/TODO.md",
            "docs/plan-b.md",
            "docs/roadmap.de.md",
            "src/plan.rs",
            "docs/planning-meeting.md",
            "backlog.txt",
        ]
        .map(str::to_owned)
        .to_vec();
        let found = candidates(&all);
        let usual = |usual| {
            let fits = found.iter().filter(move |file| file.usual == usual);
            fits.map(|file| file.path.as_str()).collect::<Vec<_>>()
        };
        assert_eq!(
            usual(true),
            [
                "backlog.txt",
                "docs/PLAN.md",
                "docs/roadmap.de.md",
                "Todo.md"
            ]
        );
        assert_eq!(
            usual(false),
            [
                "docs/plan-b.md",
                "docs/plans/2026-12-24-window.md",
                "docs/superpowers/plans/x.md",
                "web/TODO.md"
            ]
        );
    }
}
