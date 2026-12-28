import { api, toApiError } from '../api/client';
import { rehearsed, type Forecast } from '../api/forecast';
import type { Project, Status } from '../api/types';
import { useI18n, type Translate } from '../i18n';
import { sameContent } from '../lib/useResource';
import { useShell, type Question } from './shell';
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

/** Only a verified match needs no qualification of the usual success message. */
export function pullStatus(
  t: Translate,
  status: Pick<Status, 'branch' | 'upstream' | 'upstream_gone' | 'ahead' | 'behind'> | undefined,
  branch: string,
  upstream: string,
): string | null {
  if (!status || !branch || !upstream || status.branch !== branch || status.upstream !== upstream || status.upstream_gone) {
    return t('sync.pull_unconfirmed');
  }
  const { ahead, behind } = status;
  if (behind === 0 && ahead === 0) return null;
  if (behind === 0 && ahead > 0) return t('sync.pull_ahead', { count: ahead });
  if (behind > 0) {
    const incoming = t('sidebar.behind', { count: behind });
    return ahead > 0 ? `${incoming} · ${t('sidebar.ahead', { count: ahead })}` : incoming;
  }
  return t('sync.pull_unconfirmed');
}

/** Returns the transfer only when the caller should report a successful fast-forward. */
export function usePullOf() {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const watched = useWatched();
  return async (
    project: Project,
    branch: string,
    upstream: string,
    { about, ...ways }: Options = {},
  ): Promise<Carried | false> => {
    const base = `/projects/${project.id}`;
    // Unlike ordinary rehearsals, the forecast fetches first. Even a no-op changes
    // what we know about the remote, so it needs a fresh result instead of a fixed title.
    const pull = async () => {
      let shown: Forecast | undefined;
      for (let round = 1; ; round++) {
        const forecast = await api.post<Forecast>(`${base}/forecast`, { does: 'pull' });
        if (forecast.nothing) return 'nothing';
        if (!shown?.rehearsal || !sameContent(shown.rehearsal, forecast.rehearsal)) {
          const again = shown ? [t('rehearse.changed')] : [];
          const yes = await confirm({
            title: t('sync.pull_title', { branch }),
            confirm: t('sync.pull'),
            easy: true,
            ...about,
            lines: [...again, ...(about?.lines ?? [t('sync.pull_text', { source: upstream })])],
            project,
            forecast,
          });
          if (!yes) return 'cancelled';
        }
        try {
          await api.post(`${base}/pull`, {}, rehearsed(forecast.seen));
          return 'pulled';
        } catch (reason) {
          if (toApiError(reason).code !== 'git_state_changed' || round === 4) throw reason;
          shown = forecast;
        }
      }
    };
    const { result, last } = await watched(project, 'pull', pull, ways);
    if (result === 'cancelled') return false;
    const status = await api.get<Status>(`${base}/status`).catch(() => undefined);
    const title = pullStatus(t, status, branch, upstream);
    if (!title && result === 'pulled') return { last };
    notify({ tone: 'info', title: title ?? t('sync.pulled'), note: project.name });
    return false;
  };
}
