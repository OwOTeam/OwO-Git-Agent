//! Claude asks using the task MCP connection. A shell command is never
//! inferred to be an edit, regardless of how its text happens to look.
use super::{TaskCaller, Workspace};
use crate::{Result, agents::subject};
use owo_git_domain::task::Permission;
use serde_json::{Value, json};
use std::path::{Component, Path};

impl Workspace {
    pub(super) async fn approve(&self, caller: &TaskCaller, input: &Value) -> Result<String> {
        let live = &caller.live;
        let name = input["tool_name"].as_str().unwrap_or("tool");
        let id = input["tool_use_id"].as_str().unwrap_or(name);
        let args = &input["input"];
        let allow = || json!({"behavior":"allow"}).to_string();
        let refuse = |why: &str| json!({"behavior":"deny","message":why}).to_string();
        let answer = live.in_round(&caller.connection, |_| -> Result<Option<String>> {
            let task = live.task();
            if task.permission == Permission::Plan {
                return Ok(Some(refuse("The user reads the plan first. Stop here.")));
            }
            if task.route.is_some() {
                if task.permission == Permission::Full {
                    return Ok(Some(allow()));
                }
                if task.permission == Permission::Auto {
                    let root = match task.tree {
                        Some(tree) => tree.folder,
                        None => self.repo(&live.project())?.path.into(),
                    };
                    if edit_inside(&root, name, args) {
                        return Ok(Some(allow()));
                    }
                }
            }
            let command = args["command"].as_str().unwrap_or_default();
            if name == "Bash" && self.is_asked_later(live, command) {
                return Ok(Some(allow()));
            }
            Ok(None)
        })??;
        if let Some(answer) = answer {
            return Ok(answer);
        }
        if live
            .ask(&caller.connection, id, name, subject(args))
            .await?
        {
            Ok(allow())
        } else {
            Ok(refuse("The user said no."))
        }
    }
}

fn edit_inside(root: &Path, tool: &str, input: &Value) -> bool {
    let path = match tool {
        "Write" | "Edit" | "MultiEdit" => &input["file_path"],
        "NotebookEdit" => &input["notebook_path"],
        _ => return false,
    };
    path.as_str()
        .is_some_and(|path| safe_path(root, Path::new(path)))
}

fn safe_path(root: &Path, path: &Path) -> bool {
    let Ok(mut here) = crate::true_path::true_path(root) else {
        return false;
    };
    let relative = if path.is_absolute() {
        let Ok(value) = path
            .strip_prefix(root)
            .or_else(|_| path.strip_prefix(&here))
        else {
            return false;
        };
        value
    } else {
        path
    };
    let mut parts = relative.components().peekable();
    while let Some(part) = parts.next() {
        let Component::Normal(name) = part else {
            return false;
        };
        let Some(text) = name.to_str() else {
            return false;
        };
        if text.contains([':', '~'])
            || text.ends_with(['.', ' '])
            || matches!(
                text.to_ascii_lowercase().as_str(),
                ".git" | ".claude" | ".codex"
            )
        {
            return false;
        }
        here.push(name);
        match here.symlink_metadata() {
            Ok(meta) => {
                #[cfg(windows)]
                if std::os::windows::fs::MetadataExt::file_attributes(&meta) & 0x400 != 0 {
                    return false;
                }
                if parts.peek().is_none() {
                    #[cfg(unix)]
                    if std::os::unix::fs::MetadataExt::nlink(&meta) > 1 {
                        return false;
                    }
                    #[cfg(windows)]
                    if !single_link(&here) {
                        return false;
                    }
                    return meta.is_file();
                }
                if !meta.is_dir() {
                    return false;
                }
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if parts.peek().is_none() {
                    return true;
                }
            }
            Err(_) => return false,
        }
    }
    false
}

// Stable Rust does not expose the Windows link count. Accept only one
// unambiguous path from the system tool. Any error needs user approval.
#[cfg(windows)]
fn single_link(path: &Path) -> bool {
    let Some(system) = std::env::var_os("SystemRoot") else {
        return false;
    };
    let mut command = std::process::Command::new(Path::new(&system).join("System32/fsutil.exe"));
    let Ok(result) = crate::hidden::hide(&mut command)
        .args(["hardlink", "list"])
        .arg(path)
        .output()
    else {
        return false;
    };
    let Ok(names) = std::str::from_utf8(&result.stdout) else {
        return false;
    };
    result.status.success() && names.starts_with('\\') && names.lines().count() == 1
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use super::*;
    #[test]
    fn an_existing_file_must_not_alias_a_file_outside() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("project");
        std::fs::create_dir(&root).unwrap();
        let outside = temp.path().join("outside");
        std::fs::write(&outside, "").unwrap();
        std::fs::hard_link(outside, root.join("alias")).unwrap();
        assert!(!safe_path(&root, Path::new("alias")));
    }
    #[test]
    fn only_plain_files_below_the_task_root() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let can = |file: &str| edit_inside(root, "Write", &json!({"file_path":file}));
        assert!(can("src/new.txt"));
        assert!(can(root.join("new.txt").to_str().unwrap()));
        assert!(!edit_inside(root, "Bash", &json!({"file_path":"file"})));
        for path in [
            "",
            "../out",
            "a/../x",
            ".git/config",
            "x/.Claude/settings.json",
            ".codex/config.toml",
        ] {
            assert!(!can(path));
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root, root.join("link")).unwrap();
            assert!(!can("link") && !can("link/file"));
            let file = root.join("ordinary");
            std::fs::write(&file, "").unwrap();
            assert!(can("ordinary"));
            std::fs::hard_link(file, root.join("another")).unwrap();
            assert!(!can("ordinary") && !can("another"));
        }
    }
}
