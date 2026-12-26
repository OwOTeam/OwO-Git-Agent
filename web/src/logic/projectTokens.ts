import type { Project, ProjectTokens } from '../api/types';
import { AGENT_NAMES } from './agents';
import type { TalkSources } from './talkSources';
import { useCounted } from './talkUsage';

/** How the sums can be divided. */
export const DIVISIONS = ['months', 'models', 'spenders', 'talks'] as const;
export type Division = (typeof DIVISIONS)[number];

/** What a project has used from its beginning. */
export function useProjectTokens(project: Project, sources: TalkSources) {
  const url = `/projects/${project.id}/tokens`;
  // With another permission, other numbers are known.
  const found = useCounted<ProjectTokens>(`${url} ${sources.read.join()}`, url);
  const refused = sources.found.filter(({ agent }) => !sources.allowed(agent));
  const { data } = found;
  return {
    found,
    /** Agents that were used on this computer, and whose conversations are not in the numbers. */
    missing: refused.map(({ agent }) => AGENT_NAMES[agent]),
    /** Otherwise nobody can say that there was nothing. */
    complete: data !== undefined && !data.reading && !data.failed.length && !data.unread,
  };
}
