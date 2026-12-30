//! What people read who open the program from the menu of the system, if it does
//! not open. Nobody sees there what is printed, so it appears in a message of
//! the system, and in the language of the system.
//!
//! The command line always speaks English. What it prints is where the message
//! begins, because on Windows another program shows it and knows nothing else.

use crate::model::Language;

mod installation;
pub use installation::{
    CLOSE_WINDOW, NO_WINDOW, REGISTRATION_WARNING, registration_warning, unfinished_work,
    unpack_first,
};

const NOT_OURS: &str = "It does not answer like this program.";

/// What to do, for people who see nothing but this.
pub const GET_GIT: &str =
    "Get it from https://git-scm.com/downloads and open OwO! Git Agent again.";

pub fn old_git(found: &str) -> String {
    format!("This one is {found}. {GET_GIT}")
}

/// `why` is `None` if something answers that is not this program.
pub fn taken_port(port: u16, why: Option<&str>) -> String {
    format!(
        "Port {port}: {}\nEnd the program that uses it, or set the variable \
         OWO_GIT_AGENT_PORT to another number, for example {}.",
        why.unwrap_or(NOT_OURS),
        another(port)
    )
}

fn another(port: u16) -> u16 {
    if port == u16::MAX { port - 1 } else { port + 1 }
}

pub fn see_logs(folder: &str) -> String {
    format!("see {folder}")
}

/// The program was started and ended without a reason.
pub fn ended_at_once(status: &str, language: Language) -> String {
    match language {
        Language::English => format!("It ended at once ({status}). Please install it again."),
        Language::Chinese => format!("程序一启动就结束了（{status}）。请重新安装。"),
        Language::German => {
            format!("Das Programm endete sofort ({status}). Bitte installiere es noch einmal.")
        }
    }
}

/// The program could not be started at all.
pub fn not_started(program: &str, error: &str, language: Language) -> String {
    let again = match language {
        Language::English => "Please install it again.",
        Language::Chinese => "请重新安装。",
        Language::German => "Bitte installiere es noch einmal.",
    };
    format!("{program}: {error}\n{again}")
}

/// `said` is what the command line prints about a failure: a sentence with its
/// code in brackets, and what else is known in the lines below. What has no
/// translation stays in English.
pub fn told(said: &str, language: Language) -> String {
    translated(said, language).unwrap_or_else(|| said.to_owned())
}

fn translated(said: &str, language: Language) -> Option<String> {
    let (code, name, detail) = parts(said)?;
    if name == "service_busy" {
        return Some(installation::busy_popup(detail, language));
    }
    let (_, chinese, german) = WORDS.iter().find(|(known, ..)| *known == name)?;
    let sentence = match language {
        Language::English => return None,
        Language::Chinese => chinese,
        Language::German => german,
    };
    // The words of another program, for example of the system, stay as they are.
    let more = advice(name, detail, language).unwrap_or_else(|| detail.to_owned());
    let text = format!("{sentence} ({code})\n{more}");
    Some(text.trim_end().to_owned())
}

fn parts(said: &str) -> Option<(&str, &str, &str)> {
    let (first, detail) = said.split_once('\n').unwrap_or((said, ""));
    let (_, code) = first.trim_end().strip_suffix(')')?.rsplit_once('(')?;
    let (_, name) = code.split_once('_')?;
    (code == crate::codes::find(name).full()).then_some((code, name, detail))
}

pub fn git_is_missing(said: &str) -> bool {
    matches!(parts(said), Some((_, "git_not_found", _)))
}

pub fn git_download_question(language: Language) -> &'static str {
    match language {
        Language::English => "Git was not found. Open the download page?",
        Language::Chinese => "找不到 Git，要打开下载页吗？",
        Language::German => "Git wurde nicht gefunden. Möchtest du die Downloadseite öffnen?",
    }
}

