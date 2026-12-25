//! Answers a question in rounds: the model looks something up, gets it, and
//! goes on until it knows enough.

use std::sync::Arc;

use owo_git_domain::chat::{Consent, Question, Used};
use owo_git_domain::git_command::{Operation, written};
use owo_git_domain::model::RepoEntry;
use owo_git_domain::prompt::limit;
use owo_git_domain::proposal::{self, IN_GIT_FOLDER};
use owo_git_domain::redact::Masked;
use owo_git_domain::rehearsal::{Rehearsal, Traces};
use owo_git_domain::task::Outcome as Ending;
use owo_git_domain::usage::Feature;
use serde_json::{Value, json};

use super::super::Workspace;
use super::super::servers::Offer;
use super::super::tools::{TOOLS, explain};
use super::super::usage::Source;
use super::looks::{LOOKS, MOST_CHARS, about};
use crate::ai::{Call, Connected, Outcome, Progress, ProgressSender, Request, Round, ToolSpec};
use crate::error::{EngineError, Result};
use crate::git::{Git, Reach, Wish};

/// Enough for a thorough search. More is usually going round in circles.
const MOST_ROUNDS: usize = 16;
/// All results together. Each round sends them again.
const MOST_TOGETHER: usize = 300_000;
const PROPOSE: &str = "propose_git";

pub struct Answered {
    pub text: String,
    pub source: Source,
    pub used: Vec<Used>,
}

/// One question while it is being answered.
struct Turn<'a> {
    workspace: &'a Arc<Workspace>,
    repo: &'a RepoEntry,
    git: Git,
    offers: Vec<Offer>,
    progress: &'a ProgressSender,
    used: Vec<Used>,
    /// Characters of the results so far.
    spent: usize,
}

impl Workspace {
    pub(super) async fn answer(
        self: &Arc<Self>,
        repo: &RepoEntry,
        model: &Connected,
        mut request: Request,
        progress: &ProgressSender,
    ) -> Result<Answered> {
        let (offers, missing) = self.offers(repo).await;
        request.tools = specs(&offers);
        let mut turn = Turn {
            workspace: self,
            repo,
            git: Git::new(&repo.path),
            offers,
            progress,
            used: missing,
            spent: 0,
        };
        let mut texts: Vec<String> = Vec::new();
        let mut source: Option<Source> = None;
        loop {
            let answer = self.ask(model, &request, progress, &repo.id, Feature::Chat);
            let answer = answer.await?;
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
                outcomes.push(turn.carry_out(call, enough).await?);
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
        })
    }
}

async fn tell(progress: &ProgressSender, event: Progress) -> Result<()> {
    let sent = progress.send(event).await;
    sent.map_err(|_| EngineError::code("cancelled"))
}

