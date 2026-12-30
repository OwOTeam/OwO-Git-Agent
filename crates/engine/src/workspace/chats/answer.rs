//! Answers a question in rounds: the model looks something up, gets it, and
//! goes on until it knows enough.

use std::sync::Arc;
use std::time::Instant;

use owo_git_domain::chat::{Consent, Question, Used};
use owo_git_domain::git_command::written;
use owo_git_domain::model::RepoEntry;
use owo_git_domain::prompt::limit;
use owo_git_domain::redact::Masked;
use owo_git_domain::task::Outcome as Ending;
use owo_git_domain::usage::Feature;
use serde_json::{Value, json};

use super::super::Workspace;
use super::super::lookups::MOST_CHARS;
use super::super::proposals::{Carried, Hand, Proposal};
use super::super::servers::Offer;
use super::super::tools::TOOLS;
use super::super::usage::Source;
use super::context::{Reading, Saved};
use super::looks::{LOOKS, about};
use super::tool_result::{Finished, PROPOSE, finish, logged_tool};
use crate::ai::{
    Call, Connected, Outcome, Progress, ProgressSender, Request, Round, ToolReason, ToolSpec,
};
use crate::error::{EngineError, Result};
use crate::git::Git;

/// Enough for a thorough search. More is usually going round in circles.
const MOST_ROUNDS: usize = 16;
/// All results together. Each round sends them again.
const MOST_TOGETHER: usize = 300_000;

pub(super) struct Answered {
    pub text: String,
    pub source: Source,
    pub used: Vec<Used>,
    pub reasons: Vec<Option<ToolReason>>,
    pub context: Option<Saved>,
}

/// One question while it is being answered.
struct Turn<'a> {
    workspace: &'a Arc<Workspace>,
    repo: &'a RepoEntry,
    git: Git,
    offers: Vec<Offer>,
    progress: &'a ProgressSender,
    used: Vec<Used>,
    reasons: Vec<Option<ToolReason>>,
    /// No need to search the same tree again until something could have changed.
    failed_reads: Vec<(Value, EngineError)>,
    /// Characters of the results so far.
    spent: usize,
}

impl Workspace {
    pub(super) async fn answer(
        self: &Arc<Self>,
        repo: &RepoEntry,
        model: &Connected,
        mut request: Request,
        mut reading: Reading,
        progress: &ProgressSender,
    ) -> Result<Answered> {
        tell(progress, Progress::Model { local: model.local }).await?;
        let (offers, missing) = self.offers(repo).await;
        request.tools = specs(&offers);
        let mut turn = Turn {
            workspace: self,
            repo,
            git: Git::new(&repo.path),
            offers,
            progress,
            reasons: vec![None; missing.len()],
            failed_reads: Vec::new(),
            used: missing,
            spent: 0,
        };
        let mut previous_failure: Option<Call> = None;
        let mut texts: Vec<String> = Vec::new();
        let mut source: Option<Source> = None;
        loop {
            let answer = self.ask(model, &request, progress, &repo.id, Feature::Chat);
            let answer = answer.await?;
            let context = reading.round(&answer.source);
            tell(progress, Progress::Context { context }).await?;
            source = Some(match source {
                Some(before) => before.and(answer.source),
                None => answer.source,
            });
            let calls = answer.reply.calls;
            if !answer.text.trim().is_empty() {
                texts.push(answer.text.trim_end().to_owned());
            }
            if calls.is_empty() || request.rounds.len() > MOST_ROUNDS {
                break;
            }
            if !texts.is_empty() {
                let text = "\n\n".to_owned();
                tell(progress, Progress::Text { text }).await?;
            }
            let enough = request.rounds.len() == MOST_ROUNDS;
            let mut outcomes = Vec::new();
            for call in calls {
                let mut result = turn.carry_out(&call, enough).await?;
                if result.failed
                    && previous_failure
                        .as_ref()
                        .is_some_and(|last| last.name == call.name && last.input == call.input)
                {
                    result
                        .text
                        .push_str(" Do not retry with the same arguments.");
                }
                previous_failure = (result.failed && call.input.is_some()).then_some(call);
                turn.spent += result.text.chars().count();
                outcomes.push(result);
            }
            request.rounds.push(Round {
                said: answer.reply.said,
                outcomes,
            });
        }
        let source = source.ok_or_else(|| EngineError::code("ai_empty_reply"))?;
        if texts.is_empty() {
            return Err(EngineError::code("ai_empty_reply"));
        }
        Ok(Answered {
            text: texts.join("\n\n"),
            source,
            used: turn.used,
            reasons: turn.reasons,
            context: reading.saved(),
        })
    }
}

