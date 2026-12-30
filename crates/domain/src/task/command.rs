//! The task view may unwrap a command serialized by the Codex app-server.
//! This is a display format. Permission and Git policy never use this decoder.

use serde::{Deserialize, Serialize};

use crate::{
    hidden::revealed,
    redact::{self, Masked},
};

pub const OUTPUT_CHARS: usize = 4_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shell {
    #[serde(rename = "PowerShell")]
    PowerShell,
    Cmd,
    Bash,
    Zsh,
    Sh,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandDisplay {
    pub shell: Shell,
    /// Everything before the script, in the order and spelling Codex provided.
    pub launcher: String,
    pub script: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandOutput {
    pub text: String,
    /// The command succeeded and the provider independently reported stderr.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub stderr: bool,
}

impl CommandOutput {
    pub fn failed(text: &str) -> Option<Self> {
        if text.is_empty() {
            return None;
        }
        let text = tail(&mask_output(text), OUTPUT_CHARS);
        Some(Self {
            text,
            stderr: false,
        })
    }
}

/// Mask before cutting so the boundary never bisects an unmasked secret.
pub fn mask_output(text: &str) -> String {
    Masked::default().mask(text)
}

pub fn tail(text: &str, most: usize) -> String {
    let start = text
        .char_indices()
        .rev()
        .nth(most)
        .map_or(0, |(at, c)| at + c.len_utf8());
    text[start..].to_owned()
}

pub fn runs(name: &str) -> bool {
    matches!(name, "command" | "Bash" | "PowerShell")
}

/// Only call this for a real Codex command field. A reason or an arbitrary
/// shell line does not have the same serialization contract.
pub fn restore(line: &str) -> Option<CommandDisplay> {
    let mut args = decode(line)?;
    let shell = shell(&args)?;
    let script = args.pop()?;
    Some(CommandDisplay {
        shell,
        launcher: join(&args)?,
        script,
    })
}

/// The old command field remains available to older clients. Mask the
/// decoded script before re-encoding it there as well.
pub fn shown(line: &str, display: Option<CommandDisplay>) -> (String, Option<CommandDisplay>) {
    let Some(display) = display else {
        return (revealed(&redact::hidden(line)), None);
    };
    let script = redact::hidden(&display.script);
    let launcher = redact::hidden(&display.launcher);
    let encoded = if script == display.script && launcher == display.launcher {
        line.to_owned()
    } else {
        format!("{launcher} {}", quote(&script))
    };
    let masked = redact::hidden(&encoded);
    if masked != encoded {
        return (revealed(&masked), None);
    }
    let display = CommandDisplay {
        script: revealed(&script),
        launcher: revealed(&launcher),
        ..display
    };
    (revealed(&masked), Some(display))
}

fn shell(args: &[String]) -> Option<Shell> {
    let (program, rest) = args.split_first()?;
    let (_, flags) = rest.split_last()?;
    let name = program.rsplit(['/', '\\']).next()?.to_ascii_lowercase();
    match name.as_str() {
        "bash" | "bash.exe" if posix(flags) => Some(Shell::Bash),
        "zsh" | "zsh.exe" if posix(flags) => Some(Shell::Zsh),
        "sh" | "sh.exe" if posix(flags) => Some(Shell::Sh),
        "powershell" | "powershell.exe" | "pwsh" | "pwsh.exe" if powershell(flags) => {
            Some(Shell::PowerShell)
        }
        "cmd" | "cmd.exe" if cmd(flags) => Some(Shell::Cmd),
        _ => None,
    }
}

fn posix(flags: &[String]) -> bool {
    matches!(flags, [flag] if matches!(flag.as_str(), "-c" | "-lc"))
        || matches!(flags, [login, command] if login == "-l" && command == "-c")
}

fn powershell(flags: &[String]) -> bool {
    let Some((command, options)) = flags.split_last() else {
        return false;
    };
    if !matches!(command.to_ascii_lowercase().as_str(), "-command" | "-c") {
        return false;
    }
    let mut options = options.iter();
    while let Some(flag) = options.next() {
        match flag.to_ascii_lowercase().as_str() {
            "-noprofile" | "-nologo" | "-noninteractive" => {}
            "-executionpolicy"
                if options.next().is_some_and(|policy| {
                    matches!(
                        policy.to_ascii_lowercase().as_str(),
                        "allsigned"
                            | "bypass"
                            | "default"
                            | "remotesigned"
                            | "restricted"
                            | "undefined"
                            | "unrestricted"
                    )
                }) => {}
            _ => return false,
        }
    }
    true
}

fn cmd(flags: &[String]) -> bool {
    let Some((command, options)) = flags.split_last() else {
        return false;
    };
    command.eq_ignore_ascii_case("/c")
        && options
            .iter()
            .all(|arg| matches!(arg.to_ascii_lowercase().as_str(), "/d" | "/s"))
}

/// The accepted grammar is limited to the exact output of shlex 1.3.0
/// try_join. Compare the whole re-encoding, including argument boundaries.
fn decode(line: &str) -> Option<Vec<String>> {
    let mut words = Vec::new();
    let mut input = line.chars().peekable();
    while input.peek().is_some() {
        let mut word = String::new();
        while let Some(letter) = input.next() {
            match letter {
                ' ' => break,
                '\'' => loop {
                    match input.next()? {
                        '\'' => break,
                        letter => word.push(letter),
                    }
                },
                '"' => loop {
                    match input.next()? {
                        '"' => break,
                        '\\' => match input.next()? {
                            letter @ ('\\' | '"') => word.push(letter),
                            _ => return None,
                        },
                        letter => word.push(letter),
                    }
                },
                letter => word.push(letter),
            }
        }
        words.push(word);
    }
    (join(&words)? == line).then_some(words)
}

fn join(words: &[String]) -> Option<String> {
    if words.iter().any(|word| word.contains('\0')) {
        return None;
    }
    Some(
        words
            .iter()
            .map(|word| quote(word))
            .collect::<Vec<_>>()
            .join(" "),
    )
}

// Reference format: https://github.com/comex/rust-shlex/blob/1.3.0/src/bytes.rs
// Use the longest prefix with a valid quoting mode. Prefer bare words,
// then single quotes, then double quotes. This is only a comparison string.
fn quote(word: &str) -> String {
    if word.is_empty() {
        return "''".to_owned();
    }
    let mut quoted = String::new();
    let mut rest = word;
    while !rest.is_empty() {
        let (mut bare, mut single, mut double) = (true, true, true);
        let mut end = rest.len();
        for (at, c) in rest.char_indices() {
            let b = bare && (c.is_ascii_alphanumeric() || "+-./:@]_".contains(c));
            let s = single && (!"'\\^".contains(c) || (at == 0 && c == '^'));
            let d = double && !"$\x60!^".contains(c);
            if !(b || s || d) {
                end = at;
                break;
            }
            (bare, single, double) = (b, s, d);
        }
        let (part, next) = rest.split_at(end);
        if bare {
            quoted.push_str(part);
        } else if single {
            quoted.push('\'');
            quoted.push_str(part);
            quoted.push('\'');
        } else {
            quoted.push('"');
            for c in part.chars() {
                if matches!(c, '\\' | '"') {
                    quoted.push('\\');
                }
                quoted.push(c);
            }
            quoted.push('"');
        }
        rest = next;
    }
    quoted
}

#[cfg(test)]
mod tests;
