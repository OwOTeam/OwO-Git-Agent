//! Rules of a wiki: which files are pages, how a page is called and which
//! folder of a project holds the wiki. They follow what GitHub does.

use serde::Serialize;

/// Endings of pages. GitHub shows HTML only as text, this program cleans it.
const MARKDOWN: &[&str] = &["md", "markdown", "mdown", "mkdn"];
const HTML: &[&str] = &["html", "htm"];
/// Not allowed in page names on GitHub or in file names on Windows.
const FORBIDDEN: &[char] = &['\\', ':', '*', '?', '"', '<', '>', '|'];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PageKind {
    Home,
    Page,
    /// Shown next to every page.
    Sidebar,
    /// Shown below every page.
    Footer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PageFormat {
    Markdown,
    Html,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WikiPage {
    /// Inside the wiki, with `/` between folders.
    pub path: String,
    /// The file name without its ending; hyphens stand for spaces.
    pub title: String,
    pub kind: PageKind,
    pub format: PageFormat,
}

/// Describes a file of a wiki, or `None` if it is not a page.
pub fn page(path: &str) -> Option<WikiPage> {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    let (stem, ending) = name.rsplit_once('.')?;
    let ending = ending.to_lowercase();
    let format = if MARKDOWN.contains(&ending.as_str()) {
        PageFormat::Markdown
    } else if HTML.contains(&ending.as_str()) {
        PageFormat::Html
    } else {
        return None;
    };
    if stem.is_empty() {
        return None;
    }
    // Only at the top: every folder of a documentation may have its own.
    let kind = match stem.to_lowercase().as_str() {
        "home" if folder.is_empty() => PageKind::Home,
        "_sidebar" if folder.is_empty() => PageKind::Sidebar,
        "_footer" if folder.is_empty() => PageKind::Footer,
        _ => PageKind::Page,
    };
    Some(WikiPage {
        path: path.to_owned(),
        title: stem.replace('-', " "),
        kind,
        format,
    })
}

/// Where a page is written that the user asked for, such as `Set up` or
/// `guide/Set up.md`. `None` if the name cannot be used.
pub fn page_path(name: &str) -> Option<String> {
    let name = name.trim();
    if name.is_empty() || name.contains(FORBIDDEN) || name.contains(char::is_control) {
        return None;
    }
    let parts: Vec<&str> = name.split('/').map(str::trim).collect();
    // A leading dot would hide the file; a dot at the end is lost on Windows.
    let bad = |part: &&str| part.is_empty() || part.starts_with('.') || part.ends_with('.');
    if parts.iter().any(bad) {
        return None;
    }
    let path = parts.join("/").replace(' ', "-");
    match page(&path) {
        Some(_) => Some(path),
        None => Some(format!("{path}.md")),
    }
}

/// Folders that hold pages, the most likely wiki first. The empty name is the
/// project itself. Names are the paths of all files of the project.
pub fn wiki_folders(files: &[String]) -> Vec<String> {
    let mut found: Vec<(u32, String)> = Vec::new();
    for path in files {
        if page(path).is_none() {
            continue;
        }
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let top = folder.split('/').next().unwrap_or_default();
        // A page deep inside `docs` speaks for `docs`, unless its own folder
        // is a wiki by name or by its pages.
        let wiki = is_wiki_name(folder) || is_special(path);
        for candidate in [folder, top] {
            let rank = match candidate {
                "" => 9,
                _ if candidate == folder && wiki => 0,
                "docs" | "doc" | "documentation" => 1,
                _ if candidate == top => 2,
                _ => continue,
            };
            // Agents and editors keep notes in hidden folders.
            if candidate.starts_with('.') || (candidate.is_empty() && !is_special(path)) {
                continue;
            }
            match found.iter_mut().find(|(_, name)| name == candidate) {
                Some(known) => known.0 = known.0.min(rank),
                None => found.push((rank, candidate.to_owned())),
            }
        }
    }
    found.sort();
    found.into_iter().map(|(_, name)| name).collect()
}

fn is_wiki_name(folder: &str) -> bool {
    let name = folder.rsplit('/').next().unwrap_or_default();
    name.eq_ignore_ascii_case("wiki") || name.to_lowercase().ends_with(".wiki")
}

/// `Home` and `_Sidebar` exist only in a wiki.
fn is_special(path: &str) -> bool {
    let name = path.rsplit('/').next().unwrap_or_default();
    page(name).is_some_and(|page| matches!(page.kind, PageKind::Home | PageKind::Sidebar))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn files(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn knows_pages_and_their_part() {
        let page = page("Linux-部署.md").unwrap();
        assert_eq!(
            (page.title.as_str(), page.kind),
            ("Linux 部署", PageKind::Page)
        );
        assert_eq!(super::page("home.MD").unwrap().kind, PageKind::Home);
        assert_eq!(super::page("_Sidebar.md").unwrap().kind, PageKind::Sidebar);
        assert_eq!(super::page("a/_Footer.md").unwrap().kind, PageKind::Page);
        assert_eq!(super::page("a.html").unwrap().format, PageFormat::Html);
        for other in ["logo.png", ".md", "README", "a/b"] {
            assert_eq!(super::page(other), None, "{other}");
        }
    }

    #[test]
    fn turns_a_name_into_a_file() {
        let cases = [
            ("Set up", "Set-up.md"),
            (" guide / Set up.md ", "guide/Set-up.md"),
            ("v1.0", "v1.0.md"),
            ("page.html", "page.html"),
        ];
        for (name, path) in cases {
            assert_eq!(page_path(name).as_deref(), Some(path), "{name}");
        }
        for bad in ["", "../x", "/x", "a//b", ".git/x", "a:b", "x\ny", "a/.."] {
            assert_eq!(page_path(bad), None, "{bad}");
        }
    }

    #[test]
    fn finds_the_folder_of_the_wiki() {
        let found = wiki_folders(&files(&[
            "README.md",
            "src/main.rs",
            "docs/API.md",
            "docs/adr/1.md",
        ]));
        assert_eq!(found, ["docs"]);
        let found = wiki_folders(&files(&["docs/API.md", "docs/wiki/Home.md", "notes/a.md"]));
        assert_eq!(found, ["docs/wiki", "docs", "notes"]);
        assert_eq!(wiki_folders(&files(&["Home.md", "_Sidebar.md"])), [""]);
        assert!(wiki_folders(&files(&["README.md", ".claude/skills/a/SKILL.md"])).is_empty());
    }
}
