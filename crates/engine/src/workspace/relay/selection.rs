//! A task remembers the destination it was given. Compare it before even
//! asking a provider about its context window. Never persist an API key or URL.
use super::{Connection, Destination, Ticket, ToolAbility, ToolTrial, Workspace, keyed};
use crate::store::UNREADABLE;
use crate::{EngineError, Result};
pub use owo_git_domain::model::ModelChoice as TaskRoute;
use owo_git_domain::model::{AgentPolicy, AiPolicy, RepoEntry};
use owo_git_domain::task::{Permission, route};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Payer {
    Local,
    Metered,
    Unknown,
}

impl Payer {
    pub(super) fn of(local: Option<bool>) -> Self {
        match local {
            Some(true) => Self::Local,
            Some(false) => Self::Metered,
            None => Self::Unknown,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::workspace) struct Binding {
    pub session: String,
    address: String,
    key: String,
    policy: AiPolicy,
    pub payer: Payer,
}

impl Binding {
    pub(in crate::workspace) fn seen(
        &self,
        project: &str,
        permission: Permission,
        will_try: bool,
    ) -> String {
        let proof = keyed::digest(
            self.key.as_bytes(),
            &[
                &self.address,
                &format!(
                    "{:?}/{:?}/{permission:?}/{will_try}",
                    self.policy, self.payer
                ),
            ],
        );
        // /agents/tries has no project in its path. All three fields are
        // authenticated by the proof (the project is part of address).
        serde_json::json!([project, permission, self.payer, proof]).to_string()
    }

    fn check(&self, next: &Self) -> Result<()> {
        let code = if self.address != next.address {
            "relay_address_changed"
        } else if self.key != next.key {
            "relay_key_changed"
        } else if self.policy != next.policy {
            "relay_policy_changed"
        } else if self.payer != next.payer {
            "relay_choice_changed"
        } else {
            return Ok(());
        };
        Err(EngineError::code(code))
    }
}

pub(super) fn permits(repo: &RepoEntry, permission: Permission) -> Result<()> {
    if !route::allowed(repo.ai_policy, permission) {
        return Err(EngineError::code("relay_local_full"));
    }
    if repo.agent_policy != AgentPolicy::Allow {
        return Err(EngineError::code("agent_consent_needed"));
    }
    Ok(())
}

pub(super) async fn payer_for(connection: &Connection, policy: AiPolicy) -> Result<Payer> {
    let location = connection.location().await;
    if policy == AiPolicy::Allow || location.permitted(connection) {
        return Ok(Payer::of(location.local(connection)));
    }
    Err(EngineError::code(if policy == AiPolicy::LocalOnly {
        "ai_local_only"
    } else {
        "ai_consent_needed"
    }))
}

impl Workspace {
    // Revalidate after metadata and again between both probe requests.
    pub(super) async fn trial_local(
        &self,
        target: &Connection,
        trial: Option<&super::Turn>,
    ) -> Result<bool> {
        let Some(turn) = trial else {
            return Ok(target.verified_local().await);
        };
        self.checked(turn)
            .await
            .map(|(_, local)| local)
            .map_err(|error| match error.code {
                // Nobody knows whether the key has changed.
                UNREADABLE => error,
                _ => EngineError::code("relay_choice_changed"),
            })
    }

    async fn identity(
        &self,
        repo: &RepoEntry,
        route: &TaskRoute,
        permission: Permission,
        previous: Option<&Binding>,
    ) -> Result<(Connection, Binding)> {
        route::validate(route).map_err(EngineError::code)?;
        permits(repo, permission).map_err(|error| {
            if error.code == "agent_consent_needed" {
                let name = super::super::Program::from(route::executor(&route.provider)).name();
                EngineError::new(error.code, name)
            } else {
                error
            }
        })?;
        let connection = self.relay_connection(&route.provider, &route.model).await?;
        // Never run a paid trial for a task that has no executor.
        if !self.program_of(route::executor(&route.provider)).is_file() {
            return Err(EngineError::code("agent_not_found"));
        }
        let key = self.marks_key().await?;
        let at = Destination::from(&connection);
        let next = Binding {
            session: String::new(),
            address: keyed::digest(
                &key,
                &[
                    &repo.id,
                    &route.provider,
                    &route.model,
                    &at.url,
                    &format!("{:?}", at.protocol),
                ],
            ),
            key: keyed::digest(&key, &[&at.key, &at.stamp]),
            policy: repo.ai_policy,
            payer: previous.map_or(Payer::Metered, |old| old.payer),
        };
        if let Some(old) = previous {
            old.check(&next)?;
        }
        Ok((connection, next))
    }

    pub(super) async fn selection(
        &self,
        repo: &RepoEntry,
        route: &TaskRoute,
        permission: Permission,
        previous: Option<&Binding>,
    ) -> Result<(Connection, Binding)> {
        let (connection, mut next) = self.identity(repo, route, permission, previous).await?;
        next.payer = payer_for(&connection, repo.ai_policy)
            .await
            .map_err(|error| {
                if error.code == "ai_consent_needed" {
                    EngineError::new(error.code, self.name_of(&route.provider))
                } else {
                    error
                }
            })?;
        if let Some(old) = previous {
            old.check(&next)?;
        }
        Ok((connection, next))
    }

    pub(in crate::workspace) async fn bind_task(
        &self,
        repo: &RepoEntry,
        route: &TaskRoute,
        permission: Permission,
        seen: Option<&str>,
    ) -> Result<Binding> {
        let seen = seen.ok_or_else(|| EngineError::code("relay_choice_changed"))?;
        let (connection, mut binding) = self.selection(repo, route, permission, None).await?;
        let trial = self
            .confirmed(&repo.id, connection, &binding, permission, seen)
            .await?;
        require_tools(trial)?;
        binding.session = keyed::new_key()?;
        Ok(binding)
    }

    pub(in crate::workspace) async fn review_resume(
        &self,
        repo: &RepoEntry,
        task: &super::super::Task,
        seen: Option<&str>,
    ) -> Result<()> {
        let Some(route) = &task.route else {
            return if seen.is_some() {
                Err(EngineError::code("relay_choice_changed"))
            } else {
                Ok(())
            };
        };
        let seen = seen.ok_or_else(|| EngineError::code("relay_choice_changed"))?;
        let (target, binding) = self
            .selection(repo, route, task.permission, task.binding.as_ref())
            .await?;
        let trial = self
            .confirmed(&repo.id, target, &binding, task.permission, seen)
            .await?;
        require_tools(trial)
    }

    /// Check the receipt before the first metadata request. The probe uses
    /// that same connection even if the provider is edited while we wait.
    pub async fn try_previewed(&self, route: TaskRoute, seen: Option<&str>) -> Result<ToolTrial> {
        let stale = || EngineError::code("relay_choice_changed");
        let seen = seen.ok_or_else(stale)?;
        let (project, permission, payer, _): (&str, Permission, Payer, &str) =
            serde_json::from_str(seen).map_err(|_| stale())?;
        let repo = self.project(project).map_err(|_| stale())?;
        let (target, mut binding) = self
            .identity(&repo, &route, permission, None)
            .await
            .map_err(|_| stale())?;
        binding.payer = payer;
        self.confirmed(&repo.id, target, &binding, permission, seen)
            .await
    }

    async fn confirmed(
        &self,
        project: &str,
        connection: Connection,
        binding: &Binding,
        permission: Permission,
        seen: &str,
    ) -> Result<ToolTrial> {
        let at = Destination::from(&connection);
        let cached = self.tries.get(&at);
        let will_try = super::tries::will_try(cached.as_ref());
        if !keyed::same(seen, &binding.seen(project, permission, will_try)) {
            return Err(EngineError::code("relay_choice_changed"));
        }
        // Never start a paid trial on a cache miss after confirming "no trial".
        if !will_try {
            return cached.ok_or_else(|| EngineError::code("relay_choice_changed"));
        }
        let ticket = self.register(
            project,
            "",
            &connection,
            binding.policy,
            Some(binding.payer),
        )?;
        let trial = tokio::select! {
            biased;
            ()=ticket.turn.stopped.cancelled()=>return Err(EngineError::code("relay_choice_changed")),
            result=async{
                self.trial_local(&connection,Some(&ticket.turn)).await?;
                self.tries.retry_no(&at);
                self.try_bound(connection,Some(&ticket.turn)).await
            }=>result?,
        };
        if ticket.turn.stopped.is_cancelled()
            || matches!(trial.reason, Some("relay_choice_changed" | "cancelled"))
        {
            return Err(EngineError::code("relay_choice_changed"));
        }
        Ok(trial)
    }

    pub(in crate::workspace) async fn turn_ticket(
        &self,
        project: &str,
        task: &super::super::Task,
    ) -> Result<Option<Ticket>> {
        let repo = self.project(project)?;
        let Some(route) = &task.route else {
            self.may_see(&repo, task.agent)?;
            return Ok(None);
        };
        let bound = task
            .binding
            .as_ref()
            .ok_or_else(|| EngineError::code("relay_route_required"))?;
        let (connection, _) = self
            .selection(&repo, route, task.permission, Some(bound))
            .await?;
        let ticket = self
            .issue(repo, &task.id, connection.clone(), Some(bound.payer))
            .await?;
        if !self
            .tries
            .get(&Destination::from(&connection))
            .is_some_and(|trial| trial.result == ToolAbility::Yes)
        {
            return Err(EngineError::code("relay_choice_changed"));
        }
        Ok(Some(ticket))
    }
}

fn require_tools(trial: ToolTrial) -> Result<()> {
    let code = match trial.result {
        ToolAbility::Yes => return Ok(()),
        ToolAbility::No => "relay_no_tools",
        ToolAbility::Unsupported => "relay_protocol",
        ToolAbility::Unavailable => trial.reason.unwrap_or("ai_unreachable"),
    };
    Err(EngineError::code(code))
}
