import type { Agent } from '../api/types';

/** Names of programs are the same in every language. */
export const AGENTS: Record<Agent, string> = { claude: 'Claude', codex: 'Codex' };

/** The programs that do the work. */
export const AGENT_NAMES: Record<Agent, string> = { claude: 'Claude Code', codex: 'Codex' };
