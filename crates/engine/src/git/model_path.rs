//! Paths supplied by a model. Only Git supplies possible spellings. Never walk
//! the disk looking for similar names, or resolve an untrusted absolute path.

use std::path::Path;

use owo_git_domain::hidden::revealed;
use owo_git_domain::redact::{Masked, is_sensitive_path};
use owo_git_domain::status::FileChange;

use super::{Git, LogQuery};
use crate::error::{EngineError, Result};
use crate::true_path::true_path;

const CHOICES: usize = 5;

#[derive(Clone, Copy)]
pub(crate) enum Target<'a> {
    File,
    FileOrFolder,
    History {
        all: bool,
    },
    /// The storage report also counts folders containing only ignored files.
    Storage,
    /// A file in the requested commit may since have been deleted.
    Changed(&'a [FileChange]),
}

fn denied() -> EngineError {
    EngineError::code("bad_path")
}

fn safe(path: &str) -> Result<()> {
    if path.contains('\0')
        || path
            .split(['/', '\\'])
            .any(|part| part == ".." || part.eq_ignore_ascii_case(".git"))
    {
        return Err(denied());
    }
    if is_sensitive_path(path) {
        return Err(EngineError::new(
            "ai_sensitive_file",
            "Policy forbids reading this file. Do not retry.",
        ));
    }
    Ok(())
}

fn unquote(mut name: &str) -> &str {
    name = name.trim();
    while let Some(mark @ ('\'' | '"' | '`')) = name.chars().next() {
        let Some(inner) = name[1..].strip_suffix(mark) else {
            break;
        };
        name = inner.trim();
    }
    name
}

fn drive(path: &str) -> bool {
    path.as_bytes().get(1) == Some(&b':') && path.as_bytes()[0].is_ascii_alphabetic()
}

fn plain(path: &str) -> &str {
    path.strip_prefix("//?/").unwrap_or(path)
}

/// Both strings use slashes here, even in the Windows tests on Unix.
fn below<'a>(name: &'a str, root: &str) -> Option<&'a str> {
    let root = plain(root).trim_end_matches('/');
    let name = plain(name);
    let prefix = name.get(..root.len())?;
    if prefix != root && !(drive(root) && prefix.eq_ignore_ascii_case(root)) {
        return None;
    }
    let rest = &name[root.len()..];
    if rest.is_empty() {
        Some("")
    } else {
        rest.strip_prefix('/')
    }
}

fn relative<'a>(name: &'a str, root: &Path) -> Result<&'a str> {
    let slashes = name.replace('\\', "/");
    let mut path = slashes.as_str();
    if path.starts_with('/') || drive(path) {
        let real = true_path(root)?;
        let spelled = root.to_string_lossy().replace('\\', "/");
        let actual = real.to_string_lossy().replace('\\', "/");
        let mut rest = below(path, &spelled).or_else(|| below(path, &actual));
        // Git may report /private/tmp/... for a project opened under /tmp.
        // Compare the project roots only. Never resolve a supplied file or
        // a link inside the project to decide which name to read.
        if rest.is_none()
            && path.starts_with('/')
            && !path.starts_with("//")
            && let Some(folder) = real.file_name().and_then(|part| part.to_str())
        {
            for (at, _) in path.match_indices('/') {
                let prefix = Path::new(&path[..at]);
                if prefix.file_name().is_some_and(|part| part == folder)
                    && true_path(prefix).is_ok_and(|place| place == real)
                {
                    rest = Some(&path[at + 1..]);
                    break;
                }
            }
        }
        path = match rest {
            Some(rest) => rest,
            None if path.starts_with('/') && !path.starts_with("//") => &path[1..],
            None => return Err(denied()),
        };
    }
    while let Some(rest) = path.strip_prefix("./") {
        path = rest;
    }
    if path.starts_with('/') || drive(path) {
        return Err(denied());
    }
    // Replacing a backslash by a slash preserves the byte offset.
    let original = &name[name.len() - path.len()..];
    Ok(if path == "." {
        ""
    } else {
        original.trim_end_matches('/')
    })
}

fn directory(names: &[&str], path: &str) -> bool {
    let start = format!("{path}/");
    path.is_empty() || names.iter().any(|name| name.starts_with(&start))
}

fn choices(code: &'static str, action: &str, names: &[&str]) -> EngineError {
    let choices: Vec<_> = names
        .iter()
        .filter(|name| safe(name).is_ok())
        .take(CHOICES)
        .map(|name| revealed(&Masked::default().mask(name)))
        .collect();
    let mut error = EngineError::new(code, format!("{action}: {}", choices.join(", ")));
    error.choices = choices;
    error
}

fn missing() -> EngineError {
    EngineError::new(
        "file_missing",
        "Check the path from the project root or use find_files if available.",
    )
}

/// Prefer a complete spelling to a suffix. A suffix starts at a component,
/// so e.g. main.rs will never select domain.rs.
fn closest(names: &[&str], path: &str) -> Result<String> {
    let wanted = path.to_lowercase();
    let suffix = format!("/{wanted}");
    let leaf = wanted.rsplit('/').next().unwrap_or_default();
    let stem = leaf.split('.').next().unwrap_or_default();
    let mut whole = Vec::new();
    let mut ends = Vec::new();
    let mut similar = Vec::new();
    for &name in names {
        let parents = name.match_indices('/').map(|(at, _)| &name[..at]);
        for part in std::iter::once(name).chain(parents) {
            let lower = part.to_lowercase();
            let matches = if lower == wanted {
                &mut whole
            } else if lower.ends_with(&suffix) {
                &mut ends
            } else if name == part && !stem.is_empty() && lower.contains(stem) && safe(name).is_ok()
            {
                &mut similar
            } else {
                continue;
            };
            if matches.len() < CHOICES && !matches.contains(&part) && safe(part).is_ok() {
                matches.push(part);
            }
        }
    }
    let found = if whole.is_empty() { ends } else { whole };
    match found.as_slice() {
        [one] => Ok((*one).to_owned()),
        [] if similar.is_empty() => Err(missing()),
        [] => Err(choices("file_missing", "Similar files", &similar)),
        _ => Err(choices("ai_ambiguous_path", "Choose one of", &found)),
    }
}

