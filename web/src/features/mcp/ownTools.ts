/** What `owo-git-agent mcp` offers. `ownTools.test` compares it with the engine. */
export const TOOLS: readonly { id: string; label: string; about: string; asks?: boolean }[] = [
  { id: 'project_status', label: 'looked.project_status', about: 'mcp.tool_project_status' },
  { id: 'preview_integration', label: 'looked.preview_integration', about: 'mcp.tool_preview_integration' },
  { id: 'conflicts', label: 'looked.conflicts', about: 'mcp.tool_conflicts' },
  { id: 'board', label: 'looked.board', about: 'mcp.tool_board' },
  { id: 'ci_runs', label: 'looked.ci_runs', about: 'mcp.tool_ci_runs' },
  { id: 'ci_log', label: 'looked.ci_log', about: 'mcp.tool_ci_log' },
  { id: 'commits', label: 'looked.commits', about: 'mcp.tool_commits' },
  { id: 'show_commit', label: 'looked.show_commit', about: 'mcp.tool_show_commit' },
  { id: 'line_history', label: 'looked.line_history', about: 'mcp.tool_line_history' },
  { id: 'disk_usage', label: 'looked.disk_usage', about: 'mcp.tool_disk_usage' },
  { id: 'quotas', label: 'looked.quotas', about: 'mcp.tool_quotas' },
  { id: 'talks', label: 'looked.talks', about: 'mcp.tool_talks' },
  { id: 'talk', label: 'looked.talk', about: 'mcp.tool_talk' },
  { id: 'ask_talk', label: 'looked.ask_talk', about: 'mcp.tool_ask_talk', asks: true },
  { id: 'request_git', label: 'mcp.tool_request_git_name', about: 'mcp.tool_request_git', asks: true },
];
