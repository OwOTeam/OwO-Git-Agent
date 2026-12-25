//! What takes up the space of a project: which folders, which files, and
//! whether Git could bring them back.

use std::collections::HashMap;

use serde::Serialize;

/// Lines of one folder. More would not fit into a chart either.
const MOST_ENTRIES: usize = 40;

/// Folders that tools fill and can fill again. Only counts where Git ignores
/// them: somebody may have named a folder of the project like that.
const MADE_AGAIN: [&str; 25] = [
    ".cache",
    ".dart_tool",
    ".gradle",
    ".mypy_cache",
    ".next",
    ".nuxt",
    ".parcel-cache",
    ".pytest_cache",
    ".ruff_cache",
    ".svelte-kit",
    ".tox",
    ".turbo",
    ".venv",
    ".vite",
    "DerivedData",
    "Pods",
    "__pycache__",
    "build",
    "coverage",
    "dist",
    "node_modules",
    "obj",
    "out",
    "target",
    "venv",
];

/// `12.4 MB`, with the same steps as in the window.
pub fn readable(bytes: u64) -> String {
    let mut size = bytes as f64;
    let mut unit = "B";
    for next in ["kB", "MB", "GB", "TB"] {
        if size < 999.5 {
            break;
        }
        size /= 1000.0;
        unit = next;
    }
    let digits = usize::from(unit != "B" && size < 99.95);
    format!("{size:.digits$} {unit}")
}

/// What a file is to Git. It tells what would be lost without it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Part of the project.
    Tracked,
    /// The folder `.git`: all versions of everything.
    History,
    /// Named in `.gitignore`: mostly what was built or downloaded.
    Ignored,
    /// Not known to Git yet.
    New,
}

/// Bytes by kind.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Space {
    pub tracked: u64,
    pub history: u64,
    pub ignored: u64,
    pub new: u64,
}

impl Space {
    pub fn add(&mut self, kind: Kind, size: u64) {
        match kind {
            Kind::Tracked => self.tracked += size,
            Kind::History => self.history += size,
            Kind::Ignored => self.ignored += size,
            Kind::New => self.new += size,
        }
    }

    pub fn total(&self) -> u64 {
        self.tracked + self.history + self.ignored + self.new
    }

    fn merge(&mut self, other: &Space) {
        self.tracked += other.tracked;
        self.history += other.history;
        self.ignored += other.ignored;
        self.new += other.new;
    }
}

/// Which files are ignored or new, as Git lists them.
#[derive(Debug, Default)]
pub struct Kinds(HashMap<String, Kind>);

impl Kinds {
    /// Reads two lists of `git ls-files --others --directory -z`. A folder
    /// stands for everything in it and ends with a slash.
    pub fn parse(ignored: &str, new: &str) -> Self {
        let names = |list: &str, kind| {
            let names = list.split('\0').filter(|name| !name.is_empty());
            names
                .map(|name| (name.trim_end_matches('/').to_owned(), kind))
                .collect::<Vec<_>>()
        };
        let mut kinds: HashMap<_, _> = names(new, Kind::New).into_iter().collect();
        kinds.extend(names(ignored, Kind::Ignored));
        Kinds(kinds)
    }

    /// `around` is the kind of the folder it is in.
    pub fn of(&self, path: &str, around: Kind) -> Kind {
        match around {
            // Everything in them is the same.
            Kind::History | Kind::Ignored => around,
            _ if path == ".git" => Kind::History,
            _ => self.0.get(path).copied().unwrap_or(around),
        }
    }
}

/// A folder with everything in it added up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Folder {
    pub name: String,
    pub space: Space,
    /// Files in it and in all folders below.
    pub files: u64,
    folders: Vec<Folder>,
    /// Only the largest ones.
    own_files: Vec<(String, Kind, u64)>,
}

impl Folder {
    /// `size` is what the folder itself takes up.
    pub fn new(name: &str, kind: Kind, size: u64) -> Self {
        let mut folder = Folder {
            name: name.to_owned(),
            ..Folder::default()
        };
        folder.space.add(kind, size);
        folder
    }

