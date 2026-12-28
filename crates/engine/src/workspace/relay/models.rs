//! A list is not permission to contact every provider. As in chat, only
//! expand a provider's remote list when the user has selected that source.
use super::{
    Connection, Context, Destination, Payer, TaskRoute, ToolAbility, ToolTrial, Workspace, lock,
    selection::permits,
};
use crate::{
    EngineError, Result, ai,
    store::{read_json, write_json},
};
use owo_git_domain::board::Agent;
use owo_git_domain::model::{AiPolicy, RepoEntry};
use owo_git_domain::task::{Permission, route};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct TaskModels {
    pub revision: u64,
    pub sources: Vec<Source>,
    pub last: Option<TaskRoute>,
}

#[derive(Debug, Serialize)]
pub struct Source {
    pub id: String,
    pub name: String,
    pub agent: Agent,
    pub local: bool,
    pub this_computer: bool,
    pub payer: Payer,
    pub available: bool,
    pub reason: Option<&'static str>,
    pub list_error: Option<&'static str>,
    pub models: Vec<Model>,
    pub permissions: Vec<Level>,
}

#[derive(Debug, Serialize)]
pub struct Model {
    pub model: String,
    pub available: bool,
    pub reason: Option<&'static str>,
    pub trial: Option<ToolTrial>,
    pub context: Context,
    pub payer: Payer,
}

#[derive(Debug, Serialize)]
pub struct Level {
    pub permission: Permission,
    pub meaning: &'static str,
    pub available: bool,
}

#[derive(Debug, Serialize)]
pub struct TaskPreview {
    pub route: TaskRoute,
    pub agent: Agent,
    pub name: String,
    pub permission: Permission,
    pub payer: Payer,
    pub trial: Option<ToolTrial>,
    pub will_try: bool,
    pub context: Context,
    pub warnings: Vec<&'static str>,
    pub seen_route: String,
}

fn levels(policy: AiPolicy) -> Vec<Level> {
    use Permission::*;
    [
        (Plan, "plan"),
        (Manual, "ask"),
        (Auto, "edit_in_folder"),
        (Full, "full"),
    ]
    .into_iter()
    .map(|(permission, meaning)| Level {
        permission,
        meaning,
        available: route::allowed(policy, permission),
    })
    .collect()
}

fn model(
    repo: &RepoEntry,
    target: &Connection,
    location: Option<&ai::relay::Location>,
    trial: Option<ToolTrial>,
    reason: Option<&'static str>,
) -> Model {
    let choice = TaskRoute {
        provider: target.spec.id.into(),
        model: target.model.clone(),
    };
    let reason = route::validate(&choice)
        .err()
        .or(reason.filter(|code| *code == "agent_not_found" || *code == "ai_local_only"))
        .or_else(|| {
            ((!target.is_local() || location.is_some_and(|l| !l.permitted(target)))
                && repo.ai_policy != AiPolicy::Allow)
                .then_some(if repo.ai_policy == AiPolicy::Ask {
                    "ai_consent_needed"
                } else {
                    "ai_local_only"
                })
        })
        .or_else(|| match trial.as_ref()?.result {
            ToolAbility::Unsupported => Some("relay_protocol"),
            // A previous No gets a fresh trial at dispatch.
            _ => None,
        })
        .or(reason);
    Model {
        model: target.model.clone(),
        available: reason.is_none(),
        reason,
        context: trial.as_ref().map(|t| t.context).unwrap_or_default(),
        trial,
        payer: if target.is_local() {
            Payer::of(location.and_then(|l| l.local(target)))
        } else {
            Payer::Metered
        },
    }
}

impl Workspace {
    fn last_route(&self, project: &str) -> std::path::PathBuf {
        self.home
            .data
            .join("task-models")
            .join(format!("{project}.json"))
    }

    pub(in crate::workspace) fn remember_route(&self, project: &str, route: Option<&TaskRoute>) {
        let path = self.last_route(project);
        if route.is_none() && !path.exists() {
            return;
        }
        if let Err(error) = write_json(&path, &route) {
            tracing::warn!(code = error.code, "last task model not saved");
        }
    }

