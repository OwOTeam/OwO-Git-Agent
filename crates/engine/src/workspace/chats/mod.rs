//! Questions to the model about a project, kept until the user deletes them.
//! Kept next to the other data of this program, outside the repositories.

mod answer;
mod context;
mod looks;
mod questions;
mod reasons;
mod tool_result;

use std::path::PathBuf;
use std::sync::Arc;

use owo_git_domain::chat::Used;
use owo_git_domain::model::Language;
use owo_git_domain::prompt;
use serde::{Deserialize, Serialize};

use super::assistant::snapshot;
use super::board::{fingerprint_now, now};
use super::usage::Source;
use super::{Workspace, lock};
use crate::ai::{ChatContext, Effort, Message, ProgressSender, Request, Speaker, ToolReason};
use crate::error::{EngineError, Result};
use crate::git::Git;
use crate::store::{read_json, second_of_chat, write_json};
pub(super) use questions::Questions;

const TITLE_CHARS: usize = 60;
/// Older parts of a long conversation are kept, but no longer sent.
const SENT_CHARS: usize = 60_000;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Chat {
    pub id: String,
    pub title: String,
    pub created_at: String,
    pub updated_at: String,
    pub archived: bool,
    pub messages: Vec<Said>,
}

/// The conversation with the current reading joined for the interface.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatView {
    #[serde(flatten)]
    pub chat: Chat,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<ChatContext>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Said {
    pub speaker: Speaker,
    pub text: String,
    /// Who answered. `None` for the user, and for answers of older versions.
    #[serde(default)]
    pub source: Option<Source>,
    /// What was looked up and done for it.
    #[serde(default)]
    pub used: Vec<Used>,
    /// Joined for the interface only. The original file never gets this field.
    #[serde(skip_deserializing, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<Option<ToolReason>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChatSummary {
    pub id: String,
    pub title: String,
    pub updated_at: String,
    pub archived: bool,
    pub messages: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub context: Option<ChatContext>,
}

/// The answer, and the conversation it was added to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Answered {
    pub chat: ChatSummary,
    pub text: String,
    pub source: Source,
    pub used: Vec<Used>,
    pub reasons: Vec<Option<ToolReason>>,
}

impl Chat {
    fn summary(&self, context: Option<ChatContext>) -> ChatSummary {
        ChatSummary {
            id: self.id.clone(),
            title: self.title.clone(),
            updated_at: self.updated_at.clone(),
            archived: self.archived,
            messages: self.messages.len(),
            context,
        }
    }
}

impl Workspace {
    /// Latest first.
    pub fn chats(&self, id: &str) -> Result<Vec<ChatSummary>> {
        let folder = self.chat_folder(id)?;
        let mut chats = Vec::new();
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|ending| ending != "json") {
                continue;
            }
            // One damaged file does not hide the others.
            match read_json::<Chat>(&path) {
                Ok(Some(chat)) => {
                    let context = context::shown(&path, chat.messages.len());
                    chats.push(chat.summary(context));
                }
                Ok(None) => {}
                Err(error) => tracing::warn!(%error, "chat skipped"),
            }
        }
        chats.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(chats)
    }

    pub fn chat(&self, id: &str, chat: &str) -> Result<Chat> {
        let mut found = self.original_chat(id, chat)?;
        reasons::attach(&self.chat_file(id, chat)?, &mut found.messages);
        Ok(found)
    }

    pub fn chat_view(&self, id: &str, chat: &str) -> Result<ChatView> {
        let _writing = lock(&self.locks.chats);
        let file = self.chat_file(id, chat)?;
        let chat = self.chat(id, chat)?;
        let context = context::shown(&file, chat.messages.len());
        Ok(ChatView { chat, context })
    }

    fn original_chat(&self, id: &str, chat: &str) -> Result<Chat> {
        let file = self.chat_file(id, chat)?;
        read_json(&file)?.ok_or_else(|| EngineError::new("unknown_chat", chat))
    }

    pub fn change_chat(
        &self,
        id: &str,
        chat: &str,
        title: &str,
        archived: bool,
    ) -> Result<ChatSummary> {
        let title = title.trim();
        if title.is_empty() || title.chars().count() > 200 {
            return Err(EngineError::new("bad_request", "title"));
        }
        let _writing = lock(&self.locks.chats);
        let mut found = self.original_chat(id, chat)?;
        found.title = title.to_owned();
        found.archived = archived;
        let file = self.chat_file(id, chat)?;
        write_json(&file, &found)?;
        Ok(found.summary(context::shown(&file, found.messages.len())))
    }

    pub fn remove_chat(&self, id: &str, chat: &str) -> Result<()> {
        let _writing = lock(&self.locks.chats);
        self.original_chat(id, chat)?;
        let file = self.chat_file(id, chat)?;
        for side in [second_of_chat(&file), context::file(&file)] {
            match std::fs::remove_file(side) {
                Ok(()) => {}
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
        }
        Ok(std::fs::remove_file(file)?)
    }

    /// Answers a question from a fresh snapshot of the project. Without `chat`,
    /// a new conversation begins. It is saved once there is an answer.
    pub async fn ask_about(
        self: &Arc<Self>,
        id: &str,
        chat: Option<&str>,
        text: &str,
        language: Language,
        progress: &ProgressSender,
    ) -> Result<Answered> {
        let text = text.trim();
        if text.is_empty() {
            return Err(EngineError::code("bad_request"));
        }
        let question = Message {
            speaker: Speaker::User,
            text: text.to_owned(),
        };
        let (messages, reading) = {
            let _writing = lock(&self.locks.chats);
            let (file, earlier) = match chat {
                Some(chat) => (
                    Some(self.chat_file(id, chat)?),
                    self.original_chat(id, chat)?.messages,
                ),
                None => (None, Vec::new()),
            };
            let messages = recent(&earlier, question.clone());
            let omitted = earlier.len() + 1 - messages.len();
            let reading = context::Reading::new(file.as_deref(), &earlier, omitted);
            (messages, reading)
        };
        let repo = self.repo(id)?;
        let model = self.chat_model_for(&repo).await?;
        let snapshot = snapshot(&Git::new(&repo.path)).await?;
        let request = Request {
            system: prompt::assistant(language, &repo.name, &snapshot),
            messages,
            schema: None,
            effort: Effort::Medium,
            tools: Vec::new(),
            rounds: Vec::new(),
        };
        let answer = self
            .answer(&repo, &model, request, reading, progress)
            .await?;
        let answer::Answered {
            text,
            source,
            used,
            reasons,
            context,
        } = answer;
        // Read again: another window may have gone on with it meanwhile.
        let _writing = lock(&self.locks.chats);
        let mut chat = match chat {
            Some(chat) => self.original_chat(id, chat)?,
            None => Chat {
                id: fingerprint_now(&question.text),
                title: title(&question.text),
                created_at: now(),
                ..Chat::default()
            },
        };
        chat.messages.push(Said {
            speaker: Speaker::User,
            text: question.text,
            source: None,
            used: Vec::new(),
            reasons: Vec::new(),
        });
        chat.messages.push(Said {
            speaker: Speaker::Assistant,
            text: text.clone(),
            source: Some(source.clone()),
            used: used.clone(),
            reasons: Vec::new(),
        });
        chat.updated_at = now();
        // Whoever goes on with it wants to see it again.
        chat.archived = false;
        let file = self.chat_file(id, &chat.id)?;
        reasons::append(&file, chat.messages.len() - 1, &used, &reasons);
        let context = context::write(&file, &chat, context)?;
        Ok(Answered {
            chat: chat.summary(context),
            text,
            source,
            used,
            reasons,
        })
    }

    fn chat_folder(&self, id: &str) -> Result<PathBuf> {
        // The id comes from an address. Only known projects have a folder.
        let id = self.project(id)?.id;
        Ok(self.home.data.join("chats").join(id))
    }

    fn chat_file(&self, id: &str, chat: &str) -> Result<PathBuf> {
        if chat.is_empty() || !chat.chars().all(|c| c.is_ascii_hexdigit()) {
            return Err(EngineError::new("unknown_chat", chat));
        }
        Ok(self.chat_folder(id)?.join(format!("{chat}.json")))
    }
}

