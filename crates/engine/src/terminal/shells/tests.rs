use std::ffi::OsStr;
use std::path::{Path, PathBuf};

use super::*;

fn search<'a>(paths: &[&str], executable: &'a dyn Fn(&Path) -> Option<PathBuf>) -> Search<'a> {
    Search {
        paths: paths.iter().map(PathBuf::from).collect(),
        exclude: vec![PathBuf::from("/project")],
        cwd: Some(PathBuf::from("/current")),
        executable,
    }
}

fn shell<'a>(catalog: &'a Catalog, name: &str) -> &'a Shell {
    catalog
        .available
        .values()
        .find(|shell| shell.name == name)
        .unwrap()
}

fn names(catalog: &Catalog) -> Vec<String> {
    catalog
        .choices(None)
        .available
        .into_iter()
        .map(|one| one.name)
        .collect()
}

fn args(shell: &Shell, selected: bool) -> Vec<String> {
    shell
        .command(selected)
        .get_argv()
        .iter()
        .skip(1)
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect()
}

#[test]
fn unix_reads_only_safe_executables_and_keeps_system_startup() {
    let files = |path: &Path| match path.to_str()? {
        "/bin/bash" | "/usr/bin/bash" | "/bin/rbash" => Some("/usr/bin/bash".into()),
        "/bin/sh" | "/usr/bin/dash" => Some("/usr/bin/dash".into()),
        "/usr/bin/fish" | "/opt/bin/nu" | "/opt/bin/extra" | "/bin/git-shell" | "/bin/nologin" => {
            Some(path.to_path_buf())
        }
        "/bin/zsh" => Some("/project/zsh".into()),
        "relative/zsh" | "/current/zsh" | "/project/zsh" => {
            panic!("a blocked directory was searched")
        }
        _ => None,
    };
    let env = search(
        &[
            "", "relative", "/current", "/project", "/bin", "/usr/bin", "/opt/bin",
        ],
        &files,
    );
    let list = "# comment\n/bin/bash\n/usr/bin/bash\n/bin/rbash\n/bin/git-shell\n/bin/nologin\n\
                /opt/bin/extra # usable\n/bin/missing\n/usr/bin/dash\n";
    let linux = env.unix(list, Some(OsStr::new("fish")), false);
    assert_eq!(names(&linux), ["bash", "extra", "fish", "nu", "sh"]);
    assert_eq!(linux.system.as_ref().unwrap().name, "fish");
    assert!(args(linux.system.as_ref().unwrap(), false).is_empty());
    assert_eq!(args(shell(&linux, "fish"), true), ["--login"]);
    assert_eq!(args(shell(&linux, "nu"), true), ["--login"]);

    let mac = env.unix(list, Some(OsStr::new("relative/zsh")), true);
    assert_eq!(mac.system.as_ref().unwrap().path, Path::new("/bin/sh"));
    assert_eq!(args(mac.system.as_ref().unwrap(), false), ["-l"]);
    assert_eq!(
        linux.choices(None).available[0].id,
        mac.choices(None).available[0].id
    );
    assert!(linux.check(Some(u64::MAX)).is_err());
    let restricted = env.unix(list, Some(OsStr::new("/bin/rbash")), false);
    assert_eq!(restricted.system.as_ref().unwrap().name, "rbash");
    assert!(!names(&restricted).contains(&"rbash".to_owned()));
}

#[test]
fn windows_checks_system_folders_and_git_without_running_anything() {
    let ps7 = "/Apps/PowerShell/7/pwsh.exe";
    let system = "/Windows/System32";
    let files = |path: &Path| match path.to_str()? {
        "/Windows/System32/cmd.exe"
        | "/Windows/System32/WindowsPowerShell/v1.0/powershell.exe"
        | "/Windows/System32/bash.exe"
        | "/Apps/PowerShell/7/pwsh.exe"
        | "/Apps/PowerShell/7-preview/pwsh.exe"
        | "/Tools/pwsh.exe"
        | "/Portable/Git/mingw64/bin/git.exe"
        | "/Portable/Git/bin/bash.exe"
        | "/Tools/nu.exe"
        | "/project/pwsh.exe" => Some(path.to_path_buf()),
        "relative/pwsh.exe" => panic!("a relative directory was searched"),
        _ => None,
    };
    let folders = |_: &Path| {
        vec![
            PathBuf::from("/Apps/PowerShell/7-preview"),
            PathBuf::from("/Apps/PowerShell/7"),
        ]
    };
    let dirs = [PathBuf::from("/Apps")];
    let env = search(
        &["relative", "/project", "/Portable/Git/mingw64/bin", system],
        &files,
    );
    let windows = env.windows(&dirs, None, Some(Path::new(system)), &folders);
    assert_eq!(
        names(&windows),
        ["Git Bash", "PowerShell 7", "Windows PowerShell", "cmd"]
    );
    assert_eq!(
        windows.system.as_ref().unwrap().path,
        Path::new(system).join("WindowsPowerShell/v1.0/powershell.exe")
    );
    assert!(args(windows.system.as_ref().unwrap(), false).is_empty());
    let bash = shell(&windows, "Git Bash");
    assert_eq!(bash.path, Path::new("/Portable/Git/bin/bash.exe"));
    assert_eq!(args(bash, true), ["--login", "-i"]);
    assert_eq!(
        bash.command(true).get_env("CHERE_INVOKING"),
        Some(OsStr::new("1"))
    );
    let pwsh = shell(&windows, "PowerShell 7");
    assert_eq!(pwsh.path, Path::new(ps7));
    assert_eq!(args(pwsh, true), ["-NoLogo"]);
    assert!(args(shell(&windows, "cmd"), true).is_empty());

    let without_git =
        search(&["/Tools", system], &files).windows(&dirs, None, Some(Path::new(system)), &folders);
    assert_eq!(
        names(&without_git),
        ["Nushell", "PowerShell 7", "Windows PowerShell", "cmd"]
    );
    assert_eq!(
        shell(&without_git, "PowerShell 7").path,
        Path::new("/Tools/pwsh.exe")
    );
    assert_eq!(args(shell(&without_git, "Nushell"), true), ["--login"]);
    let number = |list: &Catalog| {
        list.choices(None)
            .available
            .into_iter()
            .find(|one| one.name == "PowerShell 7")
            .unwrap()
            .id
    };
    assert_eq!(number(&windows), number(&without_git));
}
