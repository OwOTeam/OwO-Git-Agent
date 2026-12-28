//! Task routes choose an executor, never a subscription.
use crate::agent_model::AgentModel;
use crate::board::Agent;
use crate::model::{AiPolicy, ModelChoice};

use super::Permission;

pub fn executor(provider: &str) -> Agent {
    if provider == "anthropic" {
        Agent::Claude
    } else {
        Agent::Codex
    }
}

pub fn validate(route: &ModelChoice) -> Result<AgentModel, &'static str> {
    if route.provider == "chatgpt" {
        return Err("relay_protocol");
    }
    let model = AgentModel {
        model: Some(route.model.clone()),
        effort: None,
    };
    if !model.is_valid() {
        return Err("agent_model_invalid");
    }
    if executor(&route.provider) == Agent::Claude && !is_claude(&route.model) {
        return Err("relay_not_claude");
    }
    Ok(model)
}

pub fn is_claude(model: &str) -> bool {
    model
        .strip_prefix("claude-")
        .is_some_and(|s| !s.is_empty() && !s.contains(['/', ':', '@']))
}

pub fn allowed(policy: AiPolicy, permission: Permission) -> bool {
    policy != AiPolicy::LocalOnly || permission != Permission::Full
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_claude_goes_to_claude_code() {
        let check = |provider: &str, model: &str| {
            validate(&ModelChoice {
                provider: provider.into(),
                model: model.into(),
            })
        };
        assert_eq!(executor("anthropic"), Agent::Claude);
        assert_eq!(executor("custom"), Agent::Codex);
        assert!(check("anthropic", "claude-sonnet-4-6").is_ok());
        assert!(check("anthropic", "claude-a/other").is_err());
        assert!(check("anthropic", "gpt").is_err());
        assert!(check("custom", "--danger").is_err());
        assert!(check("chatgpt", "gpt").is_err());
        assert!(!allowed(AiPolicy::LocalOnly, Permission::Full));
        assert!(allowed(AiPolicy::LocalOnly, Permission::Auto));
    }
}