/// Only what was said goes to the model.
fn sent(said: &Said) -> Message {
    Message {
        speaker: said.speaker,
        text: said.text.clone(),
    }
}

/// The first line of the first question.
fn title(question: &str) -> String {
    let line = question.lines().next().unwrap_or_default().trim();
    if line.chars().count() <= TITLE_CHARS {
        return line.to_owned();
    }
    let start: String = line.chars().take(TITLE_CHARS - 1).collect();
    format!("{}…", start.trim_end())
}

/// The latest messages, beginning with one of the user, as models expect.
fn recent(earlier: &[Said], question: Message) -> Vec<Message> {
    let mut left = SENT_CHARS.saturating_sub(question.text.len());
    let fitting = earlier.iter().rev().take_while(|message| {
        let fits = message.text.len() <= left;
        left = left.saturating_sub(message.text.len());
        fits
    });
    let first = earlier.len() - fitting.count();
    let mut sent: Vec<Message> = earlier[first..]
        .iter()
        .skip_while(|message| message.speaker != Speaker::User)
        .map(sent)
        .collect();
    sent.push(question);
    sent
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_conversations_of_older_versions() {
        let old = r#"{ "id": "1f", "title": "Why?", "created_at": "", "updated_at": "",
            "archived": false, "messages": [{ "speaker": "assistant", "text": "So" }] }"#;
        let chat: Chat = serde_json::from_str(old).unwrap();
        assert_eq!(chat.messages[0].source, None);
    }

    fn said(speaker: Speaker, text: &str) -> Said {
        Said {
            speaker,
            text: text.to_owned(),
            source: None,
            used: Vec::new(),
            reasons: Vec::new(),
        }
    }

    #[test]
    fn the_first_question_names_the_conversation() {
        assert_eq!(title("What next?\nPlease be short."), "What next?");
        let long = title(&"word ".repeat(40));
        assert!(
            long.chars().count() <= TITLE_CHARS && long.ends_with("word…"),
            "{long}"
        );
    }

    #[test]
    fn sends_what_fits_and_starts_with_the_user() {
        let long = "x".repeat(SENT_CHARS / 2);
        let earlier = vec![
            said(Speaker::User, &long),
            said(Speaker::Assistant, &long),
            said(Speaker::User, "short"),
            said(Speaker::Assistant, "answer"),
        ];
        let question = sent(&said(Speaker::User, "now"));
        let messages = recent(&earlier, question.clone());
        // The long answer would still fit, but not the question before it.
        assert_eq!(
            messages,
            [sent(&earlier[2]), sent(&earlier[3]), question.clone()]
        );
        assert_eq!(recent(&[], question).len(), 1);
    }
}