/// Everything that can happen between the click and the window.
const WORDS: &[(&str, &str, &str)] = &[
    (
        "git_not_found",
        "没有安装 Git，或者不在 PATH 里",
        "Git ist nicht installiert oder nicht im PATH",
    ),
    (
        "git_too_old",
        "需要 Git 2.45 或更新的版本",
        "Git 2.45 oder neuer wird benötigt",
    ),
    (
        "port_in_use",
        "端口被另一个程序占用了",
        "Ein anderes Programm benutzt den Port",
    ),
    (
        "start_failed",
        "服务没有及时启动",
        "Der Dienst ist nicht rechtzeitig gestartet",
    ),
    (
        "install_failed",
        "无法安装程序",
        "Das Programm konnte nicht installiert werden",
    ),
    ("not_running", "服务没有在运行", "Der Dienst läuft nicht"),
    (
        "request_failed",
        "正在运行的服务给出了意外的回答",
        "Der laufende Dienst hat unerwartet geantwortet",
    ),
    (
        "signed_out",
        "没有有效的登录令牌",
        "Es gibt kein gültiges Token für die Anmeldung",
    ),
    (
        "io_failed",
        "文件无法读取或写入",
        "Eine Datei konnte nicht gelesen oder geschrieben werden",
    ),
    (
        "bad_file",
        "一个数据文件已损坏，程序没有改动它",
        "Eine Datei mit Daten ist beschädigt und wurde nicht verändert",
    ),
    (
        "newer_file",
        "数据文件来自更新的版本",
        "Eine Datei mit Daten stammt von einer neueren Version",
    ),
    (
        "no_home_folder",
        "找不到你的用户文件夹",
        "Dein Benutzerordner wurde nicht gefunden",
    ),
    (
        "unexpected",
        "发生了意外错误",
        "Etwas Unerwartetes ist passiert",
    ),
];

