//! An application bundle in `~/Applications`.

use std::path::{Path, PathBuf};

use owo_git_engine::{EngineError, Result};

use super::{Folders, NAME, icon, replace_program, write};

fn bundle(folders: &Folders) -> PathBuf {
    folders
        .home
        .join("Applications")
        .join(format!("{NAME}.app"))
}

pub fn program(folders: &Folders) -> PathBuf {
    bundle(folders).join("Contents/MacOS/owo-git-agent")
}

pub fn install(program: &Path, folders: &Folders) -> Result<PathBuf> {
    let bundle = bundle(folders);
    let contents = bundle.join("Contents");
    replace_program(program, &contents.join("MacOS/owo-git-agent"))?;
    write(
        &contents.join("Resources/icon.icns"),
        icon::icns(icon::PNG_512),
    )?;
    write(
        &contents.join("Info.plist"),
        info(env!("CARGO_PKG_VERSION")),
    )?;
    Ok(bundle)
}

pub fn uninstall(folders: &Folders) -> Result<()> {
    match std::fs::remove_dir_all(bundle(folders)) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
            Err(EngineError::new("install_failed", error.to_string()))
        }
        _ => Ok(()),
    }
}

/// `LSUIElement` keeps the service out of the Dock: the window belongs to the
/// browser that shows it.
fn info(version: &str) -> String {
    let entry =
        |key: &str, value: &str| format!("  <key>{key}</key>\n  <string>{value}</string>\n");
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n{}{}{}{}{}{}{}{}  <key>LSUIElement</key>\n  <true/>\n</dict>\n</plist>\n",
        entry("CFBundleName", NAME),
        entry("CFBundleIdentifier", "team.owo.git-agent"),
        entry("CFBundleExecutable", "owo-git-agent"),
        entry("CFBundleIconFile", "icon"),
        entry("CFBundlePackageType", "APPL"),
        entry("CFBundleShortVersionString", version),
        entry("CFBundleVersion", version),
        entry(
            "LSApplicationCategoryType",
            "public.app-category.developer-tools"
        ),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_and_removes_a_bundle() {
        let folder = tempfile::tempdir().unwrap();
        let folders = Folders {
            home: folder.path().to_path_buf(),
            data: folder.path().to_path_buf(),
        };
        let program = folder.path().join("built");
        std::fs::write(&program, "program").unwrap();
        let bundle = install(&program, &folders).unwrap();
        let info = std::fs::read_to_string(bundle.join("Contents/Info.plist")).unwrap();
        assert!(info.contains("<key>CFBundleExecutable</key>\n  <string>owo-git-agent</string>"));
        assert_eq!(info.matches("<key>").count(), 9);
        assert!(bundle.join("Contents/MacOS/owo-git-agent").is_file());
        uninstall(&folders).unwrap();
        uninstall(&folders).unwrap();
        assert!(!bundle.exists());
    }
}
