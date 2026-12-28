import { useState } from 'react';
import { api } from '../api/client';
import type { Issue, IssueDetail, IssuePage } from '../api/types';
import { useI18n } from '../i18n';
import { useKept } from '../lib/kept';
import { useResource } from '../lib/useResource';
import type { HubProps } from './hosting';
import { usePages } from './pages';
import { useAction, useShell } from './shell';

export type ListState = 'open' | 'closed';

/** A list with one entry open or a new one being written. */
export function useEntries<T extends { number: number }>(all: T[]) {
  const [chosen, setChosen] = useState<number | null>(null);
  const [writing, setWriting] = useState(false);
  return {
    reset: () => {
      setChosen(null);
      setWriting(false);
    },
    current: chosen ?? all[0]?.number ?? null,
    choose: (number: number) => {
      setChosen(number);
      setWriting(false);
    },
    writing,
    setWriting,
  };
}

/** Words that are not sent yet stay when something else is opened. */
export function useComment(project: HubProps['project'], key: string, send: (words: string) => Promise<unknown>) {
  const [words, change] = useKept(`comment:${key}`, '');
  const { t } = useI18n();
  const { busy, run } = useAction();
  return {
    words,
    change,
    busy: busy !== null,
    send: () =>
      run({ name: 'send', project, operation: t('hub.send_comment') }, async () => {
        await send(words);
        change('');
      }),
  };
}

export function useIssues({ project }: HubProps) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/github/issues`;
  const [state, setListState] = useState<ListState>('open');
  const list = usePages(
    `${project.id}:${state}`,
    (cursor) => api.get<IssuePage>(base, { state, cursor }),
    (page) => page.issues,
    (item: Issue) => item.number,
  );
  const entries = useEntries(list.all);
  const [draft, setDraft] = useKept(`issue:${project.id}`, { title: '', body: '' });
  return {
    ...entries,
    state,
    setState: (next: ListState) => {
      setListState(next);
      entries.reset();
    },
    list,
    total: list.first.data?.total,
    draft,
    change: (part: Partial<typeof draft>) => setDraft({ ...draft, ...part }),
    busy: busy !== null,
    create: () =>
      run({ name: 'create', project, operation: t('issue.create') }, async () => {
        const { number } = await api.post<{ number: number }>(base, draft);
        setDraft({ title: '', body: '' });
        setListState('open');
        entries.choose(number);
        await list.reload();
        notify({ tone: 'ok', title: t('issue.created', { number }) });
      }),
  };
}

export type IssuesState = ReturnType<typeof useIssues>;

export function useIssue({ project }: HubProps, number: number, onChanged: () => Promise<void>) {
  const { t } = useI18n();
  const { notify } = useShell();
  const { busy, run } = useAction();
  const base = `/projects/${project.id}/github/issues/${number}`;
  const detail = useResource(`${project.id}:${number}`, () => api.get<IssueDetail>(base), 60_000);
  const comment = useComment(project, base, async (body) => {
    await api.post(`${base}/comments`, { body });
    await detail.reload();
  });
  return {
    detail,
    comment,
    busy,
    /** It can always be taken back, so nobody is asked before. */
    change: (verb: 'complete' | 'dismiss' | 'reopen') =>
      run({ name: verb, project, operation: t(`issue.${verb}`) }, async () => {
        await api.post(`${base}/state`, { verb });
        await Promise.all([detail.reload(), onChanged()]);
        notify({ tone: 'ok', title: t(verb === 'reopen' ? 'issue.reopened' : 'issue.closed', { number }) });
      }),
  };
}