/// Reads the sentences from above again. `None` if it is something else.
fn advice(name: &str, detail: &str, language: Language) -> Option<String> {
    let is_chinese = language == Language::Chinese;
    let get_git = match is_chinese {
        true => "请从 https://git-scm.com/downloads 下载安装，再重新打开 OwO! Git Agent。",
        false => {
            "Du bekommst es unter https://git-scm.com/downloads. Öffne OwO! Git Agent danach noch einmal."
        }
    };
    match name {
        "install_failed" => installation::install_advice(detail, language),
        "git_not_found" => (detail == GET_GIT).then(|| get_git.to_owned()),
        "git_too_old" => {
            let found = detail.strip_prefix("This one is ")?;
            let found = found.strip_suffix(GET_GIT)?.strip_suffix(". ")?;
            Some(match is_chinese {
                true => format!("现在的是 {found}。{get_git}"),
                false => format!("Vorhanden ist {found}. {get_git}"),
            })
        }
        "port_in_use" => {
            let (port, rest) = detail.strip_prefix("Port ")?.split_once(": ")?;
            let next = another(port.parse().ok()?);
            let (why, _) = rest.rsplit_once('\n')?;
            Some(if is_chinese {
                let why = if why == NOT_OURS {
                    "在那里回答的不是这个程序。"
                } else {
                    why
                };
                format!(
                    "端口 {port}：{why}\n请关掉占用它的程序，或者把环境变量 OWO_GIT_AGENT_PORT \
                     设成别的号码，例如 {next}。"
                )
            } else {
                let why = if why == NOT_OURS {
                    "Dort antwortet nicht dieses Programm."
                } else {
                    why
                };
                format!(
                    "Port {port}: {why}\nBeende das Programm, das ihn benutzt, oder setze die \
                     Umgebungsvariable OWO_GIT_AGENT_PORT auf eine andere Zahl, zum Beispiel {next}."
                )
            })
        }
        "start_failed" => {
            let folder = detail.strip_prefix("see ")?;
            Some(match is_chinese {
                true => format!("原因写在日志里：{folder}"),
                false => format!("Der Grund steht im Protokoll: {folder}"),
            })
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codes;

    /// As `main.rs` prints it.
    fn printed(name: &str, detail: &str) -> String {
        let code = codes::find(name);
        format!("{} ({})\n{detail}", code.message, code.full())
    }

    #[test]
    fn says_what_is_wrong_and_what_to_do_in_the_language_of_the_system() {
        let missing = printed("git_not_found", GET_GIT);
        assert_eq!(told(&missing, Language::English), missing);
        assert_eq!(
            told(&missing, Language::Chinese),
            "没有安装 Git，或者不在 PATH 里 (00101_git_not_found)\n\
             请从 https://git-scm.com/downloads 下载安装，再重新打开 OwO! Git Agent。"
        );
        assert_eq!(
            told(&missing, Language::German),
            "Git ist nicht installiert oder nicht im PATH (00101_git_not_found)\n\
             Du bekommst es unter https://git-scm.com/downloads. Öffne OwO! Git Agent danach noch einmal."
        );
        let old = printed("git_too_old", &old_git("2.39.1.windows.1"));
        let chinese = told(&old, Language::Chinese);
        assert!(
            chinese.contains("现在的是 2.39.1.windows.1。请从"),
            "{chinese}"
        );
        let german = told(&old, Language::German);
        assert!(
            german.contains("Vorhanden ist 2.39.1.windows.1. Du"),
            "{german}"
        );
        let late = printed("start_failed", &see_logs("/home/ann/logs"));
        assert!(told(&late, Language::Chinese).ends_with("\n原因写在日志里：/home/ann/logs"));
        assert!(told(&late, Language::German).ends_with(" im Protokoll: /home/ann/logs"));
    }

    #[test]
    fn names_the_port_and_another_one() {
        let taken = printed("port_in_use", &taken_port(7421, None));
        assert!(taken.contains("\nPort 7421: It does not answer like this program.\nEnd "));
        let chinese = told(&taken, Language::Chinese);
        assert!(
            chinese.contains("\n端口 7421：在那里回答的不是这个程序。\n"),
            "{chinese}"
        );
        assert!(chinese.ends_with("例如 7422。"), "{chinese}");
        let german = told(&taken, Language::German);
        assert!(
            german.contains("\nPort 7421: Dort antwortet nicht"),
            "{german}"
        );
        assert!(german.ends_with("zum Beispiel 7422."), "{german}");
        // What the system says itself is not translated.
        let slow = printed(
            "port_in_use",
            &taken_port(u16::MAX, Some("timed out: a\nb")),
        );
        let german = told(&slow, Language::German);
        assert!(
            german.contains("\nPort 65535: timed out: a\nb\nBeende "),
            "{german}"
        );
        assert!(german.ends_with("zum Beispiel 65534."), "{german}");
    }

    #[test]
    fn what_is_not_known_stays_as_it_is() {
        for said in [
            "",
            "thread 'main' panicked",
            &printed("git_dirty", "a.txt"),
            "It ended (badly)\nx",
        ] {
            assert_eq!(told(said, Language::Chinese), said);
        }
        let denied = told(&printed("io_failed", "Permission denied"), Language::German);
        assert!(
            denied.ends_with("(00002_io_failed)\nPermission denied"),
            "{denied}"
        );
        let bare = told(&printed("signed_out", ""), Language::Chinese);
        assert_eq!(bare, "没有有效的登录令牌 (10001_signed_out)");
    }

    #[test]
    fn every_sentence_belongs_to_a_code() {
        for (name, chinese, german) in WORDS {
            assert_eq!(codes::find(name).name, *name);
            assert!(!chinese.is_ascii() && !german.is_empty());
        }
    }

    #[test]
    fn busy_install_explains_the_work_without_offering_to_interrupt_it() {
        let unfinished = ["tasks".into(), "terminals".into(), "text".into()];
        let detail = unfinished_work(Some(&unfinished)).unwrap();
        let said = printed("service_busy", &detail);
        for (language, work) in [
            (Language::English, "an agent is working on a task"),
            (Language::Chinese, "智能体正在做任务"),
            (Language::German, "Ein Agent arbeitet noch"),
        ] {
            let popup = told(&said, language);
            assert!(
                popup.contains(work) && !popup.contains("--force"),
                "{popup}"
            );
            let old = printed("service_busy", &unfinished_work(None).unwrap());
            assert!(!told(&old, language).contains("--force"));
        }
    }

    #[test]
    fn the_extraction_and_registration_messages_are_localized() {
        for (language, unpack, apps) in [
            (
                Language::English,
                "Unzip the whole folder",
                "Installed apps",
            ),
            (Language::Chinese, "解压整个文件夹", "已安装的应用"),
            (
                Language::German,
                "Entpacke den ganzen Ordner",
                "Installierte Apps",
            ),
        ] {
            assert!(unpack_first(language).contains(unpack));
            assert!(registration_warning(language).contains(apps));
        }
    }
}
