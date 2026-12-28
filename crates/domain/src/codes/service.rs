//! Another service: numbers from 40000.

use super::{Code, code};

pub(super) const CODES: &[Code] = &[
    code(40_101, "git_auth_failed", "The server refused the sign-in"),
    code(40_102, "git_host_key", "The key of the server is not known"),
    code(40_103, "git_network", "The server cannot be reached"),
    code(
        40_104,
        "git_remote_missing",
        "The remote repository was not found",
    ),
    code(
        40_105,
        "git_lease_stale",
        "Someone else pushed in the meantime",
    ),
    code(
        40_106,
        "git_push_rejected",
        "The remote has commits that are missing here",
    ),
    code(
        40_107,
        "git_push_refused",
        "The server does not allow this push",
    ),
    code(
        40_108,
        "git_tag_on_remote",
        "The remote already has another tag with this name",
    ),
    code(40_301, "github_unreachable", "GitHub cannot be reached"),
    code(
        40_302,
        "github_token_rejected",
        "GitHub does not accept the sign-in",
    ),
    code(
        40_303,
        "github_permission_missing",
        "The sign-in does not allow managing signing keys",
    ),
    code(40_304, "github_rate_limited", "Too many requests to GitHub"),
    code(40_305, "github_failed", "GitHub reported a problem"),
    code(
        40_306,
        "github_login_failed",
        "The sign-in was not completed",
    ),
    code(
        40_307,
        "github_not_found",
        "GitHub does not have this, or the account may not see it",
    ),
    code(40_308, "github_refused", "The account may not do this"),
    code(
        40_309,
        "github_invalid",
        "GitHub does not accept the information",
    ),
    code(
        40_310,
        "github_logout_failed",
        "The sign-out was not completed",
    ),
    code(
        40_401,
        "market_unreachable",
        "The registry of skills cannot be reached",
    ),
    code(
        40_402,
        "market_failed",
        "The registry of skills has a problem",
    ),
    code(
        40_403,
        "market_bad_answer",
        "The answer of the registry could not be read",
    ),
    code(
        40_404,
        "market_rate_limited",
        "Too many requests to the registry",
    ),
    code(
        40_201,
        "ai_key_rejected",
        "The provider does not accept the key",
    ),
    code(40_202, "ai_no_credit", "The account has no credit left"),
    code(
        40_203,
        "ai_not_found",
        "The provider does not know the model or address",
    ),
    code(
        40_204,
        "ai_too_long",
        "The request is too long for the model",
    ),
    code(40_205, "ai_rate_limited", "Too many requests"),
    code(40_206, "ai_unavailable", "The provider has a problem"),
    code(40_207, "ai_unreachable", "The model cannot be reached"),
    code(40_208, "ai_timeout", "The model did not answer in time"),
    code(
        40_209,
        "ai_interrupted",
        "The answer stopped before it was complete",
    ),
    code(
        40_210,
        "ai_reply_cut",
        "The answer was too long and was cut off",
    ),
    code(40_211, "ai_refused", "The model declined the request"),
    code(40_212, "ai_empty_reply", "The model gave an empty answer"),
    code(
        40_213,
        "ai_bad_reply",
        "The answer of the model could not be read",
    ),
    code(
        40_214,
        "ai_bad_request",
        "The provider did not accept the request",
    ),
    code(
        40_221,
        "relay_protocol",
        "This protocol is not supported for tasks yet",
    ),
    code(
        40_222,
        "relay_arguments",
        "The model returned invalid tool arguments",
    ),
    code(
        40_223,
        "relay_call",
        "The tool call and its result do not match",
    ),
    code(
        40_224,
        "relay_address_changed",
        "The address changed. Choose the provider again",
    ),
    code(
        40_225,
        "relay_key_changed",
        "The key changed. Choose the provider again",
    ),
    code(
        40_226,
        "relay_policy_changed",
        "Project permissions changed. Choose the model again",
    ),
    code(
        40_227,
        "relay_no_tools",
        "The model could not use a tool. Choose another model",
    ),
    code(
        40_228,
        "nothing_done",
        "The model only replied without using any tools",
    ),
    code(
        40_229,
        "relay_route_required",
        "Choose a provider and model for this task",
    ),
    code(
        40_230,
        "relay_local_full",
        "Full access is unavailable in local-only projects",
    ),
    code(
        40_231,
        "relay_not_claude",
        "Choose a Claude model for this provider",
    ),
    code(
        40_232,
        "relay_choice_changed",
        "The model settings changed. Review the selection again",
    ),
    code(
        40_215,
        "chatgpt_sign_in_failed",
        "The sign-in with ChatGPT was not completed",
    ),
    code(
        40_216,
        "chatgpt_declined",
        "ChatGPT was not allowed to share the plan",
    ),
    code(
        40_217,
        "chatgpt_signed_out",
        "Nobody is signed in with ChatGPT",
    ),
    code(
        40_218,
        "chatgpt_limit",
        "The limit of the ChatGPT plan or of this program is reached",
    ),
    code(
        40_219,
        "chatgpt_not_eligible",
        "The ChatGPT account cannot be used for this",
    ),
    code(
        40_220,
        "chatgpt_refused",
        "OpenAI refused the sign-in with ChatGPT",
    ),
    code(
        40_501,
        "claude_failed",
        "The Claude app could not open the conversation",
    ),
    code(40_502, "agent_failed", "The agent stopped with a problem"),
    code(
        40_503,
        "agent_signed_out",
        "Nobody is signed in to the agent",
    ),
    code(
        40_504,
        "agent_limit_reached",
        "The limit of the subscription is reached",
    ),
    code(
        40_505,
        "agent_unreachable",
        "The agent cannot reach its model",
    ),
    code(
        40_506,
        "task_check_failed",
        "The check could not be started",
    ),
    code(
        40_507,
        "agent_reserve_reached",
        "The agent reached the share reserved for you",
    ),
    code(
        40_601,
        "update_unreachable",
        "The place with new versions cannot be reached",
    ),
    code(
        40_602,
        "update_failed",
        "The new version could not be downloaded",
    ),
    code(
        40_603,
        "update_not_signed",
        "The signature of the new version is missing or wrong",
    ),
    code(
        40_604,
        "update_incomplete",
        "Something is missing in the new version",
    ),
    code(
        40_605,
        "mcp_unreachable",
        "The MCP server cannot be reached",
    ),
    code(40_606, "mcp_failed", "The MCP server reported a problem"),
    code(
        40_607,
        "mcp_refused",
        "The MCP server does not accept the token",
    ),
    code(
        40_701,
        "picture_unreachable",
        "The website did not give the picture",
    ),
    code(
        40_702,
        "picture_unusable",
        "This is no picture, or it is too large",
    ),
    code(
        40_900,
        "branch_rules_no_right",
        "The account or its token may not change the rules on GitHub",
    ),
    code(
        40_901,
        "branch_rules_plan",
        "The plan on GitHub does not include rules for branches",
    ),
    code(
        40_902,
        "git_push_rules",
        "A rule of the branch on GitHub does not allow this push",
    ),
    code(
        40_903,
        "git_push_secrets",
        "GitHub found a secret in the push and did not take it",
    ),
    code(
        40_986,
        "agent_model_refused",
        "The agent cannot work with the chosen model",
    ),
    code(
        40_992,
        "push_unconfirmed",
        "The push was cut off, and the server does not say whether it has arrived",
    ),
];
