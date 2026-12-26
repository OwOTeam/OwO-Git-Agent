//! `~/.local/bin`, a menu entry and an icon, as freedesktop.org describes.

use std::path::{Path, PathBuf};

use owo_git_engine::Result;

use super::autostart::{COMMAND, write_or_remove};
use super::{Folders, SHOWN, icon, remove_file, replace_program, write};

/// Other programs that lie next to this one.
pub const BESIDE: [&str; 0] = [];

struct Places {
    program: PathBuf,
    entry: PathBuf,
    icon: PathBuf,
}

fn places(folders: &Folders) -> Places {
    let icons = folders.data.join("icons/hicolor/scalable/apps");
    Places {
        program: folders.home.join(".local/bin/owo-git-agent"),
        entry: folders.data.join("applications/owo-git-agent.desktop"),
        icon: icons.join("owo-git-agent.svg"),
    }
}

pub fn program(folders: &Folders) -> PathBuf {
    places(folders).program
}

pub fn install(program: &Path, folders: &Folders) -> Result<PathBuf> {
    let places = places(folders);
    replace_program(program, &places.program)?;
    write(&places.icon, icon::SVG)?;
    write(&places.entry, menu_entry(&places.program))?;
    Ok(places.program)
}

pub fn uninstall(folders: &Folders) -> Result<()> {
    let places = places(folders);
    for file in [places.program, places.entry, places.icon] {
        remove_file(&file)?;
    }
    Ok(())
}

/// As the desktops describe it: https://specifications.freedesktop.org/autostart-spec/
pub fn start_entry(_home: &Path, config: &Path) -> PathBuf {
    config.join("autostart/owo-git-agent.desktop")
}

/// Settings of a desktop turn an entry off without deleting it.
pub fn starts(entry: &Path) -> Result<bool> {
    let text = match std::fs::read_to_string(entry) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(false),
        text => text?,
    };
    let off = ["Hidden=true", "X-GNOME-Autostart-enabled=false"];
    Ok(!text.lines().any(|line| off.contains(&line.trim())))
}

pub fn set_start(entry: &Path, program: Option<&PathBuf>) -> Result<()> {
    let content = program.map(|program| {
        format!(
            "[Desktop Entry]\n\
             Type=Application\n\
             Name={SHOWN}\n\
             Exec=\"{}\" {}\n\
             Icon=owo-git-agent\n\
             Terminal=false\n",
            program.display(),
            COMMAND.join(" ")
        )
    });
    write_or_remove(entry, content)
}

fn menu_entry(program: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={SHOWN}\n\
         Comment=Git projects in a sidebar, with help for conflicts\n\
         Comment[de]=Git-Projekte in einer Seitenleiste, mit Hilfe bei Konflikten\n\
         Comment[zh_CN]=侧边栏管理 Git 项目，并协助解决冲突\n\
         Exec=\"{}\" open\n\
         Icon=owo-git-agent\n\
         Terminal=false\n\
         Categories=Development;RevisionControl;\n\
         StartupWMClass={}\n",
        program.display(),
        crate::window::class()
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn starts_with_the_system_until_it_is_turned_off() {
        let folder = tempfile::tempdir().unwrap();
        let entry = start_entry(Path::new("/"), folder.path());
        assert!(!starts(&entry).unwrap());
        let program = PathBuf::from("/home/my name/owo-git-agent");
        set_start(&entry, Some(&program)).unwrap();
        assert!(starts(&entry).unwrap());
        let text = std::fs::read_to_string(&entry).unwrap();
        assert!(text.contains("\nExec=\"/home/my name/owo-git-agent\" open --in-tray\n"));
        // What the settings of GNOME add.
        std::fs::write(&entry, text + "X-GNOME-Autostart-enabled=false\n").unwrap();
        assert!(!starts(&entry).unwrap());
        set_start(&entry, Some(&program)).unwrap();
        assert!(starts(&entry).unwrap());
        for _ in 0..2 {
            set_start(&entry, None).unwrap();
            assert!(!starts(&entry).unwrap());
        }
    }

    #[test]
    fn installs_updates_and_removes() {
        let folder = tempfile::tempdir().unwrap();
        let folders = Folders {
            home: folder.path().join("home me"),
            data: folder.path().join("data"),
        };
        let program = folder.path().join("built");
        for content in ["one", "two"] {
            std::fs::write(&program, content).unwrap();
            let installed = install(&program, &folders).unwrap();
            assert_eq!(std::fs::read_to_string(&installed).unwrap(), content);
            assert!(!installed.with_extension("old").exists());
        }
        let entry = std::fs::read_to_string(places(&folders).entry).unwrap();
        // Written as the system writes paths, because this runs on all of them.
        let program = places(&folders).program;
        assert!(program.starts_with(&folders.home));
        assert!(entry.contains(&format!("Exec=\"{}\" open\n", program.display())));
        assert!(entry.contains("Name=OwO! Git Agent (Community)\n"));
        assert!(entry.contains("__owo-git-agent-Default\n"));
        // Installing the installed program again must not delete it.
        let installed = places(&folders).program;
        install(&installed, &folders).unwrap();
        assert!(installed.exists());
        uninstall(&folders).unwrap();
        uninstall(&folders).unwrap();
        assert!(!installed.exists());
    }
}
