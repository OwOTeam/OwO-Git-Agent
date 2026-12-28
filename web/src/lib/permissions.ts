import type { Sharing } from '../api/requests';
import type { Project } from '../api/types';

export const needsPermission = (code: string | null) =>
  code === 'ai_local_only' || code === 'ai_consent_needed' || code === 'agent_consent_needed' || code === 'talk_consent_needed';

/** Local-only projects stay closed even when all other projects share conversations. */
export function sharingChoice(project: Project, sharing: Sharing) {
  const local = project.ai_policy === 'local_only';
  const own = sharing.projects[project.id];
  const level = own ?? sharing.all;
  return {
    value: local ? 'closed' : own ?? 'default',
    disabled: local,
    canStop: !local && (level === 'first' || level === 'each') && sharing.active.includes(project.id),
  } as const;
}

/** Code first, then tasks. A project that stays local cannot hand out tasks. */
function rank(project: Project) {
  if (project.ai_policy === 'ask') return 0;
  if (project.ai_policy === 'allow' && project.agent_policy === 'ask') return 1;
  return 2;
}

export function byPermission(projects: Project[], query: string, language: string) {
  const name = query.trim().toLowerCase();
  const compare = new Intl.Collator(language, { numeric: true, sensitivity: 'base' }).compare;
  return projects
    .filter((project) => project.name.toLowerCase().includes(name))
    .sort((a, b) => rank(a) - rank(b) || compare(a.name, b.name));
}