    pub async fn task_models(
        &self,
        project: &str,
        expand: Option<&str>,
        task: Option<&str>,
    ) -> Result<TaskModels> {
        let repo = self.project(project)?;
        let last = read_json::<Option<TaskRoute>>(&self.last_route(&repo.id))?.flatten();
        let current = match task {
            Some(id) => lock(&self.live_task(&repo.id, id)?.task).route.clone(),
            None => None,
        };
        let mut sources = Vec::new();
        for spec in ai::PROVIDERS {
            if spec.plan {
                continue;
            }
            let view = self.view(spec).await;
            let retained = [last.as_ref(), current.as_ref()]
                .into_iter()
                .flatten()
                .any(|route| route.provider == spec.id);
            if !view.set_up && !retained {
                continue;
            }
            let agent = route::executor(spec.id);
            let mut reason = permits(&repo, Permission::Plan).err().map(|e| e.code);
            if !self.program_of(agent).is_file() {
                reason = Some("agent_not_found");
            }
            if reason != Some("agent_not_found")
                && repo.ai_policy != AiPolicy::Allow
                && !view.this_computer
            {
                reason = Some(if repo.ai_policy == AiPolicy::LocalOnly {
                    "ai_local_only"
                } else {
                    "ai_consent_needed"
                });
            }
            let mut names = vec![view.current_model.clone()];
            for kept in [last.as_ref(), current.as_ref(), repo.chat_model.as_ref()]
                .into_iter()
                .flatten()
            {
                if kept.provider == spec.id {
                    names.push(kept.model.clone());
                }
            }
            let mut list_error = None;
            let mut models = Vec::new();
            // The chosen model can be empty before a user first opens a gateway.
            let sample = if spec.id == "anthropic" {
                spec.model
            } else {
                "model"
            };
            // A removed local server must not silently fall back to a catalog address.
            let started = self.tries.revision();
            let mut connection = match self.relay_connection(spec.id, sample).await {
                Err(error) => {
                    reason = Some(error.code);
                    None
                }
                Ok(_) if !view.set_up => {
                    reason = Some("ai_not_configured");
                    None
                }
                Ok(target) => Some(target),
            };
            if expand == Some(spec.id)
                && reason.is_none()
                && let Some(target) = &connection
            {
                let list = match ai::connect(target.clone()) {
                    Ok(client) => client.models().await,
                    Err(error) => Err(error),
                };
                match list {
                    Ok(mut more) => {
                        self.tries.models(spec.id, &more, started);
                        more.sort();
                        names.extend(more);
                    }
                    Err(error) => list_error = Some(error.code),
                }
            }
            let location = match &connection {
                Some(target) if expand == Some(spec.id) && reason.is_none() => {
                    Some(target.location().await)
                }
                _ => None,
            };
            let mut known = std::collections::HashSet::new();
            for name in names {
                if name.is_empty() || !known.insert(name.clone()) {
                    continue;
                }
                if let Some(target) = &mut connection {
                    target.model = name;
                    let trial = self.tries.get(&Destination::from(&*target));
                    models.push(model(&repo, target, location.as_ref(), trial, reason));
                } else {
                    // A missing key should not hide last time's selection.
                    models.push(Model {
                        payer: if view.local {
                            Payer::Unknown
                        } else {
                            Payer::Metered
                        },
                        model: name,
                        reason,
                        available: false,
                        trial: None,
                        context: Context::default(),
                    });
                }
            }
            sources.push(Source {
                id: spec.id.into(),
                name: view.name,
                agent,
                local: view.local,
                this_computer: view.this_computer,
                payer: if !view.local
                    || !models.is_empty() && models.iter().all(|m| m.payer == Payer::Metered)
                {
                    Payer::Metered
                } else if models.iter().all(|m| m.payer == Payer::Local) && !models.is_empty() {
                    Payer::Local
                } else {
                    Payer::Unknown
                },
                available: reason.is_none(),
                reason,
                models,
                list_error,
                permissions: levels(repo.ai_policy),
            });
        }
        Ok(TaskModels {
            sources,
            last,
            revision: self.tries.revision(),
        })
    }

    /// Reads metadata only. A trial needs a separate confirmation or a confirmed dispatch.
    pub async fn preview_task_model(
        &self,
        project: &str,
        route: TaskRoute,
        permission: Permission,
        task: Option<&str>,
    ) -> Result<TaskPreview> {
        let repo = self.project(project)?;
        let old = task.map(|id| self.task(&repo.id, id)).transpose()?;
        if let Some(task) = &old
            && (task.route.as_ref() != Some(&route) || task.permission != permission)
        {
            return Err(EngineError::code("relay_choice_changed"));
        }
        let previous = old.as_ref().and_then(|task| task.binding.as_ref());
        let (target, binding) = self.selection(&repo, &route, permission, previous).await?;
        let trial = self.tries.get(&Destination::from(&target));
        let will_try = super::tries::will_try(trial.as_ref());
        let context = match &trial {
            Some(t) => t.context,
            None => target.context().await,
        };
        let mut warnings = Vec::new();
        if context.tokens < 16_384 {
            warnings.push("small_context");
        }
        if will_try {
            warnings.push("tries_tools");
        }
        Ok(TaskPreview {
            agent: route::executor(&route.provider),
            name: self.name_of(&route.provider),
            route,
            permission,
            payer: binding.payer,
            trial,
            will_try,
            context,
            warnings,
            seen_route: binding.seen(&repo.id, permission, will_try),
        })
    }
}
