import { api, toApiError, type Headers } from '../api/client';
import type { Project } from '../api/types';
import { useI18n } from '../i18n';
import { useRehearse } from './rehearsed';
import type { Question } from './shell';
import { useTransfers, useWatched, type Carried, type Ways } from './transfers';

/** Asks the server for news of any project. */
export function useFetchOf() {
  const watched = useWatched();
  return (project: Project, ways?: Ways): Promise<Carried> =>
    watched(project, 'fetch', () => api.post(`/projects/${project.id}/fetch`), ways);
}

/** Asks for all of these at once. Which ones the user has stopped is no failure. */
export function useFetchEach() {
  const { watch } = useTransfers();
  return async (projects: Project[]) => {
    const ends = await Promise.all(
      projects.map((project) => watch(project.id, 'fetch', () => api.post(`/projects/${project.id}/fetch`))),
    );
    const codes = ends.map(({ error }) => (error === undefined ? null : toApiError(error).code));
    return {
      failed: projects.filter((_, at) => codes[at] && codes[at] !== 'transfer_stopped'),
      stopped: projects.filter((_, at) => codes[at] === 'transfer_stopped'),
    };
  };
}

interface Options extends Ways {
  /** Says more than that something is pulled. */
  about?: Partial<Question>;
}

/** Moves the branch in use forward. False if the user stopped it, or if nothing is new. */
export function usePullOf() {
  const { t } = useI18n();
  const rehearse = useRehearse();
  const watched = useWatched();
  return async (
    project: Project,
    branch: string,
    upstream: string,
    { about, ...ways }: Options = {},
  ): Promise<Carried | false> => {
    const pull = {
      plan: { does: 'pull' as const },
      question: {
        title: t('sync.pull_title', { branch }),
        lines: [t('sync.pull_text', { source: upstream })],
        confirm: t('sync.pull'),
        easy: true,
        ...about,
      },
      nothing: t('sync.pulled'),
      act: (headers: Headers) => api.post(`/projects/${project.id}/pull`, {}, headers),
    };
    const { result, last } = await watched(project, 'pull', () => rehearse(project, pull), ways);
    return result !== null && { last };
  };
}
