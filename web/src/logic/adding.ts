import { api, ApiError } from '../api/client';
import type { Tree } from '../api/trees';
import type { AddResult, Project } from '../api/types';
import { useI18n } from '../i18n';
import { newlyAdded, projectsOnce } from '../lib/addedConsent';
import { offerConsent } from './addedConsent';
import { someOf } from './agree';
import { useGuide } from './guide';
import { useShell } from './shell';

/** All ways onto the list go through here. */
async function post(paths: string[]) {
  const results = await api.post<AddResult[]>('/projects', { paths });
  const added = newlyAdded(results);
  offerConsent(added);
  return { results, added };
}

/** Taking over a folder and opening a submodule return only the project, without `known`. */
export async function addFrom(path: string, body: object, known: (id: string) => boolean) {
  const before = await api.get<{ projects: Project[]; trees: Tree[] }>('/projects').catch(() => null);
  const added = await api.post<Project>(path, body);
  const listed = before
    ? before.projects.some(({ id }) => id === added.id) || before.trees.some(({ project }) => project.id === added.id)
    : known(added.id);
  if (!listed) offerConsent([added]);
  return added;
}

/** For a button that opens a folder as a project. The user sees it open, so nothing else is said. */
export async function addToOpen(path: string): Promise<Project> {
  const { results: [result] } = await post([path]);
  if (!result?.repo) throw new ApiError(result?.error ?? 'folder_missing', path);
  return result.repo;
}

/**
 * Adds folders and says what came of it, the same for every way to do so. What
 * was on the list already is no success, so it is told apart. `open` shows
 * such a project if the user asks for it. Returns the new ones. `onList` hears
 * which of the folders are on the list now, also those that were before.
 */
export function useAdding(open: (project: Project) => void) {
  const { t, explain } = useI18n();
  const { notify } = useShell();
  const { page } = useGuide();
  return async (paths: string[], onList?: (paths: string[]) => void): Promise<Project[]> => {
    const { results, added } = await post(paths);
    onList?.(results.flatMap(({ path, repo }) => (repo ? path : [])));
    const all = projectsOnce(results.flatMap(({ repo }) => repo ?? []));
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
      // It would open behind the guide, as if nothing had happened.
      const action = page ? undefined : { label: t('add.open_known'), run: () => open(project) };
      notify({ tone: 'attention', title: t('add.known', { name: project.name }), action });
    }
    if (failed.length) {
      notify({ tone: 'problem', title: t('add.failed', { count: failed.length }), detail: failed.join('\n') });
    }
    return added;
  };
}
