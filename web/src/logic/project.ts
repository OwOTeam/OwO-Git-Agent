import { useCallback, useEffect, useState } from 'react';
import { api, toApiError } from '../api/client';
import type { Project, Status, Summary } from '../api/types';
import { useI18n } from '../i18n';
import { announce, useChanged } from '../lib/changed';
import { useResource } from '../lib/useResource';
import { useHandover } from './handover';
import { useSecretCheck } from './secrets';
import { useAction, useShell } from './shell';

export type Tab = 'conflicts' | 'changes' | 'history' | 'branches' | 'file' | 'tasks' | 'board' | 'wiki' | 'github';

/** What fits along the bottom of a phone. The rest is one step further away. */
const EVERY_DAY: Tab[] = ['conflicts', 'changes', 'history', 'branches'];

export const splitTabs = (tabs: Tab[]) => ({
  first: tabs.filter((tab) => EVERY_DAY.includes(tab)),
  more: tabs.filter((tab) => !EVERY_DAY.includes(tab)),
});

/** A file chosen in the tree. `at` tells apart choosing the same one twice. */
export interface OpenedFile {
  path: string;
  at: number;
}

/** One project: its state, the open tab and the contact with its remote. */
export function useProject(
  project: Project,
  summary: Summary | undefined,
  onChanged: () => Promise<void>,
  file: OpenedFile | null,
) {
  const { t, ago } = useI18n();
  const { confirm, notify } = useShell();
  const check = useSecretCheck();
  const { busy, run } = useAction();
  const [chosen, setTab] = useState<Tab>('changes');
  /** Branch whose merge or rebase is being considered. */
  const [source, setSource] = useState<string | null>(null);
  const base = `/projects/${project.id}`;
  const status = useResource(project.id, () => api.get<Status>(`${base}/status`), 4000);
  const { reload } = status;
  useChanged(
    project.id,
    useCallback(() => Promise.all([reload(), onChanged()]), [reload, onChanged]),
  );
  /** After every action, also a failed one. The other views hear of it, too. */
  const refresh = useCallback(() => announce(project.id), [project.id]);

  const data = status.data;
  const conflicts = data?.conflicts.length ?? 0;
  const hasConflicts = conflicts > 0;
  // Conflicts come to the front when they appear, wherever the user is.
  useEffect(() => {
    if (hasConflicts) setTab('conflicts');
  }, [hasConflicts]);
  useHandover(project.id, useCallback(() => setTab('tasks'), []));
  // A file that is chosen in the tree is what the user wants to see.
  const fileAt = file?.at;
  useEffect(() => {
    if (fileAt !== undefined) setTab('file');
  }, [fileAt]);
  const gone = (chosen === 'conflicts' && !hasConflicts) || (chosen === 'file' && !file);
  const tab: Tab = gone ? 'changes' : chosen;
  const tabs: Tab[] = [
    ...(hasConflicts ? (['conflicts'] as const) : []),
    'changes',
    'history',
    'branches',
    ...(file ? (['file'] as const) : []),
    'tasks',
    'board',
    'wiki',
    'github',
  ];

  const fetch = () => run('fetch', () => api.post(`${base}/fetch`).finally(refresh));
  const pull = () =>
    run('pull', async () => {
      try {
        await api.post(`${base}/pull`);
        notify({ tone: 'ok', title: t('sync.pulled') });
      } catch (reason) {
        // Both sides have new commits: a decision, not a failure.
        if (toApiError(reason).code !== 'git_diverged' || !data?.upstream) throw reason;
        setSource(data.upstream);
      } finally {
        await refresh();
      }
    });
  const push = () =>
    run('push', async () => {
      const accepted = await check(project, { before: 'push' });
      if (!accepted) return;
      const send = (mode: string) => api.post(`${base}/push`, { mode, accepted });
      try {
        await send('normal');
      } catch (reason) {
        if (toApiError(reason).code !== 'git_push_rejected') throw reason;
        const force = await confirm({
          title: t('sync.force_title'),
          lines: [t('sync.force_text'), t('sync.force_when')],
          confirm: t('sync.force'),
          danger: true,
        });
        if (!force) return;
        await send('force_with_lease');
      } finally {
        await refresh();
      }
      notify({ tone: 'ok', title: t('sync.pushed') });
    });

  const changed = data ? new Set([...data.staged, ...data.unstaged].map((file) => file.path)).size : 0;
  const fetchState = summary?.fetch_error
    ? t(`error.${summary.fetch_error}`)
    : summary?.fetched_at
      ? t('sync.fetched', { ago: ago(summary.fetched_at) })
      : undefined;
  return {
    status,
    data,
    refresh,
    tab,
    tabs,
    setTab,
    /** Numbers next to the names of views. */
    count: (name: Tab) => (name === 'conflicts' ? conflicts : name === 'changes' ? changed : 0),
    conflicts,
    changed,
    source,
    setSource,
    busy,
    fetch,
    pull,
    push,
    fetchState,
    canPull: Boolean(data?.upstream),
    canPush: Boolean(data?.branch && data.head),
    branchName: data && (data.branch ?? data.operation?.branch ?? t('branch.detached')),
  };
}

export type ProjectState = ReturnType<typeof useProject>;

/** A merge or rebase that waits for the user. */
export function useOperation(project: Project, status: Status, refresh: () => Promise<void>) {
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const { busy, run } = useAction();
  const operation = status.operation!;
  const left = status.conflicts.length;
  const step = (name: 'continue' | 'skip' | 'abort') =>
    run(name, async () => {
      try {
        const { result } = await api.post<{ result: string }>(`/projects/${project.id}/operation`, { step: name });
        const stopped = result === 'conflicts';
        notify({
          tone: stopped ? 'attention' : 'ok',
          title: t(stopped ? 'operation.next_conflict' : `operation.${name}_done`),
        });
      } finally {
        await refresh();
      }
    });
  const ask = async (name: 'skip' | 'abort') => {
    const agreed = await confirm({
      title: t(`operation.${name}_title`),
      lines: [t(`operation.${name}_text`)],
      confirm: t(`operation.${name}`),
      danger: true,
    });
    if (agreed) await step(name);
  };
  return {
    busy,
    left,
    canSkip: operation.kind !== 'merge',
    title: t(`operation.${operation.kind}`),
    progress:
      operation.step === null ? '' : t('operation.step', { step: operation.step, total: operation.total ?? '?' }),
    state: left ? t('operation.left', { count: left }) : t('operation.ready'),
    proceed: () => step('continue'),
    skip: () => ask('skip'),
    abort: () => ask('abort'),
  };
}
