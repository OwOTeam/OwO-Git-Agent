use crate::model::Language;

pub const CLOSE_WINDOW: &str = "Is a window still open? Close it and run this again.";
pub const NO_WINDOW: &str = "no window";

pub(super) fn install_advice(detail: &str, language: Language) -> Option<String> {
    let (line, english, chinese, german) = if let Some(line) = detail.strip_suffix(CLOSE_WINDOW) {
        (
            line,
            CLOSE_WINDOW,
            "请关掉还开着的窗口再试。",
            "Schließe das noch offene Fenster und versuche es erneut.",
        )
    } else {
        (
            detail.strip_suffix(NO_WINDOW)?,
            NO_WINDOW,
            "找不到窗口程序",
            "Das Fensterprogramm fehlt",
        )
    };
    let text = match language {
        Language::English => english,
        Language::Chinese => chinese,
        Language::German => german,
    };
    Some(format!("{line}{text}"))
}

const REASONS: &[(&str, &str, &str, &str)] = &[
    ("git", "Git is at work", "Git 正在运行", "Git arbeitet noch"),
    (
        "answers",
        "the AI is writing an answer",
        "AI 正在回答",
        "Die KI schreibt noch eine Antwort",
    ),
    (
        "tasks",
        "an agent is working on a task",
        "智能体正在做任务",
        "Ein Agent arbeitet noch",
    ),
    (
        "terminals",
        "a command is running in a terminal",
        "终端里有命令在运行",
        "Ein Befehl läuft noch im Terminal",
    ),
    (
        "text",
        "the window has text that is not saved",
        "窗口里有文字没保存",
        "Im Fenster steht ungespeicherter Text",
    ),
];

const TOO_OLD: &str = "It is an older version that cannot say whether something is unfinished.";

/// What the command line says when it cannot safely close the old version.
pub fn unfinished_work(unfinished: Option<&[String]>) -> Option<String> {
    let Some(reasons) = unfinished else {
        return Some(format!(
            "{TOO_OLD} If nothing is,\nrun this again with --force."
        ));
    };
    if reasons.is_empty() {
        return None;
    }
    let lines: String = reasons
        .iter()
        .map(|reason| {
            let text = REASONS
                .iter()
                .find(|(name, ..)| *name == reason.as_str())
                .map_or(reason.as_str(), |(_, english, ..)| *english);
            format!("- {text}\n")
        })
        .collect();
    Some(format!(
        "{lines}Nothing was changed. Finish it and run this again, or add --force to break it off."
    ))
}

/// The starter tells people what to finish without inviting them to force it.
pub(super) fn busy_popup(detail: &str, language: Language) -> String {
    if detail.starts_with(TOO_OLD) {
        return match language {
            Language::English => "Close the old version before trying again.",
            Language::Chinese => "请先退出旧版再试。",
            Language::German => "Beende die alte Version und versuche es erneut.",
        }
        .to_owned();
    }
    let mut text = match language {
        Language::English => "Finish your work and try again.",
        Language::Chinese => "请先完成手头的事再试。",
        Language::German => "Schließe deine Arbeit ab und versuche es erneut.",
    }
    .to_owned();
    for reason in detail.lines().filter_map(|line| line.strip_prefix("- ")) {
        if let Some((_, english, chinese, german)) =
            REASONS.iter().find(|(_, english, ..)| *english == reason)
        {
            text.push_str("\n• ");
            text.push_str(match language {
                Language::English => english,
                Language::Chinese => chinese,
                Language::German => german,
            });
        }
    }
    text
}

pub fn unpack_first(language: Language) -> &'static str {
    match language {
        Language::English => "Unzip the whole folder or download the installer.",
        Language::Chinese => "请先解压整个文件夹，或下载安装程序。",
        Language::German => {
            "Entpacke den ganzen Ordner oder lade das Installationsprogramm herunter."
        }
    }
}

/// Also recognized by the starter when the command succeeded with a warning.
pub const REGISTRATION_WARNING: &str = "The program could not be listed in Installed apps.";

pub fn registration_warning(language: Language) -> &'static str {
    match language {
        Language::English => REGISTRATION_WARNING,
        Language::Chinese => "无法将程序添加到“已安装的应用”。",
        Language::German => {
            "Das Programm konnte nicht unter „Installierte Apps“ eingetragen werden."
        }
    }
}