async fn tell(progress: &ProgressSender, event: Progress) -> Result<()> {
    let sent = progress.send(event).await;
    sent.map_err(|_| EngineError::code("cancelled"))
}

fn specs(offers: &[Offer]) -> Vec<ToolSpec> {
    let own = TOOLS
        .iter()
        .filter(|tool| !matches!(tool.name, "talk" | "talks" | "ask_talk"))
        .chain(LOOKS)
        .map(|tool| ToolSpec {
            name: tool.name.to_owned(),
            about: tool.about.to_owned(),
            schema: tool.schema(),
        });
    let mut specs: Vec<ToolSpec> = own.collect();
    specs.push(ToolSpec {
        name: PROPOSE.to_owned(),
        about: "Proposes one Git command. The user sees what it will do and decides. \
                Then it is carried out, and you get the result. For example \
                [\"switch\", \"-c\", \"fix/login\"]."
            .to_owned(),
        schema: json!({ "type": "object", "required": ["args"], "additionalProperties": false,
            "properties": { "args": { "type": "array", "items": { "type": "string" },
                "description": "The words after `git`, one entry each" } } }),
    });
    specs.extend(offers.iter().map(|offer| ToolSpec {
        name: offer.name.clone(),
        about: offer.tool.about.clone(),
        schema: offer.tool.schema.clone(),
    }));
    specs
}

