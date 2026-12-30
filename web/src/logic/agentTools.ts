import { useState } from 'react';
import { api } from '../api/client';
import type { ConnectedTools, Program } from '../api/types';
import { useI18n } from '../i18n';
import { useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

/** Programs that can be connected to this program's own MCP server. */
export const TOOL_AGENT_NAMES: Record<Program, string> = {
  claude: 'Claude Code',
  codex: 'Codex',
  antigravity: 'Antigravity',
};

/** Optional flag for `codex exec` so `request_git` reaches this program for approval. */
export const CODEX_EXEC_FLAG = '-c \'mcp_servers.owo-git-agent.tools.request_git.approval_mode="approve"\'';

/** Which agents of the user can use this program, and letting them or not. */
export function useAgentTools() {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const tools = useResource('agent-tools', () => api.get<ConnectedTools[]>('/agents/tools'));
  return {
    /** Only those that are on this computer. `undefined` while they are asked. */
    agents: tools.data?.filter((item) => item.installed),
    error: tools.error,
    reload: tools.reload,
    /** The agent whose settings are being changed. */
    busy: busy as Program | null,
    set: (agent: Program, on: boolean) =>
      run(agent, async () => {
        await (on ? api.put(`/agents/${agent}/tools`, {}) : api.remove(`/agents/${agent}/tools`));
        await tools.reload();
        notify({ tone: 'ok', replace: `tools:${agent}`, title: t(on ? 'plan.tools_on' : 'plan.tools_off', { name: TOOL_AGENT_NAMES[agent] }) });
      }),
    /** Gives the user ten minutes to answer, instead of what the agent does by itself. */
    waitLonger: (agent: Program) =>
      run(agent, async () => {
        await api.put(`/agents/${agent}/tools/limit`, {});
        await tools.reload();
        notify({ tone: 'ok', title: t('pack.waits_longer', { name: TOOL_AGENT_NAMES[agent] }) });
      }),
  };
}

/**
 * The part of the question about the skill: which agents should also get the
 * tools. Those that have them already are not mentioned.
 */
export function useToolsQuestion() {
  const { agents, busy, error, set } = useAgentTools();
  const [wanted, setWanted] = useState<Program[]>([]);
  const [failed, setFailed] = useState<Program[]>([]);
  const missing = wanted.filter((agent) => !agents?.find((item) => item.agent === agent)?.connected);
  return {
    /** If nobody can say, there is only the question about the skill. */
    loading: agents === undefined && !error,
    /** One that was connected just now stays, so that everybody sees it worked. */
    rows: agents?.filter((item) => !item.connected || wanted.includes(item.agent)) ?? [],
    busy,
    /** Chosen, but not connected yet. */
    missing,
    isWanted: (agent: Program) => wanted.includes(agent),
    hasFailed: (agent: Program) => failed.includes(agent) && missing.includes(agent),
    toggle: (agent: Program) =>
      setWanted(wanted.includes(agent) ? wanted.filter((other) => other !== agent) : [...wanted, agent]),
    /** One that fails does not keep the others from being tried. */
    connect: async () => {
      const without: Program[] = [];
      for (const agent of missing) if (!(await set(agent, true))) without.push(agent);
      setFailed(without);
      return without.length === 0;
    },
  };
}