    pub fn add_file(&mut self, name: &str, kind: Kind, size: u64) {
        self.space.add(kind, size);
        self.files += 1;
        self.own_files.push((name.to_owned(), kind, size));
        // Not after every file, which would be slow for thousands of them.
        if self.own_files.len() >= 4 * MOST_ENTRIES {
            self.keep_largest_files();
        }
    }

    pub fn add_folder(&mut self, folder: Folder) {
        self.space.merge(&folder.space);
        self.files += folder.files;
        self.folders.push(folder);
    }

    /// Call it when nothing is added any more. It frees what is not needed.
    pub fn finish(&mut self) {
        self.keep_largest_files();
        self.own_files.shrink_to_fit();
        self.folders.shrink_to_fit();
    }

    fn keep_largest_files(&mut self) {
        self.own_files
            .sort_by(|a, b| b.2.cmp(&a.2).then_with(|| a.0.cmp(&b.0)));
        self.own_files.truncate(MOST_ENTRIES);
    }

    /// Folders that can be built or downloaded again, the largest first, with
    /// their paths. Those inside of another are part of it.
    pub fn made_again(&self) -> Vec<(String, u64)> {
        let mut found = Vec::new();
        self.collect_made_again("", &mut found);
        found.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        found
    }

    fn collect_made_again(&self, path: &str, found: &mut Vec<(String, u64)>) {
        for folder in &self.folders {
            let path = format!("{path}{}", folder.name);
            let size = folder.space.total();
            if folder.space.ignored == size && MADE_AGAIN.contains(&folder.name.as_str()) {
                found.push((path, size));
            } else {
                folder.collect_made_again(&format!("{path}/"), found);
            }
        }
    }

    /// What is directly in a folder, the largest first. `path` is relative to
    /// this folder, and empty for the folder itself.
    pub fn level(&self, path: &str) -> Option<Level> {
        let mut folder = self;
        for name in path.split('/').filter(|name| !name.is_empty()) {
            folder = folder.folders.iter().find(|inner| inner.name == name)?;
        }
        let folders = folder.folders.iter().map(|inner| Entry {
            name: inner.name.clone(),
            folder: true,
            size: inner.space.total(),
            files: inner.files,
            space: inner.space,
        });
        let files = folder.own_files.iter().map(|(name, kind, size)| {
            let mut space = Space::default();
            space.add(*kind, *size);
            Entry {
                name: name.clone(),
                folder: false,
                size: *size,
                files: 1,
                space,
            }
        });
        let mut entries: Vec<Entry> = folders.chain(files).collect();
        entries.sort_by(|a, b| b.size.cmp(&a.size).then_with(|| a.name.cmp(&b.name)));
        entries.truncate(MOST_ENTRIES);
        let shown = |count: fn(&Entry) -> u64| entries.iter().map(count).sum::<u64>();
        let size = folder.space.total();
        Some(Level {
            path: path.trim_matches('/').to_owned(),
            size,
            files: folder.files,
            rest: size - shown(|entry| entry.size),
            rest_files: folder.files - shown(|entry| entry.files),
            entries,
        })
    }
}