impl Turn<'_> {
    async fn carry_out(&mut self, call: &Call, enough: bool) -> Result<Outcome> {
        let refuse = |text: &str| Outcome {
            id: call.id.clone(),
            text: text.to_owned(),
            failed: true,
        };
        if enough || self.spent > MOST_TOGETHER {
            return Ok(refuse(
                "No more tools for this question. Answer with what you know, and say what is missing.",
            ));
        }
        let Some(input) = &call.input else {
            return Ok(refuse("The arguments were not valid JSON. Try again."));
        };
        let offer = self.offers.iter().find(|offer| offer.name == call.name);
        let offer = offer.cloned();
        self.used.push(Used {
            tool: offer
                .as_ref()
                .map_or(call.name.clone(), |offer| offer.tool.name.clone()),
            about: match &offer {
                Some(_) => shown(input),
                None if call.name == PROPOSE => written(&args(input)),
                None => about(input),
            },
            server: offer.as_ref().map(|offer| offer.server.clone()),
            outcome: Ending::Running,
        });
        if let Some(used) = self.used.last().cloned() {
            tell(self.progress, Progress::Tool { used }).await?;
        }
        let start = Instant::now();
        let tool = logged_tool(&call.name, offer.is_some());
        if offer.is_some() || call.name == PROPOSE {
            self.failed_reads.clear();
        }
        let result = match &offer {
            Some(offer) => self.use_server(offer, input).await.map(|text| (text, None)),
            None if call.name == PROPOSE => {
                self.propose(args(input)).await.map(|text| (text, None))
            }
            None => self.lookup(&call.name, input).await,
        };
        let Finished {
            text,
            about,
            outcome,
            reason,
        } = finish(tool, start, result)?;
        if let Some(used) = self.used.last_mut() {
            used.outcome = outcome;
            if let Some(actual) = &about {
                used.about.clone_from(actual);
            }
        }
        self.reasons.push(reason.clone());
        tell(
            self.progress,
            Progress::ToolEnded {
                outcome,
                about,
                reason,
            },
        )
        .await?;
        Ok(Outcome {
            id: call.id.clone(),
            text,
            failed: outcome != Ending::Done,
        })
    }

    async fn lookup(&mut self, name: &str, input: &Value) -> Result<(String, Option<String>)> {
        if name == "read_file"
            && let Some((_, error)) = self.failed_reads.iter().find(|(args, _)| args == input)
        {
            return Err(error.clone());
        }
        let result = self
            .workspace
            .look_closer(self.repo, &self.git, name, input)
            .await;
        if name == "read_file"
            && let Err(error) = &result
        {
            self.failed_reads.push((input.clone(), error.clone()));
        }
        result
    }

    async fn use_server(&self, offer: &Offer, input: &Value) -> Result<String> {
        if !self.workspace.is_allowed(offer) {
            let question = Question::Tool {
                server: offer.server.clone(),
                tool: offer.tool.name.clone(),
                about: shown(input),
            };
            match self.workspace.ask_user(self.progress, question).await? {
                Consent::No => {
                    return Err(EngineError::new("ai_user_declined", "The user said no."));
                }
                Consent::Once => {}
                Consent::Always => self.workspace.allow_always(offer)?,
            }
        }
        let (text, failed) = self.workspace.use_offer(offer, input).await?;
        let (text, _) = limit(&Masked::default().mask(&text), MOST_CHARS);
        if failed {
            return Err(EngineError::new("ai_tool_failed", text));
        }
        Ok(text)
    }

    /// Shows what a command will do, asks, and carries it out.
    async fn propose(&self, args: Vec<String>) -> Result<String> {
        let proposal =
            match Proposal::read(self.git.clone(), self.git.path().to_owned(), args).await? {
                Ok(proposal) => proposal,
                Err(why) => return Err(EngineError::new("ai_command_denied", why)),
            };
        let project = self.repo.id.clone();
        let seen = self
            .workspace
            .show_proposal(&project, &proposal, Hand::This)
            .await?;
        if let Some(why) = seen
            .rehearsal
            .as_ref()
            .and_then(|shown| shown.fails.as_deref())
            && ((why.contains("pathspec") && why.contains("did not match"))
                || why.starts_with("fatal: bad source, source="))
        {
            return Err(EngineError::new("file_missing", why));
        }
        let question = Question::Git {
            operation: proposal.operation,
            command: proposal.written(),
            rehearsal: seen.rehearsal.clone(),
        };
        if self.workspace.ask_user(self.progress, question).await? == Consent::No {
            let text = "The user looked at it and said no. Do not try another way.";
            return Err(EngineError::new("ai_user_declined", text));
        }
        let workspace = Arc::clone(self.workspace);
        // On its own: neither closing the window nor the end of the service may
        // stop Git in the middle.
        let work = self.workspace.changes.spawn(async move {
            workspace
                .carry_out_proposal(&project, &proposal, &seen, Hand::This)
                .await
        });
        let result = work.await;
        tell(self.progress, Progress::Changed).await?;
        let carried = result.map_err(|error| EngineError::broken("git_failed", &error))??;
        match carried {
            Carried::Changed | Carried::Ready => {
                let text = "The project changed while the user was deciding. Look again.";
                Err(EngineError::new("git_outdated_view", text))
            }
            Carried::Ended { fine: true, said } => Ok(said),
            Carried::Ended { fine: false, said } => Err(EngineError::new("git_failed", said)),
        }
    }
}

fn args(input: &Value) -> Vec<String> {
    let words = input["args"].as_array().into_iter().flatten();
    let mut words: Vec<String> = words
        .map(|word| word.as_str().unwrap_or_default().to_owned())
        .collect();
    // Some models repeat the name of the program.
    if words.first().is_some_and(|word| word == "git") {
        words.remove(0);
    }
    words
}

/// What is sent to a server, for the user.
fn shown(input: &Value) -> String {
    let text = match input.as_object() {
        Some(fields) if fields.is_empty() => String::new(),
        _ => serde_json::to_string_pretty(input).unwrap_or_default(),
    };
    text.chars().take(2_000).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn takes_the_words_of_a_command_the_way_models_write_them() {
        assert_eq!(args(&json!({ "args": ["git", "push"] })), ["push"]);
        assert!(args(&json!({ "args": "push" })).is_empty());
        assert_eq!(shown(&json!({})), "");
        assert_eq!(shown(&json!({ "a": 1 })), "{\n  \"a\": 1\n}");
    }

    #[test]
    fn every_tool_has_a_name_providers_accept() {
        let mut names: Vec<String> = specs(&[]).into_iter().map(|spec| spec.name).collect();
        for name in &names {
            assert!(name.chars().all(|c| c.is_ascii_lowercase() || c == '_'));
        }
        let all = names.len();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), all);
    }
}
