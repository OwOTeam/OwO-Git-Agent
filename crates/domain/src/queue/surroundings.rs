//! Which environment variables can change the result of a command.
//!
//! A result is only used again if they are the same. So what is not known here
//! counts as important, and at worst a command runs once more than needed.

/// They name the terminal, the conversation or a place for temporary files.
const NOTHING: [&str; 35] = [
    "_",
    "COLORTERM",
    "COLUMNS",
    "DISPLAY",
    "EDITOR",
    "HISTFILE",
    "HOSTNAME",
    "INVOCATION_ID",
    "JOURNAL_STREAM",
    "LESS",
    "LESSCLOSE",
    "LESSOPEN",
    "LINES",
    "LOGNAME",
    "LS_COLORS",
    "MAIL",
    "OLDPWD",
    "PAGER",
    "PATH",
    "PROMPT",
    "PS1",
    "PWD",
    "SESSIONNAME",
    "SESSION_MANAGER",
    "SHLVL",
    "TEMP",
    "TERM",
    "TMP",
    "TMPDIR",
    "TMUX",
    "TMUX_PANE",
    "VISUAL",
    "WAYLAND_DISPLAY",
    "WINDOWID",
    "XAUTHORITY",
];
const NOTHING_BEGINS: [&str; 17] = [
    "CLAUDE",
    "CODEX",
    "DBUS_",
    "DESKTOP_",
    "GIO_LAUNCHED_",
    "GNOME_",
    "GPG_",
    "KDE_",
    "KONSOLE_",
    "MANAGERPID",
    "MEMORY_PRESSURE_",
    "OWO_GIT_AGENT_",
    "SSH_",
    "SYSTEMD_",
    "TERM_",
    "VSCODE_",
    "XDG_",
];

/// `PATH` counts as "no": every conversation has another one. The program that
/// it leads to is compared instead.
pub fn matters(name: &str) -> bool {
    let name = name.to_uppercase();
    !NOTHING.contains(&name.as_str()) && !NOTHING_BEGINS.iter().any(|start| name.starts_with(start))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_what_is_known_to_say_nothing_is_left_out() {
        for name in ["ROUNDS", "RUSTFLAGS", "NODE_ENV", "CI", "SHOP_URL"] {
            assert!(matters(name), "{name}");
        }
        // Cargo may find the files of another work tree there.
        assert!(matters("CARGO_TARGET_DIR") && matters("CARGO_BUILD_BUILD_DIR"));
        for name in ["PWD", "CLAUDE_CODE_SESSION_ID", "Path", "XDG_SESSION_ID"] {
            assert!(!matters(name), "{name}");
        }
    }
}
