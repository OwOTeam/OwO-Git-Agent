//! What a tool of Claude Code does, by its name.

use owo_git_domain::work::What;
use owo_git_domain::work::category::Category;
use owo_git_domain::work::quotes::quoted;
use serde_json::Value;

/// How messages to other conversations are sent. Other servers have tools of
/// the same name, for mail for example.
const MESSAGES: &[&str] = &["SendMessage", "mcp__ccd_session_mgmt__send_message"];

/// A message to another conversation: to whom, and the words.
pub fn message<'a>(name: &str, input: &'a Value) -> Option<(&'a str, &'a str)> {
    if !MESSAGES.contains(&name) {
        return None;
    }
    let to = input["to"].as_str().or(input["session_id"].as_str())?;
    Some((to, input["message"].as_str().unwrap_or_default()))
}

/// Whether a tool starts a conversation of its own.
pub fn starts_talk(name: &str) -> bool {
    name.ends_with("start_session")
}

/// The id of something in the background that a tool stops. The older name of
/// the tool only knew commands.
pub fn stops<'a>(name: &str, input: &'a Value) -> Option<&'a str> {
    let is_stop = matches!(name, "TaskStop" | "KillShell");
    let ids = [&input["task_id"], &input["shell_id"]];
    ids.into_iter().find_map(Value::as_str).filter(|_| is_stop)
}

pub fn starts_helper(name: &str) -> bool {
    matches!(name, "Agent" | "Task")
}

/// Everything but the task list, which has to be followed.
pub fn what(name: &str, input: &Value) -> What {
    let text = |name: &str| input[name].as_str().unwrap_or_default().to_owned();
    if let Some((to, _)) = message(name, input) {
        let whom = Some(to.to_owned());
        return What::Told { whom };
    }
    if starts_talk(name) {
        let title = text("title");
        return What::Started {
            title,
            whom: None,
            helper: false,
        };
    }
    if let Some((server, tool)) = server_tool(name) {
        return What::Called { server, tool };
    }
    match name {
        "Edit" | "MultiEdit" | "Write" | "NotebookEdit" => {
            let path = input["file_path"]
                .as_str()
                .or(input["notebook_path"].as_str());
            What::Edited {
                folder: None,
                path: path.unwrap_or_default().to_owned(),
            }
        }
        "Bash" | "PowerShell" => {
            let background = input["run_in_background"].as_bool() == Some(true);
            What::ran(&text("description"), &text("command"), background)
        }
        "Monitor" => {
            let mut what = What::ran(&text("description"), &text("command"), true);
            // Whatever it looks at, it waits for news.
            if let What::Ran { category, .. } = &mut what {
                *category = Category::Wait;
            }
            what
        }
        _ if starts_helper(name) => What::Started {
            title: text("description"),
            whom: None,
            helper: true,
        },
        "AskUserQuestion" => questioned(input),
        // The user has to read the plan first.
        "ExitPlanMode" => What::Questioned {
            text: String::new(),
        },
        "Skill" => What::Loaded {
            skill: text("skill"),
        },
        _ => What::Other {
            name: name.to_owned(),
        },
    }
}

/// The tool of Codex that asks the user and waits for the answer.
pub const CODEX_ASKS: &str = "request_user_input";

/// What the user is asked. Both agents write it down in the same way.
pub fn questioned(input: &Value) -> What {
    let questions = input["questions"].as_array().into_iter().flatten();
    let texts = questions.filter_map(|one| one["question"].as_str());
    let text = quoted(&texts.collect::<Vec<_>>().join("\n"));
    What::Questioned { text }
}

/// The parts of a name such as `mcp__github__list_issues`.
pub fn server_tool(name: &str) -> Option<(String, String)> {
    let (server, tool) = name.strip_prefix("mcp__")?.split_once("__")?;
    Some((server.to_owned(), tool.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn mail_is_no_message_to_a_conversation() {
        let input = json!({ "to": "local_a", "message": "Go on" });
        let whom = Some("local_a".to_owned());
        assert_eq!(what("SendMessage", &input), What::Told { whom });
        let mail = what("mcp__mail__send_message", &input);
        let (server, tool) = ("mail".to_owned(), "send_message".to_owned());
        assert_eq!(mail, What::Called { server, tool });
    }

    #[test]
    fn a_command_keeps_its_secrets() {
        let input = json!({ "command": "TOKEN=x cargo test", "description": "Run the tests" });
        let ran = What::ran("Run the tests", "TOKEN=••• cargo test", false);
        assert_eq!(what("Bash", &input), ran);
        // Without being asked, it is not told at all.
        let told = serde_json::to_string(&ran).unwrap();
        assert!(!told.contains("cargo"), "{told}");
        let What::Ran {
            category,
            background,
            ..
        } = what("Monitor", &input)
        else {
            panic!()
        };
        assert_eq!((category, background), (Category::Wait, true));
        let named = What::Other {
            name: "Read".to_owned(),
        };
        assert_eq!(what("Read", &json!({ "file_path": "/a" })), named);
    }
}
