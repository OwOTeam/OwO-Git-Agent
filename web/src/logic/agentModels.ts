import { useCallback } from 'react';
import { api } from '../api/client';
import type { AgentModel, AgentOffers } from '../api/agentModels';
import type { Agent, Project } from '../api/types';
import { sameContent, useResource } from '../lib/useResource';
import { useAction, useShell } from './shell';

/** What an agent offers. The service starts it for a moment, and remembers the answer. */
export function useOffers(agent: Agent, project?: Project) {
  const id = project?.id ?? '';
  return useResource(
    `offers ${agent} ${id}`,
    () => api.get<AgentOffers>(`/agents/${agent}/models`, { project: id, refresh: false }),
    0,
    sameContent,
  );
}

/** Makes a choice count for all later tasks of a project. `null` goes back to the settings. */
export function useProjectModel(project: Project, agent: Agent) {
  const { changeProject } = useShell();
  const { busy, run } = useAction();
  const save = useCallback(
    (model: AgentModel | null) => run('model', () => changeProject(project, { agent_models: { ...project.agent_models, [agent]: model } })),
    [agent, changeProject, project, run],
  );
  return { save, busy: busy !== null, own: project.agent_models[agent] };
}