fn specs(offers: &[Offer]) -> Vec<ToolSpec> {
    let own = TOOLS.iter().chain(LOOKS).map(|tool| ToolSpec {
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
    async fn carry_out(&mut self, call: Call, enough: bool) -> Result<Outcome> {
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
        let result = match offer {
            Some(offer) => self.use_server(&offer, input).await,
            None if call.name == PROPOSE => self.propose(args(input)).await,
            None => {
                let looked = self
                    .workspace
                    .look_closer(self.repo, &self.git, &call.name, input);
                looked.await.map(|text| (Ending::Done, text))
            }
        };
        let (outcome, text) = match result {
            // The user has gone away.
            Err(error) if error.code == "cancelled" => return Err(error),
            // A rule and not a problem.
            Err(error) if error.code == "ai_sensitive_file" => (Ending::Refused, explain(&error)),
            Err(error) => (Ending::Failed, explain(&error)),
            Ok(result) => result,
        };
        if let Some(used) = self.used.last_mut() {
            used.outcome = outcome;
        }
        tell(self.progress, Progress::ToolEnded { outcome }).await?;
        self.spent += text.chars().count();
        Ok(Outcome {
            id: call.id,
            text,
            failed: outcome != Ending::Done,
        })
    }

    async fn use_server(&self, offer: &Offer, input: &Value) -> Result<(Ending, String)> {
        if !self.workspace.is_allowed(offer) {
            let question = Question::Tool {
                server: offer.server.clone(),
                tool: offer.tool.name.clone(),
                about: shown(input),
            };
            match self.workspace.ask_user(self.progress, question).await? {
                Consent::No => return Ok((Ending::Refused, "The user said no.".to_owned())),
                Consent::Once => {}
                Consent::Always => self.workspace.allow_always(offer)?,
            }
        }
        let (text, failed) = self.workspace.use_offer(offer, input).await?;
        let (text, _) = limit(&Masked::default().mask(&text), MOST_CHARS);
        Ok((if failed { Ending::Failed } else { Ending::Done }, text))
    }

    /// Shows what a command will do, asks, and carries it out.
    async fn propose(&self, args: Vec<String>) -> Result<(Ending, String)> {
        let remotes = self.git.remotes().await?;
        let remotes: Vec<String> = remotes.into_iter().map(|remote| remote.name).collect();
        let operation = match proposal::check(&args, &remotes) {
            Ok(operation) => operation,
            Err(why) => return Ok((Ending::Refused, why)),
        };
        let why = match self.git.reach(self.git.path(), &args).await? {
            Reach::Project => None,
            Reach::GitFolder => Some(IN_GIT_FOLDER),
            Reach::Elsewhere => {
                Some("`mv` only works inside of the project, and not through links.")
            }
        };
        if let Some(why) = why {
            return Ok((Ending::Refused, why.to_owned()));
        }
        let operation = self.git.operation_of(&args, operation).await;
        // First, so that a change in the meantime counts as one.
        let basis = self.git.basis(operation, &args).await?;
        let wish = Wish {
            args: args.clone(),
            folder: self.git.path().to_owned(),
            input: Vec::new(),
            editor: false,
        };
        let secrets = self.workspace.traces(&self.repo.id, &self.git, &wish).await;
        let rehearse = self.workspace.settings().rehearse.wants(operation);
        let rehearsal = if rehearse || secrets.is_some() {
            let rehearsal = self.git.rehearse_wish(&wish).await?.unwrap_or_default();
            Some(Box::new(Rehearsal {
                secrets: secrets.clone(),
                ..rehearsal
            }))
        } else {
            self.git.spares_ignored(&wish).await?;
            None
        };
        let question = Question::Git {
            operation,
            command: written(&args),
            rehearsal,
        };
        if self.workspace.ask_user(self.progress, question).await? == Consent::No {
            let text = "The user looked at it and said no. Do not try another way.";
            return Ok((Ending::Refused, text.to_owned()));
        }
        let (workspace, project) = (Arc::clone(self.workspace), self.repo.id.clone());
        // On its own: neither closing the window nor the end of the service may
        // stop Git in the middle.
        let work = self.workspace.changes.spawn(async move {
            workspace
                .carry_out_proposal(&project, operation, &wish, (basis, secrets))
                .await
        });
        let result = work.await;
        tell(self.progress, Progress::Changed).await?;
        result.map_err(|error| EngineError::new("git_failed", error.to_string()))?
    }
}

impl Workspace {
    async fn carry_out_proposal(
        &self,
        project: &str,
        operation: Operation,
        wish: &Wish,
        seen: (String, Option<Traces>),
    ) -> Result<(Ending, String)> {
        let contact = matches!(
            operation,
            Operation::Fetch | Operation::Pull | Operation::Push
        );
        let _remote = if contact {
            Some(self.remote_locks.wait(project).await)
        } else {
            None
        };
        let _own = if matches!(operation, Operation::Fetch | Operation::Push) {
            None
        } else {
            Some(self.locks.wait(project).await)
        };
        let git = self.git(project)?;
        let args = &wish.args;
        // The user has agreed to this command, and to what it does.
        let now = git.basis(operation, args).await?;
        if (now, self.traces(project, &git, wish).await) != seen {
            let text = "The project changed while the user was deciding. Look again.";
            return Ok((Ending::Failed, text.to_owned()));
        }
        git.keep_before(operation, args).await?;
        let (fine, said) = git.carry_out(args).await?;
        let after = git.status().await?;
        let answer = json!({
            "git_said": said, "branch": after.branch, "head": after.head,
            "ahead": after.ahead, "behind": after.behind,
            "running_operation": git.operation().await?,
            "files_in_conflict": after.conflicts.len(),
        });
        let text = serde_json::to_string_pretty(&answer).unwrap_or_default();
        let ending = if fine { Ending::Done } else { Ending::Failed };
        Ok((ending, limit(&Masked::default().mask(&text), MOST_CHARS).0))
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