/// One folder, to look into it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Level {
    pub path: String,
    pub size: u64,
    pub files: u64,
    pub entries: Vec<Entry>,
    /// What is not listed, including the folder itself.
    pub rest: u64,
    pub rest_files: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Entry {
    pub name: String,
    pub folder: bool,
    pub size: u64,
    pub files: u64,
    pub space: Space,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_git_ignores_and_what_is_new() {
        let kinds = Kinds::parse(
            "target/\0web/node_modules/\0draft/cache/\0",
            "draft/\0a b.txt\0",
        );
        assert_eq!(kinds.of("src", Kind::Tracked), Kind::Tracked);
        assert_eq!(kinds.of(".git", Kind::Tracked), Kind::History);
        assert_eq!(kinds.of("target", Kind::Tracked), Kind::Ignored);
        assert_eq!(kinds.of("target/debug", Kind::Ignored), Kind::Ignored);
        assert_eq!(kinds.of("web/node_modules", Kind::Tracked), Kind::Ignored);
        assert_eq!(kinds.of("a b.txt", Kind::Tracked), Kind::New);
        // Something ignored inside of something new.
        assert_eq!(kinds.of("draft/plan.md", Kind::New), Kind::New);
        assert_eq!(kinds.of("draft/cache", Kind::New), Kind::Ignored);
        // Only the history of this project, not of one inside of it.
        assert_eq!(kinds.of("lib/.git", Kind::Tracked), Kind::Tracked);
    }

    #[test]
    fn adds_up_folders_and_looks_into_them() {
        let mut debug = Folder::new("debug", Kind::Ignored, 4);
        debug.add_file("app", Kind::Ignored, 900);
        debug.finish();
        let mut target = Folder::new("target", Kind::Ignored, 4);
        target.add_folder(debug);
        target.finish();
        let mut root = Folder::new("", Kind::Tracked, 4);
        root.add_folder(target);
        root.add_file("README.md", Kind::Tracked, 88);
        root.finish();

        let top = root.level("").unwrap();
        assert_eq!((top.size, top.files, top.rest), (1000, 2, 4));
        let names: Vec<_> = top
            .entries
            .iter()
            .map(|entry| entry.name.as_str())
            .collect();
        assert_eq!(names, ["target", "README.md"]);
        assert_eq!(top.entries[0].space.ignored, 908);
        assert_eq!(root.space.tracked, 92);

        let inner = root.level("target/debug").unwrap();
        assert_eq!((inner.path.as_str(), inner.size), ("target/debug", 904));
        assert!(root.level("target/release").is_none());
        // A file cannot be opened like a folder.
        assert!(root.level("README.md").is_none());
    }

    #[test]
    fn finds_what_can_be_made_again() {
        let made = |name: &str, kind, size| {
            let mut folder = Folder::new(name, kind, size);
            folder.finish();
            folder
        };
        let mut web = Folder::new("web", Kind::Tracked, 1);
        let mut modules = made("node_modules", Kind::Ignored, 5);
        // Belongs to the one around it.
        modules.add_folder(made("dist", Kind::Ignored, 20));
        web.add_folder(modules);
        // Part of the project, whatever it is called.
        web.add_folder(made("build", Kind::Tracked, 50));
        let mut root = Folder::new("", Kind::Tracked, 1);
        root.add_folder(web);
        root.add_folder(made("target", Kind::Ignored, 100));
        root.add_folder(made("private", Kind::Ignored, 100));
        let found = root.made_again();
        assert_eq!(
            found,
            [("target".into(), 100), ("web/node_modules".into(), 25)]
        );
    }

    #[test]
    fn writes_sizes_for_people() {
        let sizes = [
            0,
            999,
            1000,
            12_440,
            99_960,
            999_600,
            1_500_000_000,
            7_000_000_000_000_000,
        ];
        assert_eq!(
            sizes.map(readable),
            [
                "0 B", "999 B", "1.0 kB", "12.4 kB", "100 kB", "1.0 MB", "1.5 GB", "7000 TB"
            ]
        );
    }

    #[test]
    fn lists_only_the_largest() {
        let mut folder = Folder::new("", Kind::Tracked, 0);
        for number in 0..1000_u64 {
            folder.add_file(&format!("{number}"), Kind::Tracked, number);
        }
        folder.finish();
        let level = folder.level("").unwrap();
        assert_eq!(level.entries.len(), MOST_ENTRIES);
        assert_eq!(level.entries[0].name, "999");
        assert_eq!(level.rest_files, 1000 - MOST_ENTRIES as u64);
        assert_eq!(level.size, (0..1000).sum::<u64>());
        assert_eq!(level.rest, (0..1000 - MOST_ENTRIES as u64).sum::<u64>());
    }
}
