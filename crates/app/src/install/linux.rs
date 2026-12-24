//! `~/.local/bin`, a menu entry and an icon, as freedesktop.org describes.

use std::path::{Path, PathBuf};

use owo_git_engine::Result;

use super::{Folders, NAME, icon, remove_file, replace_program, write};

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

fn menu_entry(program: &Path) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={NAME}\n\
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
        assert!(entry.contains("Name=OwO! Git Agent\n"));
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
