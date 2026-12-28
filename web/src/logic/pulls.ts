import { useState } from 'react';
import { api, toApiError } from '../api/client';
import type { RulesAhead } from '../api/branchRules';
import type { MergeMethod, Pull, PullDetail, PullPage } from '../api/types';
import { useI18n } from '../i18n';
import { useKept } from '../lib/kept';
import { useResource } from '../lib/useResource';
import type { HubProps } from './hosting';
import { useComment, useEntries, type ListState } from './issues';
import { useLively, usePages } from './pages';
import { isOver } from './runs';
import { useFetchOf } from './pull';
import { usePush } from './push';
import { useAction, useShell } from './shell';
import { syncAvailability } from './syncAvailability';

export function usePulls({ project, repository, status, refresh }: HubProps) {
  const { t } = useI18n();
  const { notify } = useShell();
  const push = usePush(project);
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/github/pulls`;
  const [state, setListState] = useState<ListState>('open');
  const list = usePages(
    `${project.id}:${state}`,
    (cursor) => api.get<PullPage>(base, { state, cursor }),
    (page) => page.pulls,
    (item: Pull) => item.number,
    (page) => page.pulls.some((item) => item.checks !== null && !isOver(item.checks)),
  );
  const entries = useEntries(list.all);
  const head = status.branch;
  const { push: newReason } = syncAvailability(t, status);
  const [words, setWords] = useKept(`pull:${project.id}`, { title: '', body: '' });
  const [options, setOptions] = useState({ base: repository.default_branch, draft: false });
  const draft = { ...words, ...options };
  const same = head === draft.base;
  const createReason = newReason ?? (same ? t('pull.same_branch', { branch: draft.base })
    : !draft.title.trim() ? t('pull.title_needed') : undefined);
  const create = async () => {
    const send = () => api.post<{ number: number }>(base, { ...draft, head });
    try {
      return await send();
    } catch (reason) {
      if (toApiError(reason).code !== 'branch_not_pushed') throw reason;
      const about = {
        title: t('pull.push_title', { branch: head! }),
        lines: [t('pull.push_text')],
        confirm: t('pull.push'),
      };
      const pushed = await push({ about }).finally(refresh);
      return pushed ? send() : null;
    }
  };
  return {
    ...entries,
    state,
    setState: (next: ListState) => {
      setListState(next);
      entries.reset();
    },
    list,
    total: list.first.data?.total,
    head,
    newReason,
    createReason,
    same,
    draft,
    change: ({ title = draft.title, body = draft.body, ...rest }: Partial<typeof draft>) => {
      setWords({ title, body });
      setOptions({ ...options, ...rest });
    },
    busy: busy !== null,
    create: () =>
      run({ name: 'create', project, operation: t('pull.create') }, async () => {
        if (createReason) return;
        const made = await create();
        if (!made) return;
        setWords({ title: '', body: '' });
        setListState('open');
        entries.choose(made.number);
        await list.reload();
        notify({ tone: 'ok', title: t('pull.created', { number: made.number }) });
      }),
  };
}

export type PullsState = ReturnType<typeof usePulls>;

export function usePull(hub: HubProps, number: number, onChanged: () => Promise<void>) {
  const { project, repository, status, refresh } = hub;
  const { t } = useI18n();
  const { confirm, notify } = useShell();
  const fetchOf = useFetchOf();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/github/pulls/${number}`;
  const detail = useLively(
    `${project.id}:${number}`,
    () => api.get<PullDetail>(base),
    // GitHub works out whether it can be merged only after being asked.
    (pull) => pull.state === 'open' && (pull.merge === 'unknown' || pull.check_list.some((check) => !isOver(check.state))),
  );
  const pull = detail.data;
  const blocked = pull?.state === 'open' && pull.merge === 'blocked';
  // Asked again as soon as something that rules look at is different.
  const facts = blocked && JSON.stringify([project.id, number, pull.commit, pull.review, pull.check_list.map((check) => check.state)]);
  const rules = useResource(facts || null, () => api.get<RulesAhead>(`${base}/rules`));
  const comment = useComment(project, base, async (body) => {
    await api.post(`/projects/${project.id}/github/issues/${number}/comments`, { body });
    await detail.reload();
  });
  const [wish, setMethod] = useState<MergeMethod | null>(null);
  const [wantsDelete, setDeleteBranch] = useState(false);
  const deleteBranch = wantsDelete && !detail.data?.from_fork;
  const method = wish ?? repository.merge_methods[0] ?? 'merge';
  const again = () => Promise.all([detail.reload(), onChanged()]);
  return {
    detail,
    /** Which rules are in the way, if GitHub says that there are some. */
    rules,
    comment,
    busy,
    method,
    setMethod,
    deleteBranch,
    setDeleteBranch,
    merge: async (pull: PullDetail) => {
      const lines = [t(`pull.method_${method}_text`)];
      if (deleteBranch) lines.push(t('pull.delete_branch', { branch: pull.head }));
      if (pull.merge === 'unstable') lines.unshift(t('pull.merge_unstable'));
      const agreed = await confirm({
        title: t('pull.merge_title', { number, base: pull.base }),
        lines,
        confirm: t('pull.merge'),
        danger: pull.merge === 'unstable',
      });
      if (!agreed) return;
      await run({ name: 'merge', project, operation: t('pull.merge') }, async () => {
        const body = { method, commit: pull.commit, delete_branch: deleteBranch };
        try {
          await api.post(`${base}/merge`, body);
        } finally {
          await again();
        }
        notify({ tone: 'ok', title: t('pull.merged', { number, base: pull.base }) });
        // The merge is only on GitHub until it is fetched.
        if (syncAvailability(t, status).fetch) await refresh();
        else await fetchOf(project).finally(refresh);
      });
    },
    setOpen: (open: boolean) =>
      run({ name: 'state', project, operation: t(open ? 'pull.reopen' : 'pull.close') }, async () => {
        await api.post(`${base}/state`, { open });
        await again();
        notify({ tone: 'ok', title: t(open ? 'pull.reopened' : 'pull.closed', { number }) });
      }),
    ready: () =>
      run({ name: 'ready', project, operation: t('pull.ready') }, async () => {
        await api.post(`${base}/ready`);
        await again();
      }),
  };
}