impl Git {
    pub(crate) async fn model_scope(
        &self,
        raw: Option<&str>,
        target: Target<'_>,
    ) -> Result<Option<String>> {
        let Some(raw) = raw else { return Ok(None) };
        let path = self.model_path(raw, target).await?;
        Ok((!path.is_empty()).then_some(path))
    }

    pub(crate) async fn model_path(&self, raw: &str, target: Target<'_>) -> Result<String> {
        let name = unquote(raw);
        if name.is_empty() {
            return Err(missing());
        }
        safe(name)?;
        let literal = relative(name, self.path())?;
        let bytes;
        let names: Vec<&str> = if let Target::Changed(files) = target {
            files.iter().map(|file| file.path.as_str()).collect()
        } else {
            bytes = self.file_names("").await?;
            bytes
                .split(|b| *b == 0)
                .filter(|s| !s.is_empty())
                .filter_map(|s| std::str::from_utf8(s).ok())
                .collect()
        };
        // On Unix a backslash can be part of a name.
        let mut path = if literal.contains('\\') && names.contains(&literal) {
            literal.to_owned()
        } else {
            literal.replace('\\', "/").trim_end_matches('/').to_owned()
        };
        safe(&path)?;
        if !names.contains(&path.as_str()) && !directory(&names, &path) {
            self.inside(&path)?;
            self.real_folder(&path).await?;
            if !matches!(target, Target::Storage | Target::Changed(_))
                && self.ignore_reason(&path).await?.is_some()
            {
                return Err(EngineError::new(
                    "ai_ignored_path",
                    "Policy forbids reading it. Do not retry.",
                ));
            }
            if !self.known_elsewhere(&path, target).await? {
                path = closest(&names, &path)?;
            } else if matches!(target, Target::Storage) {
                path = self.spelled_on_disk(path)?;
            }
        }

        self.check_model_path(&path, target).await?;
        if matches!(target, Target::File | Target::Changed(_)) && directory(&names, &path) {
            let start = if path.is_empty() {
                String::new()
            } else {
                format!("{path}/")
            };
            let inside: Vec<_> = names
                .into_iter()
                .filter(|n| n.starts_with(&start) && safe(n).is_ok())
                .take(CHOICES)
                .collect();
            return Err(choices("ai_is_folder", "Files in it", &inside));
        }
        Ok(path)
    }

    /// Keep exact historical queries and storage reports working even when
    /// the work tree has only a different file with the same last component.
    async fn known_elsewhere(&self, path: &str, target: Target<'_>) -> Result<bool> {
        match target {
            Target::Storage => Ok(tokio::fs::symlink_metadata(self.inside(path)?)
                .await
                .is_ok_and(|info| info.is_dir())),
            Target::History { all } => {
                let query = LogQuery {
                    all,
                    path: Some(path.to_owned()),
                    limit: 1,
                    ..LogQuery::default()
                };
                Ok(!self.log(&query).await?.is_empty())
            }
            _ => Ok(false),
        }
    }

    /// Windows and macOS find `src` under the name `SRC` too. The storage
    /// report only knows the name that is on the disk.
    fn spelled_on_disk(&self, path: String) -> Result<String> {
        let place = true_path(self.inside(&path)?)?;
        let root = true_path(self.path())?;
        // Behind a link it is outside. The next check refuses that.
        let Ok(rest) = place.strip_prefix(root) else {
            return Ok(path);
        };
        let parts: Vec<_> = rest.iter().map(|part| part.to_string_lossy()).collect();
        Ok(parts.join("/"))
    }

    async fn check_model_path(&self, path: &str, target: Target<'_>) -> Result<()> {
        safe(path)?;
        if path.is_empty() {
            return Ok(());
        }
        let file = self.inside(path)?;
        self.real_folder(path).await?;
        let info = match tokio::fs::symlink_metadata(&file).await {
            Ok(info) => info,
            Err(error)
                if error.kind() == std::io::ErrorKind::NotFound
                    && matches!(target, Target::Changed(_) | Target::History { .. }) =>
            {
                return Ok(());
            }
            Err(_) => return Err(missing()),
        };
        if !(info.is_file() || info.is_dir())
            || !true_path(&file)?.starts_with(true_path(self.path())?)
        {
            return Err(denied());
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_drives_and_extended_paths_have_component_boundaries() {
        let root = r"C:\project".replace('\\', "/");
        for name in [
            r"c:\project\README.md",
            r"\\?\C:\project\README.md",
            "C:/project/README.md",
        ] {
            assert_eq!(below(&name.replace('\\', "/"), &root), Some("README.md"));
        }
        assert_eq!(
            below("C:/project/README.md", "//?/c:/project"),
            Some("README.md")
        );
        assert_eq!(below("D:/project/README.md", &root), None);
        assert_eq!(below("C:/project-other/README.md", &root), None);
    }

    #[test]
    fn case_collisions_do_not_guess_even_on_a_case_insensitive_disk() {
        let names = ["src/main.rs", "src/MAIN.rs"];
        let error = closest(&names, "src/Main.rs").unwrap_err();
        assert!(error.detail.contains("src/main.rs, src/MAIN.rs"));
    }
}
