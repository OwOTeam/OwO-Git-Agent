//! An application bundle in `~/Applications`.

use std::path::{Path, PathBuf};

use owo_git_domain::release::own;
use owo_git_engine::Result;

use super::autostart::{COMMAND, write_or_remove};
use super::{Folders, NAME, SHOWN, icon, remove_folder, replace_program, write};

/// Other programs that lie next to this one.
pub const BESIDE: [&str; 0] = [];

const IDENTIFIER: &str = "team.owo.git-agent";

/// The Finder and Spotlight show the name of the bundle itself. It can have the
/// edition in it, because the program does not update itself here.
fn bundle(folders: &Folders) -> PathBuf {
    in_applications(folders, SHOWN)
}

fn in_applications(folders: &Folders, name: &str) -> PathBuf {
    folders
        .home
        .join("Applications")
        .join(format!("{name}.app"))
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
    write(&contents.join("Info.plist"), info(own()))?;
    // Of a build before the first release. What starts it with the system leads there.
    remove_folder(&in_applications(folders, NAME))?;
    let entry = start_entry(&folders.home, Path::new(""));
    if starts(&entry)? {
        set_start(&entry, Some(&self::program(folders)))?;
    }
    Ok(bundle)
}

pub fn uninstall(folders: &Folders) -> Result<()> {
    remove_folder(&in_applications(folders, NAME))?;
    remove_folder(&bundle(folders))
}

/// Read by the system at the next sign-in.
pub fn start_entry(home: &Path, _config: &Path) -> PathBuf {
    home.join("Library/LaunchAgents")
        .join(format!("{IDENTIFIER}.plist"))
}

pub fn starts(entry: &Path) -> Result<bool> {
    Ok(entry.exists())
}

/// Electron can do this too, but without a paid signature it may fail and does
/// not say so.
pub fn set_start(entry: &Path, program: Option<&PathBuf>) -> Result<()> {
    let content = program.map(|program| {
        let program = program.display().to_string();
        let words = [program.as_str()].into_iter().chain(COMMAND);
        let words: String = words
            .map(|word| format!("    <string>{}</string>\n", escaped(word)))
            .collect();
        // The service goes on after the command that started it.
        plist(&format!(
            "  <key>Label</key>\n  <string>{IDENTIFIER}</string>\n  \
             <key>ProgramArguments</key>\n  <array>\n{words}  </array>\n  \
             <key>RunAtLoad</key>\n  <true/>\n  \
             <key>AbandonProcessGroup</key>\n  <true/>\n"
        ))
    });
    write_or_remove(entry, content)
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;")
}

fn plist(content: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
         <!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
         <plist version=\"1.0\">\n<dict>\n{content}</dict>\n</plist>\n"
    )
}

/// `LSUIElement` keeps the service out of the Dock: the window belongs to the
/// browser that shows it.
fn info(version: &str) -> String {
    let entry =
        |key: &str, value: &str| format!("  <key>{key}</key>\n  <string>{value}</string>\n");
    plist(&format!(
        "{}{}{}{}{}{}{}{}  <key>LSUIElement</key>\n  <true/>\n",
        entry("CFBundleName", SHOWN),
        entry("CFBundleIdentifier", IDENTIFIER),
        entry("CFBundleExecutable", "owo-git-agent"),
        entry("CFBundleIconFile", "icon"),
        entry("CFBundlePackageType", "APPL"),
        entry("CFBundleShortVersionString", version),
        entry("CFBundleVersion", version),
        entry(
            "LSApplicationCategoryType",
            "public.app-category.developer-tools"
        ),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_the_system_until_it_is_turned_off() {
        let folder = tempfile::tempdir().unwrap();
        let entry = start_entry(folder.path(), Path::new("/"));
        let program = PathBuf::from("/Users/me & you/owo-git-agent");
        set_start(&entry, Some(&program)).unwrap();
        assert!(starts(&entry).unwrap());
        let text = std::fs::read_to_string(&entry).unwrap();
        let first = "<array>\n    <string>/Users/me &amp; you/owo-git-agent</string>\n";
        assert!(text.contains(first) && text.contains("<string>--in-tray</string>\n  </array>"));
        set_start(&entry, None).unwrap();
        assert!(!starts(&entry).unwrap());
    }

    #[test]
    fn builds_and_removes_a_bundle() {
        let folder = tempfile::tempdir().unwrap();
        let folders = Folders {
            home: folder.path().to_path_buf(),
            data: folder.path().to_path_buf(),
        };
        let program = folder.path().join("built");
        std::fs::write(&program, "program").unwrap();
        // One from before the first release, which starts with the system.
        let old = in_applications(&folders, NAME);
        std::fs::create_dir_all(&old).unwrap();
        let entry = start_entry(folder.path(), Path::new(""));
        set_start(&entry, Some(&old.join("Contents/MacOS/owo-git-agent"))).unwrap();
        let bundle = install(&program, &folders).unwrap();
        assert!(!old.exists() && bundle.ends_with("Applications/OwO! Git Agent (Community).app"));
        let starts = std::fs::read_to_string(&entry).unwrap();
        // This test also runs on Windows.
        let starts = starts.replace('\\', "/");
        assert!(starts.contains("(Community).app/Contents/MacOS/owo-git-agent</string>"));
        let info = std::fs::read_to_string(bundle.join("Contents/Info.plist")).unwrap();
        assert!(info.contains("<key>CFBundleExecutable</key>\n  <string>owo-git-agent</string>"));
        assert_eq!(info.matches("<key>").count(), 9);
        assert!(bundle.join("Contents/MacOS/owo-git-agent").is_file());
        uninstall(&folders).unwrap();
        uninstall(&folders).unwrap();
        assert!(!bundle.exists());
    }
}
