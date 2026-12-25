//! Makes room before a command is told to wait for it.
//!
//! Only what Cargo makes again by itself, only of this work tree, and only
//! while nobody builds in it. Without it, the next build takes longer, but it
//! does not need anything from outside.

use std::fs::File;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use super::program;

/// Cargo holds one of them while it builds: the first in the folder for
/// results, the second in the one for what only it needs.
const LOCKS: [&str; 2] = [".cargo-lock", ".cargo-build-lock"];
/// Kept so that a change needs less time. Often the largest part.
const PARTS: &str = "incremental";

/// Returns how many bytes are free again.
pub(super) async fn clean(folder: &Path) -> u64 {
    let folder = folder.to_owned();
    let work = move || {
        own_folders(&folder)
            .iter()
            .map(|own| clean_built(own))
            .sum()
    };
    tokio::task::spawn_blocking(work).await.unwrap_or(0)
}

/// Where Cargo writes for this work tree and for no other.
fn own_folders(folder: &Path) -> Vec<PathBuf> {
    if !folder.ancestors().any(|at| at.join("Cargo.toml").is_file()) {
        return Vec::new();
    }
    let mut cargo = Command::new(program("cargo".as_ref()));
    cargo
        .args(["metadata", "--offline", "--no-deps"])
        .args(["--format-version", "1"])
        // A version that is not there is not worth a download now.
        .env("RUSTUP_AUTO_INSTALL", "0")
        .current_dir(folder)
        .stdin(Stdio::null())
        .stderr(Stdio::null());
    let output = cargo.output().map(|output| output.stdout);
    let facts: serde_json::Value =
        serde_json::from_slice(&output.unwrap_or_default()).unwrap_or_default();
    let place = |name: &str| std::fs::canonicalize(facts[name].as_str()?).ok();
    let Some(root) = place("workspace_root") else {
        return Vec::new();
    };
    let mut own: Vec<PathBuf> = ["target_directory", "build_directory"]
        .into_iter()
        .filter_map(place)
        .filter(|built| built.starts_with(&root) || is_for_one(built))
        .collect();
    own.dedup();
    own
}

/// Cargo can put its files elsewhere, under a name it makes from the path of
/// the work tree: `a1/ecd0ae38a79266`. With any other name, somebody has chosen
/// the folder, and others may build there, too.
fn is_for_one(folder: &Path) -> bool {
    let is_part = |name: Option<&std::ffi::OsStr>, length: usize| {
        let name = name.and_then(|name| name.to_str()).unwrap_or_default();
        name.len() == length && name.bytes().all(|byte| byte.is_ascii_hexdigit())
    };
    let above = folder.parent().and_then(Path::file_name);
    is_part(folder.file_name(), 14) && is_part(above, 2)
}

fn clean_built(folder: &Path) -> u64 {
    // Written by Cargo, for programs that make backups.
    if !folder.join("CACHEDIR.TAG").is_file() {
        return 0;
    }
    // `debug`, and with a system before it `x86_64-pc-windows-msvc/debug`.
    let near = folders_in(folder);
    let far: Vec<PathBuf> = near.iter().flat_map(|one| folders_in(one)).collect();
    near.iter().chain(&far).map(|one| clean_profile(one)).sum()
}

fn clean_profile(profile: &Path) -> u64 {
    let parts = profile.join(PARTS);
    if !is_folder(&parts) {
        return 0;
    }
    // They are let go at the end, so no build starts in the meantime.
    let files = LOCKS
        .iter()
        .filter_map(|name| File::open(profile.join(name)).ok());
    let locks: Vec<File> = files.collect();
    if locks.is_empty() || locks.iter().any(|lock| lock.try_lock().is_err()) {
        return 0;
    }
    let size = size(&parts);
    match std::fs::remove_dir_all(&parts) {
        Ok(()) => size,
        Err(_) => 0,
    }
}

fn size(folder: &Path) -> u64 {
    let mut sum = 0;
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        let Ok(info) = entry.metadata() else { continue };
        sum += match info.is_dir() {
            true => size(&entry.path()),
            false => info.len(),
        };
    }
    sum
}

/// No links: they can lead to a folder that others use.
fn folders_in(folder: &Path) -> Vec<PathBuf> {
    let entries = std::fs::read_dir(folder).into_iter().flatten().flatten();
    let paths = entries.map(|entry| entry.path());
    paths.filter(|path| is_folder(path)).collect()
}

fn is_folder(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|info| info.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write(path: PathBuf) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, [0; 1000]).unwrap();
    }

    #[test]
    fn a_folder_that_somebody_has_named_is_not_ours() {
        assert!(is_for_one(Path::new("/tmp/cargo-build/a1/ecd0ae38a79266")));
        assert!(!is_for_one(Path::new("/tmp/cargo-build/shared-lines")));
        assert!(!is_for_one(Path::new("/tmp/ecd0ae38a79266")));
        assert!(!is_for_one(Path::new("/")));
    }

    #[test]
    fn removes_only_what_is_made_again_and_not_in_use() {
        let folder = tempfile::tempdir().unwrap();
        let at = |path: &str| folder.path().join(path);
        for profile in ["debug", "x86_64-pc-windows-msvc/release"] {
            write(at(&format!("{profile}/incremental/shop/state")));
            write(at(&format!("{profile}/deps/shop")));
            write(at(&format!("{profile}/.cargo-lock")));
        }
        // Without the mark, it could be anything.
        assert_eq!(clean_built(folder.path()), 0);
        write(at("CACHEDIR.TAG"));

        let build = File::open(at("debug/.cargo-lock")).unwrap();
        build.try_lock().unwrap();
        assert_eq!(clean_built(folder.path()), 1000);
        assert!(at("debug/incremental/shop/state").exists());
        drop(build);

        assert_eq!(clean_built(folder.path()), 1000);
        assert!(!at("debug/incremental").exists());
        assert!(at("debug/deps/shop").exists());
        assert!(at("x86_64-pc-windows-msvc/release/deps/shop").exists());
        assert_eq!(clean_built(folder.path()), 0);
    }
}
