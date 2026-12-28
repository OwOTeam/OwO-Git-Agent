import { useCallback } from 'react';
import { api } from '../api/client';
import type { AgentModel, AgentOffers } from '../api/agentModels';
import type { Agent, Project } from '../api/types';
import { withModel } from '../lib/agentModels';
import { sameContent, useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

/**
 * What an agent offers. The service starts it for a moment, and remembers the
 * answer. As long as a project has not allowed agents, it is started outside of
 * it: the models are the same, only a default of the project stays unknown.
 * Without `asks` nobody is started, because somebody only looks.
 */
export function useOffers(agent: Agent, project?: Project, asks = true) {
  const inside = project?.agent_policy === 'allow';
  const id = inside ? project.id : '';
  const allowed = project?.ai_policy !== 'local_only';
  const offers = useResource(
    allowed && asks ? `offers ${agent} ${id}` : null,
    () => api.get<AgentOffers>(`/agents/${agent}/models`, { project: id, refresh: false }),
    0,
    sameContent,
  );
  return { ...offers, allowed, isSure: !project || inside };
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
