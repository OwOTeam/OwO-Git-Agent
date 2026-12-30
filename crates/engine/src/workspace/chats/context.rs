//! A third file, since 1.0.0 reads both the conversation and the tool reasons.

use std::path::{Path, PathBuf};

use owo_git_domain::chat::ContextBreakdown;
use owo_git_domain::usage::Tokens;
use serde::{Deserialize, Serialize};

use super::{Chat, Said};
use crate::ai::{ChatContext, Speaker};
use crate::error::Result;
use crate::store::{read_json, write_json};
use crate::workspace::usage::Source;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Saved {
    context: ChatContext,
    /// What came in on the very first request of the conversation, if known.
    base: Option<First>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct First {
    provider: String,
    model: String,
    input: Option<u64>,
}

impl First {
    fn matches(&self, source: &Source) -> bool {
        self.provider == source.provider && self.model == source.model
    }
}

pub(super) struct Reading {
    messages: usize,
    omitted: usize,
    base: Option<First>,
    first: Option<First>,
    one_model: bool,
    last: Option<ChatContext>,
}

impl Reading {
    pub(super) fn new(file: Option<&Path>, earlier: &[Said], omitted: usize) -> Self {
        let base = file
            .and_then(read)
            .filter(|saved| saved.context.messages <= earlier.len())
            .and_then(|saved| saved.base)
            .filter(|base| {
                earlier.iter().all(|message| {
                    message.speaker == Speaker::User
                        || message
                            .source
                            .as_ref()
                            .is_some_and(|source| base.matches(source))
                })
            });
        Self {
            messages: earlier.len() + 2,
            omitted,
            base,
            first: None,
            one_model: true,
            last: None,
        }
    }

    pub(super) fn round(&mut self, source: &Source) -> Option<ChatContext> {
        let first = self.first.get_or_insert_with(|| First {
            provider: source.provider.clone(),
            model: source.model.clone(),
            input: source.tokens.and_then(sent),
        });
        self.one_model &= first.matches(source);
        if self.messages == 2 && self.base.is_none() {
            self.base = Some(first.clone());
        }
        self.last = self.count(source);
        self.last.clone()
    }

    /// `None` if the provider did not say what the request took.
    fn count(&self, source: &Source) -> Option<ChatContext> {
        let tokens = source.tokens?;
        let sent = sent(tokens)?;
        let total = sent.checked_add(tokens.output)?;
        // Other models count differently, so there is nothing to compare.
        let first = self.first.as_ref().filter(|_| self.one_model);
        let base = self
            .base
            .as_ref()
            .filter(|base| self.one_model && base.matches(source));
        Some(ChatContext {
            provider: source.provider.clone(),
            model: source.model.clone(),
            total,
            breakdown: ContextBreakdown::from_counts(
                sent,
                tokens.output,
                first.and_then(|first| first.input),
                base.and_then(|base| base.input),
                self.omitted,
            )?,
            messages: self.messages,
            omitted: self.omitted,
        })
    }

    pub(super) fn saved(self) -> Option<Saved> {
        Some(Saved {
            context: self.last?,
            base: self.base.filter(|_| self.one_model),
        })
    }
}

/// Everything that went to the model, also what it still had in its cache.
fn sent(tokens: Tokens) -> Option<u64> {
    tokens
        .input
        .checked_add(tokens.cached)?
        .checked_add(tokens.cache_write)
}

pub(super) fn file(first: &Path) -> PathBuf {
    let project = first.parent().unwrap_or(first);
    let chats = project.parent().unwrap_or(project);
    chats
        .with_extension("context")
        .join(project.file_name().unwrap_or_default())
        .join(first.file_name().unwrap_or_default())
}

fn read(first: &Path) -> Option<Saved> {
    let saved: Saved = read_json(&file(first)).ok().flatten()?;
    let context = &saved.context;
    (context.messages >= 2
        && context.omitted <= context.messages - 2
        && context.breakdown.accounts_for(context.total))
    .then_some(saved)
}

pub(super) fn shown(first: &Path, messages: usize) -> Option<ChatContext> {
    let saved = read(first)?;
    (saved.context.messages == messages).then_some(saved.context)
}

pub(super) fn write(
    first: &Path,
    chat: &Chat,
    saved: Option<Saved>,
) -> Result<Option<ChatContext>> {
    let side = file(first);
    // Two windows may have asked from the same history. A count for the
    // shorter history is no longer suitable for the combined conversation.
    let saved = saved.filter(|saved| saved.context.messages == chat.messages.len());
    let mut before = None;
    let written = saved.filter(|saved| {
        match read_json::<Saved>(&side) {
            Ok(found) => before = found,
            Err(error) if error.code == "bad_file" => {}
            Err(_) => return false,
        }
        if let Err(error) = write_json(&side, saved) {
            tracing::warn!(code = error.code, "could not save chat context");
            return false;
        }
        true
    });
    if let Err(error) = write_json(first, chat) {
        if written.is_some() {
            let restored = match before {
                Some(before) => write_json(&side, &before),
                None => std::fs::remove_file(&side).map_err(Into::into),
            };
            if let Err(error) = restored {
                tracing::warn!(code = error.code, "could not restore chat context");
            }
        }
        return Err(error);
    }
    Ok(written.map(|saved| saved.context))
}
