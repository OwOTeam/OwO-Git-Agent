import { api, ApiError } from '../api/client';
import type { AddResult, Project } from '../api/types';
import { useI18n } from '../i18n';
import { someOf } from './agree';
import { useShell } from './shell';

const once = (projects: Project[]) => [...new Map(projects.map((project) => [project.id, project])).values()];

/**
 * Adds folders and says what came of it, the same for every way to do so. What
 * was on the list already is no success, so it is told apart. `open` shows
 * such a project if the user asks for it. Returns the new ones.
 */
export function useAdding(open: (project: Project) => void) {
  const { t, explain } = useI18n();
  const { notify } = useShell();
  return async (paths: string[]): Promise<Project[]> => {
    const results = await api.post<AddResult[]>('/projects', { paths });
    const added = once(results.flatMap(({ repo, known }) => (repo && !known ? repo : [])));
    const all = once(results.flatMap(({ repo }) => repo ?? []));
    // Two of the folders can be the same project.
    const known = all.filter((project) => !added.some((one) => one.id === project.id));
    const failed = results.flatMap(({ path, error }) => (error ? `${path}: ${explain(new ApiError(error))}` : []));
    const names = (projects: Project[]) => someOf(projects.map((project) => project.name)).join(', ');

    if (added.length && known.length) {
      notify({ tone: 'ok', title: t('add.done_and_known', { added: added.length, count: known.length }) });
    } else if (added.length) {
      notify({ tone: 'ok', title: t('add.done', { count: added.length, names: names(added) }) });
    } else if (known.length > 1) {
      notify({ tone: 'attention', title: t('add.known_all', { count: known.length }), detail: names(known) });
    } else if (known[0]) {
      const [project] = known;
      const action = { label: t('add.open_known'), run: () => open(project) };
      notify({ tone: 'attention', title: t('add.known', { name: project.name }), action });
    }
    if (failed.length) {
      notify({ tone: 'problem', title: t('add.failed', { count: failed.length }), detail: failed.join('\n') });
    }
    return added;
  };
}
