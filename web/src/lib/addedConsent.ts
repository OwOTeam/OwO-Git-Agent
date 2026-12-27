import type { AddResult, AiPolicy, Project } from '../api/types';

export const projectsOnce = (all: Project[]) => [...new Map(all.map((one) => [one.id, one])).values()];

/** One repository can be named several times, for example by two folders below it. */
export function newlyAdded(results: AddResult[]) {
  const fresh = results.flatMap(({ repo, known }) => (repo && !known ? repo : []));
  return projectsOnce(fresh);
}

/** Only projects on the list have a policy. Further worktrees share that of their project. */
export function stillAsking(added: Project[], listed: Project[]) {
  const ids = new Set(added.filter((project) => project.ai_policy === 'ask').map((project) => project.id));
  return listed.filter((project) => ids.has(project.id) && project.ai_policy === 'ask');
}

/** Two projects may have the same name. The folder tells them apart. */
export function projectLabels(projects: Project[]) {
  const count = new Map<string, number>();
  for (const { name } of projects) count.set(name, (count.get(name) ?? 0) + 1);
  return projects.map(({ id, name, path }) => ({ id, label: count.get(name) === 1 ? name : path }));
}

/** A decision made while the question was open wins. Leaving “ask” as it was needs no write. */
export function firstPolicy(project: Project, policy?: AiPolicy): Partial<Project> {
  return project.ai_policy === 'ask' && policy && policy !== 'ask' ? { ai_policy: policy } : {};
}
