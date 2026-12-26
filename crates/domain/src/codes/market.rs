//! Servers from the directory of MCP servers: the numbers end with 1010 to 1023.

use super::{Code, code};

pub(super) const CODES: &[Code] = &[
    code(
        21_010,
        "mcp_market_off",
        "The directory of MCP servers is only asked after the user has agreed",
    ),
    code(
        21_011,
        "unknown_market_server",
        "The MCP server is not in the directory",
    ),
    code(
        21_012,
        "mcp_not_addable",
        "The MCP server cannot be added from the directory",
    ),
    code(
        21_013,
        "mcp_setting_missing",
        "Something the MCP server needs is not filled in",
    ),
    code(
        21_014,
        "mcp_setting_invalid",
        "Something that was filled in cannot be used",
    ),
    code(
        31_015,
        "mcp_market_changed",
        "The directory now says something else about the MCP server",
    ),
    code(
        31_016,
        "mcp_never_ran",
        "The MCP server has to run once before it can be switched on",
    ),
    code(
        41_017,
        "mcp_market_unreachable",
        "The directory of MCP servers cannot be reached",
    ),
    code(
        41_018,
        "mcp_market_failed",
        "The directory of MCP servers has a problem",
    ),
    code(
        41_019,
        "mcp_market_bad_answer",
        "The answer of the directory could not be read",
    ),
    code(
        41_020,
        "mcp_market_rate_limited",
        "Too many requests to the directory of MCP servers",
    ),
    code(
        41_021,
        "mcp_sign_in",
        "The MCP server wants a sign-in, which may only be possible on its website",
    ),
    code(
        31_022,
        "mcp_stopped",
        "The MCP server was stopped, removed or changed while it was starting",
    ),
    code(
        31_023,
        "mcp_from_market",
        "The command of an MCP server from the directory cannot be changed",
    ),
];
