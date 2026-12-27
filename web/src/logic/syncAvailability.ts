import type { SyncKind } from '../api/transfers';
import type { Project, Status, Summary } from '../api/types';
import type { Translate } from '../i18n';

type Facts = Pick<Status, 'has_remotes' | 'branch' | 'head' | 'upstream' | 'upstream_gone'>;

/** A reason makes an action unavailable. Tags only need a remote, even on a detached HEAD. */
export function syncAvailability(
  t: Translate,
  state: Facts | null | undefined,
  target: 'branch' | 'tags' = 'branch',
): Record<SyncKind, string | undefined> {
  if (!state?.has_remotes || target === 'tags') {
    const reason = state === undefined ? t('sync.checking_status')
      : state === null ? t('sync.status_unavailable')
        : !state.has_remotes ? t('sync.no_remote') : undefined;
    return { fetch: reason, pull: reason, push: reason };
  }
  const { branch, head, upstream, upstream_gone } = state;
  const detached = !branch ? t('sync.detached') : undefined;
  return {
    fetch: undefined,
    pull: detached ?? (!upstream ? t('sync.no_upstream')
      : upstream_gone ? t('sync.upstream_gone', { branch: upstream }) : undefined),
    push: detached ?? (!head ? t('sync.no_commit') : undefined),
  };
}

export function syncSummary(summary: Summary | undefined) {
  return summary?.error ? null : summary;
}

export function fetchableProjects(t: Translate, projects: Project[], summaries: Map<string, Summary>) {
  const reasons = projects.map((project) => syncAvailability(t, syncSummary(summaries.get(project.id))).fetch);
  const ready = projects.filter((_, index) => !reasons[index]);
  const noRemote = t('sync.no_remote');
  return {
    ready,
    reason: ready.length ? undefined
      : reasons.find((reason) => reason !== noRemote) ?? t('sync.no_group_remotes'),
  };
}
