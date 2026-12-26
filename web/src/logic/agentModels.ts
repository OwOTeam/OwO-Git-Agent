import { useCallback } from 'react';
import { api } from '../api/client';
import type { AgentModel, AgentOffers } from '../api/agentModels';
import type { Agent, Project } from '../api/types';
import { withModel } from '../lib/agentModels';
import { sameContent, useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

/**
 * What an agent offers. The service starts it for a moment, and remembers the
 * answer. In a project that has not allowed agents, nobody is asked.
 */
export function useOffers(agent: Agent, project?: Project) {
  const id = project?.id ?? '';
  const allowed = !project || (project.agent_policy === 'allow' && project.ai_policy !== 'local_only');
  const offers = useResource(
    allowed ? `offers ${agent} ${id}` : null,
    () => api.get<AgentOffers>(`/agents/${agent}/models`, { project: id, refresh: false }),
    0,
    sameContent,
  );
  return { ...offers, allowed };
}

/** Makes a choice count for all later tasks of a project. `null` goes back to the settings. */
export function useProjectModel(project: Project, agent: Agent) {
  const { changeProject } = useShell();
  const { busy, run } = useAction();
  const save = useCallback(
    (model: AgentModel | null) => run('model', () => changeProject(project, (now) => ({ agent_models: withModel(now.agent_models, agent, model) }))),
    [agent, changeProject, project, run],
  );
  return { save, busy: busy !== null, own: project.agent_models?.[agent] ?? null };
}
