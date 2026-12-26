//! What an act looks like from outside.

use super::Doing;
use crate::work::What;

/// `None` if it says nothing about what the agent is doing.
pub fn doing(what: &What) -> Option<Doing> {
    let doing = match what {
        What::Asked { .. } => Doing::Thinks,
        What::Answered { .. } | What::Committed { .. } | What::Questioned { .. } => return None,
        What::Edited { folder, path } => Doing::Edits {
            path: match folder {
                Some(_) => path.clone(),
                // Where it lies outside of the project is nobody's business.
                None => name_of(path).to_owned(),
            },
        },
        What::Ran { note, category, .. } => Doing::Runs {
            note: note.clone(),
            category: *category,
        },
        What::Started { title, .. } => Doing::HandsOut {
            title: title.clone(),
        },
        What::Told { whom } => Doing::Tells { whom: whom.clone() },
        What::Called { server, tool } => Doing::Calls {
            server: server.clone(),
            tool: tool.clone(),
        },
        What::Loaded { skill } => Doing::Loads {
            skill: skill.clone(),
        },
        What::Planned { .. } => Doing::Plans,
        What::Other { name } => match &name[..] {
            "Read" | "Grep" | "Glob" | "LS" | "NotebookRead" => Doing::Reads,
            "WebSearch" | "WebFetch" | "web__run" => Doing::LooksUp,
            // They only look after something that has its own place. The last two
            // are from Codex.
            "TaskOutput" | "BashOutput" | "TaskStop" | "KillShell" | "write_stdin" | "wait" => {
                return None;
            }
            // Nobody took it.
            "proposal" => return None,
            _ => Doing::Uses { tool: name.clone() },
        },
    };
    Some(doing)
}

fn name_of(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}
